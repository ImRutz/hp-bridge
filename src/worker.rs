//! Background worker thread. The UI sends `Job`s and receives `Event`s; all
//! blocking adb/disk work happens here so the window always stays responsive.

use crate::core::{parent_or_root, BackupSummary, ClipPull, Core, RefreshOutcome, Snapshot};
use crate::device::{base_name, FileEntry};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

pub enum Job {
    Refresh,
    Screenshot,
    ListDir(String),
    Pull { remote: String },
    Push { local: String, dest_dir: String },
    Mkdir { path: String },
    Delete { path: String },
    BackupNow,
    ClipboardPull,
    ClipboardSend(String),
    ClearClipboard,
    ClearNotifications,
    Mute { pkg: String, name: String, muted: bool },
    Dismiss(String),
    SaveNote(String),
    DeleteNote(u64),
    TogglePin(u64),
    Connect(String),
    Disconnect(String),
    SetForceDemo(bool),
    SetAutoBackup(bool),
    SetAutoBackupMinutes(u32),
    SetKeepDemo(bool),
    SetBackupDir(String),
    // remote control
    RemoteStream(bool),
    Wake,
    Tap { x: u32, y: u32 },
    Swipe { x1: u32, y1: u32, x2: u32, y2: u32, ms: u32 },
    Key(u32),
    InputText(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToastKind {
    Ok,
    Err,
    Info,
}

pub enum Event {
    Snapshot(Box<Snapshot>),
    Toast { kind: ToastKind, text: String },
    Screenshot(Result<Vec<u8>, String>),
    Dir { path: String, entries: Result<Vec<FileEntry>, String> },
    BackupDone { result: Result<BackupSummary, String> },
    AdbOutput { title: String, output: String, ok: bool },
    RemoteFrame(Result<Vec<u8>, String>),
    /// Which streaming engine the Remote page is using: `fast` = H.264
    /// (screenrecord + ffmpeg), otherwise screencap fallback. `native` is the
    /// phone's real screen size (for mapping touches) when it differs from
    /// the streamed frame size. `awake` = phone display is on (when off the
    /// fast stream pauses until the screen wakes). `locked` = keyguard is
    /// showing (on secure PIN/pattern keyguards Android masks the capture, so
    /// the preview turns black — the UI shows a note explaining that).
    StreamInfo { fast: bool, native: Option<(u32, u32)>, awake: bool, locked: bool },
}

fn emit_snapshot(core: &Core, tx: &Sender<Event>) {
    let _ = tx.send(Event::Snapshot(Box::new(core.snapshot())));
}

fn toast(tx: &Sender<Event>, kind: ToastKind, text: impl Into<String>) {
    let _ = tx.send(Event::Toast { kind, text: text.into() });
}

/// Toast newly arrived notifications (unless their app is muted).
fn notify_refresh(core: &Core, out: RefreshOutcome, tx: &Sender<Event>) {
    if out.had_previous {
        for n in out.fresh.iter().take(2) {
            if core.store.is_muted(&n.pkg) {
                continue;
            }
            let line = if !n.title.is_empty() && !n.body.is_empty() {
                format!("{} · {}: {}", n.app_name, n.title, n.body)
            } else if !n.title.is_empty() {
                format!("{}: {}", n.app_name, n.title)
            } else {
                format!("{}: {}", n.app_name, n.body)
            };
            let line: String = line.chars().take(120).collect();
            toast(tx, ToastKind::Ok, line);
        }
    }
    if let Some(result) = out.backup {
        match &result {
            Ok(s) if s.copied > 0 => toast(tx, ToastKind::Ok, format!("Backup otomatis: {} foto baru dicadangkan ({})", s.copied, crate::util::fmt_bytes(s.bytes))),
            Err(e) => toast(tx, ToastKind::Err, format!("Backup otomatis gagal: {}", e)),
            _ => {}
        }
        let _ = tx.send(Event::BackupDone { result });
    }
}

/// State of the Remote HP stream, owned by the worker loop.
struct RemoteCtl {
    stream_tx: Sender<crate::stream::Cmd>,
    /// Demo mode still uses the simple in-worker screenshot loop.
    demo_stream: bool,
    /// Serial of the real device currently streamed by the stream thread.
    serial: Option<String>,
}

impl RemoteCtl {
    fn stop_real(&mut self) {
        if self.serial.take().is_some() {
            let _ = self.stream_tx.send(crate::stream::Cmd::Stop);
        }
    }
}

fn handle_job(job: Job, core: &mut Core, tx: &Sender<Event>, remote: &mut RemoteCtl) {
    match job {
        Job::Refresh => {
            let out = core.refresh();
            notify_refresh(core, out, tx);
            emit_snapshot(core, tx);
        }
        Job::Screenshot => {
            let _ = tx.send(Event::Screenshot(core.screenshot()));
        }
        Job::ListDir(path) => {
            let entries = core.list_dir(&path);
            let _ = tx.send(Event::Dir { path, entries });
        }
        Job::Pull { remote } => match core.pull_file(&remote) {
            Ok(path) => toast(tx, ToastKind::Ok, format!("Tersimpan di {}", path.display())),
            Err(e) => toast(tx, ToastKind::Err, format!("Gagal mengunduh: {}", e)),
        },
        Job::Push { local, dest_dir } => match core.push_file(Path::new(&local), &dest_dir) {
            Ok(remote) => {
                toast(tx, ToastKind::Ok, format!("Terunggah ke {}", remote));
                let entries = core.list_dir(&dest_dir);
                let _ = tx.send(Event::Dir { path: dest_dir, entries });
            }
            Err(e) => toast(tx, ToastKind::Err, format!("Gagal mengunggah: {}", e)),
        },
        Job::Mkdir { path } => match core.mkdir(&path) {
            Ok(()) => {
                toast(tx, ToastKind::Ok, format!("Folder \"{}\" dibuat", base_name(&path)));
                let parent = parent_or_root(&path);
                let entries = core.list_dir(&parent);
                let _ = tx.send(Event::Dir { path: parent, entries });
            }
            Err(e) => toast(tx, ToastKind::Err, e),
        },
        Job::Delete { path } => match core.delete(&path) {
            Ok(()) => {
                toast(tx, ToastKind::Ok, format!("\"{}\" dihapus dari HP", base_name(&path)));
                let parent = parent_or_root(&path);
                let entries = core.list_dir(&parent);
                let _ = tx.send(Event::Dir { path: parent, entries });
            }
            Err(e) => toast(tx, ToastKind::Err, e),
        },
        Job::BackupNow => {
            let result = core.backup_photos();
            match &result {
                Ok(s) => toast(
                    tx,
                    if s.failed > 0 { ToastKind::Err } else { ToastKind::Ok },
                    format!(
                        "{} foto baru dicadangkan · {} sudah ada · {} gagal ({})",
                        s.copied, s.skipped, s.failed, crate::util::fmt_bytes(s.bytes)
                    ),
                ),
                Err(e) => toast(tx, ToastKind::Err, format!("Gagal mencadangkan: {}", e)),
            }
            let _ = tx.send(Event::BackupDone { result });
            emit_snapshot(core, tx);
        }
        Job::ClipboardPull => match core.clipboard_pull() {
            Ok(ClipPull::Added(item)) => {
                toast(tx, ToastKind::Ok, format!("Teks diambil dari clipboard HP ({} karakter)", item.text.chars().count()));
                emit_snapshot(core, tx);
            }
            Ok(ClipPull::Duplicate) => toast(tx, ToastKind::Info, "Clipboard HP sama dengan riwayat terakhir"),
            Ok(ClipPull::Empty) => toast(tx, ToastKind::Info, "Clipboard HP sedang kosong"),
            Err(e) => toast(tx, ToastKind::Err, e),
        },
        Job::ClipboardSend(text) => match core.clipboard_send(&text) {
            Ok(_) => {
                toast(tx, ToastKind::Ok, "Teks terkirim ke clipboard HP");
                emit_snapshot(core, tx);
            }
            Err(e) => toast(tx, ToastKind::Err, e),
        },
        Job::ClearClipboard => {
            core.clear_clipboard();
            toast(tx, ToastKind::Ok, "Riwayat clipboard dibersihkan");
            emit_snapshot(core, tx);
        }
        Job::ClearNotifications => {
            core.clear_notifications();
            toast(tx, ToastKind::Ok, "Semua notifikasi dihapus");
            emit_snapshot(core, tx);
        }
        Job::Mute { pkg, name, muted } => {
            core.set_muted(&pkg, &name, muted);
            toast(
                tx,
                ToastKind::Ok,
                if muted { format!("{} diabaikan — notifikasinya tidak lagi muncul sebagai peringatan", name) } else { format!("{} ditampilkan lagi", name) },
            );
            emit_snapshot(core, tx);
        }
        Job::Dismiss(key) => match core.dismiss_notification(&key) {
            Ok(()) => {
                toast(tx, ToastKind::Ok, "Notifikasi dihapus dari perangkat demo");
                emit_snapshot(core, tx);
            }
            Err(e) => toast(tx, ToastKind::Err, e),
        },
        Job::SaveNote(text) => match core.save_note(&text) {
            Ok(_) => {
                toast(tx, ToastKind::Ok, "Catatan disimpan");
                emit_snapshot(core, tx);
            }
            Err(e) => toast(tx, ToastKind::Err, e),
        },
        Job::DeleteNote(id) => {
            core.delete_note(id);
            toast(tx, ToastKind::Ok, "Catatan dihapus");
            emit_snapshot(core, tx);
        }
        Job::TogglePin(id) => {
            core.toggle_pin_note(id);
            emit_snapshot(core, tx);
        }
        Job::Connect(addr) => {
            let (ok, output) = match core.connect(&addr) {
                Ok(o) => (true, o),
                Err(e) => (false, e),
            };
            let _ = tx.send(Event::AdbOutput { title: format!("adb connect {}", addr.trim()), output, ok });
            emit_snapshot(core, tx);
        }
        Job::Disconnect(serial) => {
            let (ok, output) = match core.disconnect(&serial) {
                Ok(o) => (true, o),
                Err(e) => (false, e),
            };
            let _ = tx.send(Event::AdbOutput { title: format!("adb disconnect {}", serial), output, ok });
            emit_snapshot(core, tx);
        }
        Job::SetForceDemo(force) => {
            core.set_force_demo(force);
            toast(
                tx,
                ToastKind::Ok,
                if force { "Mode demo dipaksa aktif" } else { "Mode demo otomatis (mengikuti perangkat)" },
            );
            emit_snapshot(core, tx);
        }
        Job::SetAutoBackup(enabled) => {
            core.store.settings_mut().auto_backup = enabled;
            core.store.save();
            toast(
                tx,
                ToastKind::Ok,
                if enabled { format!("Backup otomatis aktif (setiap {} menit)", core.store.data.settings.auto_backup_minutes) } else { "Backup otomatis dimatikan".into() },
            );
            emit_snapshot(core, tx);
        }
        Job::SetAutoBackupMinutes(mins) => {
            let clamped = mins.clamp(1, 1440);
            core.store.settings_mut().auto_backup_minutes = clamped;
            core.store.save();
            toast(tx, ToastKind::Ok, format!("Interval backup otomatis: {} menit", clamped));
            emit_snapshot(core, tx);
        }
        Job::SetKeepDemo(keep) => {
            core.store.settings_mut().keep_demo_when_disconnected = keep;
            core.store.save();
            core.detect();
            let _ = tx.send(Event::Snapshot(Box::new(core.snapshot())));
        }
        Job::SetBackupDir(dir) => {
            core.store.settings_mut().backup_dir = dir;
            core.store.save();
            emit_snapshot(core, tx);
        }
        Job::Tap { x, y } => {
            if let Err(e) = core.tap(x, y) {
                toast(tx, ToastKind::Err, e);
            }
        }
        Job::Swipe { x1, y1, x2, y2, ms } => {
            if let Err(e) = core.swipe(x1, y1, x2, y2, ms) {
                toast(tx, ToastKind::Err, e);
            }
        }
        Job::Key(code) => {
            if let Err(e) = core.keyevent(code) {
                toast(tx, ToastKind::Err, e);
            }
        }
        Job::Wake => match core.wake_screen() {
            Ok(()) => toast(tx, ToastKind::Info, "Sinyal bangun dikirim — menunggu layar HP menyala…"),
            Err(e) => toast(tx, ToastKind::Err, e),
        },
        Job::InputText(text) => match core.input_text(&text) {
            Ok(()) => toast(tx, ToastKind::Ok, format!("Teks terkirim ke HP ({} karakter)", text.chars().count())),
            Err(e) => toast(tx, ToastKind::Err, e),
        },
        Job::RemoteStream(on) => {
            let real = core.active_mode == crate::core::ActiveMode::Real;
            if real {
                remote.demo_stream = false;
                if on {
                    if let Some(rp) = core.real() {
                        let serial = rp.serial.clone();
                        let _ = remote.stream_tx.send(crate::stream::Cmd::Start { serial: serial.clone() });
                        remote.serial = Some(serial);
                    }
                } else {
                    remote.stop_real();
                }
            } else {
                // Demo (or no device): stop any real stream; demo uses the
                // in-worker screenshot loop instead.
                remote.stop_real();
                remote.demo_stream = on && core.active_mode == crate::core::ActiveMode::Demo;
            }
        }
    }
}

fn run(mut core: Core, jobs: Receiver<Job>, events: Sender<Event>, ctx: Option<eframe::egui::Context>, stream_tx: Sender<crate::stream::Cmd>) {
    let wake_ctx = ctx.clone();
    let wake = move || {
        if let Some(c) = &wake_ctx {
            c.request_repaint();
        }
    };

    // First pass: detect device + load notifications, then publish the snapshot.
    let out = core.refresh();
    notify_refresh(&core, out, &events);
    emit_snapshot(&core, &events);
    wake();

    let mut remote = RemoteCtl { stream_tx, demo_stream: false, serial: None };
    const DEMO_FRAME_EVERY: Duration = Duration::from_millis(120);
    let mut last_poll = Instant::now();
    let mut last_demo_frame = Instant::now() - DEMO_FRAME_EVERY;
    loop {
        let poll_secs = core.store.data.settings.poll_seconds.clamp(2, 60) as u64;
        let poll_every = Duration::from_secs(poll_secs);
        let wait = if remote.demo_stream {
            Duration::from_millis(15)
        } else {
            poll_every.saturating_sub(last_poll.elapsed()).max(Duration::from_millis(5))
        };
        let mut sent_any = false;
        match jobs.recv_timeout(wait) {
            Ok(job) => {
                let is_refresh = matches!(job, Job::Refresh);
                handle_job(job, &mut core, &events, &mut remote);
                sent_any = true;
                if is_refresh {
                    last_poll = Instant::now();
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                remote.stop_real();
                break;
            }
        }
        // Demo phone: static sample screen refreshed by the worker itself.
        if remote.demo_stream && core.active_mode == crate::core::ActiveMode::Demo && last_demo_frame.elapsed() >= DEMO_FRAME_EVERY {
            last_demo_frame = Instant::now();
            let frame = core.screenshot();
            let _ = events.send(Event::RemoteFrame(frame));
            sent_any = true;
        }
        // Stop streaming if the streamed phone disappeared or another device
        // became the active one (USB unplugged, Wi-Fi dropped, demo forced…).
        if let Some(active) = remote.serial.clone() {
            let still = core.active_mode == crate::core::ActiveMode::Real
                && core.active_serial.as_deref() == Some(active.as_str());
            if !still {
                remote.stop_real();
            }
        }
        if last_poll.elapsed() >= poll_every {
            last_poll = Instant::now();
            let out = core.refresh();
            notify_refresh(&core, out, &events);
            emit_snapshot(&core, &events);
            sent_any = true;
        }
        if sent_any {
            wake();
        }
    }
}

/// Spawn the worker thread (plus the Remote HP streaming thread). Keep the
/// returned `Sender` alive for the app's lifetime; dropping it stops the
/// worker. `ctx` lets the worker wake the UI as soon as an event is ready
/// (instant taps/notifications/toasts, smooth Remote HP frames).
pub fn spawn(core: Core, ctx: Option<eframe::egui::Context>) -> (Sender<Job>, Receiver<Event>) {
    let (job_tx, job_rx) = channel::<Job>();
    let (ev_tx, ev_rx) = channel::<Event>();
    let stream_tx = crate::stream::spawn(ev_tx.clone(), ctx.clone(), core.adb.clone());
    let _ = std::thread::Builder::new()
        .name("hpb-worker".into())
        .spawn(move || run(core, job_rx, ev_tx, ctx, stream_tx));
    (job_tx, ev_rx)
}
