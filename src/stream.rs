//! Remote-screen streaming for the Remote HP page.
//!
//! Fast path: `adb exec-out screenrecord --output-format=h264 -` (hardware
//! H.264 encoder on the phone) is piped through the bundled ffmpeg, which
//! decodes H.264 and emits MJPEG frames. This reaches 20–60 fps where one
//! `screencap -p` frame takes ~1.5 s on the phone (PNG compression of a
//! 1080×2460 screenshot is CPU-bound).
//!
//! Fallback: repeated `screencap -p` screenshots — slow (1–2 fps) but works
//! on every device, also when ffmpeg is missing or `screenrecord` fails.

use crate::adb::Adb;
use crate::real::RealPhone;
use crate::worker::Event;
use eframe::egui;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Frames are sent to the UI at most this often (the encoder produces ~60/s).
const MAX_FPS: f32 = 30.0;
/// `screenrecord --time-limit` maximum (seconds); the pipeline restarts when
/// the limit is reached.
const RECORD_SECONDS: u32 = 160;
const BITRATE: &str = "6M";
const MJPEG_QUALITY: &str = "5";
/// Long edge of the H.264 stream (half of a 1080×2460 phone screen).
const LONG_EDGE: f32 = 1230.0;

pub enum Cmd {
    Start { serial: String },
    Stop,
}

/// Start the streaming supervisor thread. Keep the returned `Sender` alive;
/// dropping it stops any active stream.
pub fn spawn(events: Sender<Event>, ctx: Option<egui::Context>, adb: Adb) -> Sender<Cmd> {
    let (tx, rx) = channel::<Cmd>();
    let _ = std::thread::Builder::new()
        .name("hpb-stream".into())
        .spawn(move || supervisor(rx, events, ctx, adb));
    tx
}

fn supervisor(rx: Receiver<Cmd>, events: Sender<Event>, ctx: Option<egui::Context>, adb: Adb) {
    let mut stop: Option<Arc<AtomicBool>> = None;
    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(Cmd::Stop) => {
                if let Some(s) = stop.take() {
                    s.store(true, Ordering::Relaxed);
                }
            }
            Ok(Cmd::Start { serial }) => {
                if let Some(s) = stop.take() {
                    s.store(true, Ordering::Relaxed);
                }
                let s = Arc::new(AtomicBool::new(false));
                let s2 = s.clone();
                let ev = events.clone();
                let c2 = ctx.clone();
                let adb2 = adb.clone();
                let _ = std::thread::Builder::new()
                    .name("hpb-stream-run".into())
                    .spawn(move || run_stream(serial, adb2, ev, c2, s2));
                stop = Some(s);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                if let Some(s) = stop.take() {
                    s.store(true, Ordering::Relaxed);
                }
                break;
            }
        }
    }
}

fn wake(ctx: &Option<egui::Context>) {
    if let Some(c) = ctx {
        c.request_repaint();
    }
}

fn info(events: &Sender<Event>, ctx: &Option<egui::Context>, fast: bool, native: Option<(u32, u32)>, awake: bool, locked: bool) {
    let _ = events.send(Event::StreamInfo { fast, native, awake, locked });
    wake(ctx);
}

enum H264End {
    Stopped,
    NotViable,
}

/// Parse `dumpsys power` for `mWakefulness=<state>`: `true` = Awake (display
/// on), `false` = Asleep/Dozing/Dreaming, `None` when the line is missing.
pub fn parse_wakefulness(out: &str) -> Option<bool> {
    let line = out.lines().find(|l| l.contains("mWakefulness="))?;
    let value = line.split("mWakefulness=").nth(1)?.trim();
    let value = value.split_whitespace().next().unwrap_or(value);
    Some(value.eq_ignore_ascii_case("Awake"))
}

/// True when the `dumpsys window` output says `mDreamingLockscreen=true`
/// (the keyguard — clock lock screen or PIN/pola bouncer — is showing).
pub fn parse_locked(out: &str) -> bool {
    out.lines()
        .find(|l| l.contains("mDreamingLockscreen="))
        .map(|l| l.split("mDreamingLockscreen=").nth(1).map(|v| v.trim().starts_with("true")).unwrap_or(false))
        .unwrap_or(false)
}

#[derive(Clone, Copy, Default)]
struct DisplayState {
    /// `Some(true)` display on, `Some(false)` asleep, `None` unknown.
    awake: Option<bool>,
    /// Keyguard (lock screen / PIN bouncer) is showing.
    locked: bool,
}

/// Probe the phone: display on/off + keyguard visible (one adb call).
fn probe_display(phone: &RealPhone) -> DisplayState {
    let out = phone
        .adb
        .run(&[
            "-s",
            &phone.serial,
            "shell",
            "dumpsys power | grep mWakefulness= | head -1; dumpsys window | grep mDreamingLockscreen= | head -1",
        ])
        .unwrap_or_default();
    DisplayState {
        awake: parse_wakefulness(&out),
        // while the display is off the keyguard flag is meaningless
        locked: out.lines().any(|l| l.contains("mWakefulness=Awake")) && parse_locked(&out),
    }
}

fn run_stream(serial: String, adb: Adb, events: Sender<Event>, ctx: Option<egui::Context>, stop: Arc<AtomicBool>) {
    let phone = RealPhone::new(adb, serial);
    if let Some(ffmpeg) = find_ffmpeg() {
        if let H264End::Stopped = h264_loop(&phone, &ffmpeg, &events, &ctx, &stop) {
            return;
        }
        // screenrecord / ffmpeg pipeline not usable → slow fallback
    }
    info(&events, &ctx, false, None, true, false);
    screencap_loop(&phone, &events, &ctx, &stop);
}

// ===========================================================================
// Fast path: screenrecord (H.264) → ffmpeg → MJPEG frames
// ===========================================================================

/// If the display has been unchanged for this long while awake, the pipeline
/// is considered stuck and gets restarted.
const STALL_RESTART: Duration = Duration::from_secs(9);

fn h264_loop(phone: &RealPhone, ffmpeg: &PathBuf, events: &Sender<Event>, ctx: &Option<egui::Context>, stop: &Arc<AtomicBool>) -> H264End {
    let mut empty_attempts = 0u32;
    let mut last_size = (1080u32, 2400u32);
    let mut last_info: Option<(bool, bool, Option<(u32, u32)>)> = None; // (awake, locked, native)
    loop {
        if stop.load(Ordering::Relaxed) {
            return H264End::Stopped;
        }
        // A `screenrecord` started while the display is off keeps encoding a
        // black picture even after the screen is turned on again — so while
        // the phone is asleep we don't start the pipeline at all; we wait for
        // the display to wake (the monitor below ends a running pipeline as
        // soon as the display goes off).
        let ds = probe_display(phone);
        if ds.awake == Some(false) {
            if last_info != Some((false, false, Some(last_size))) {
                last_info = Some((false, false, Some(last_size)));
                info(events, ctx, true, Some(last_size), false, false);
            }
            sleep_unless_stopped(stop, Duration::from_millis(300));
            continue;
        }
        let (dw, dh) = match phone.screen_size() {
            Ok(sz) if sz.0 >= 64 && sz.1 >= 64 => sz,
            _ => last_size,
        };
        last_size = (dw, dh);
        let (w, h) = scale_target(dw, dh);
        let want = (true, ds.locked, Some((dw, dh)));
        if last_info != Some(want) {
            last_info = Some(want);
            info(events, ctx, true, Some((dw, dh)), true, ds.locked);
        }

        let size_arg = format!("{}x{}", w, h);
        let limit_arg = RECORD_SECONDS.to_string();
        let rec_cmd = phone.adb.std_command(&[
            "-s",
            &phone.serial,
            "exec-out",
            "screenrecord",
            "--output-format=h264",
            "--size",
            &size_arg,
            "--bit-rate",
            BITRATE,
            "--time-limit",
            &limit_arg,
            "-",
        ]);
        let mut rec = match rec_cmd.and_then(|mut c| {
            c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
            c.spawn().map_err(|e| format!("gagal menjalankan adb: {}", e))
        }) {
            Ok(c) => c,
            Err(_) => return H264End::NotViable,
        };
        let Some(rec_out) = rec.stdout.take() else { return H264End::NotViable };

        let vf = format!("scale={}:{},format=yuvj420p", w, h);
        let mut ff_cmd = Command::new(ffmpeg);
        ff_cmd
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-threads",
                "1",
                "-flags",
                "low_delay",
                "-probesize",
                "32",
                "-analyzeduration",
                "0",
                "-f",
                "h264",
                "-i",
                "pipe:0",
                "-an",
                "-vf",
                &vf,
                "-threads",
                "1",
                "-strict",
                "unofficial",
                "-f",
                "image2pipe",
                "-vcodec",
                "mjpeg",
                "-q:v",
                MJPEG_QUALITY,
                "-",
            ])
            .stdin(Stdio::from(rec_out))
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        // ffmpeg is a console program: without CREATE_NO_WINDOW every
        // pipeline start would pop up a black console window from the GUI app.
        crate::util::hide_window(&mut ff_cmd);
        let ff = ff_cmd.spawn();
        let mut ff = match ff {
            Ok(f) => f,
            Err(_) => {
                let _ = rec.kill();
                let _ = rec.wait();
                return H264End::NotViable;
            }
        };
        let Some(mut out) = ff.stdout.take() else { return H264End::NotViable };

        // Supervisor: kills both children when the reader finishes (EOF),
        // when Stop is requested, or when the monitor asks for a restart
        // (`kick`). Killing the local adb process closes the pipe and makes
        // the on-device screenrecord exit too.
        let done = Arc::new(AtomicBool::new(false));
        let kick = Arc::new(AtomicBool::new(false));
        let killer = {
            let done = done.clone();
            let kick = kick.clone();
            let stop = stop.clone();
            std::thread::spawn(move || {
                loop {
                    if done.load(Ordering::Relaxed) || stop.load(Ordering::Relaxed) || kick.load(Ordering::Relaxed) {
                        let _ = rec.kill();
                        let _ = ff.kill();
                        let _ = rec.wait();
                        let _ = ff.wait();
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            })
        };

        // Monitor: watches the phone's display state while streaming.
        //  - display turned off → end this pipeline (a screenrecord that ran
        //    through a screen-off stays black after the screen wakes); the
        //    loop above then waits for the display to come back and starts a
        //    fresh pipeline;
        //  - display awake but no bytes for STALL_RESTART → restart.
        let bytes_in = Arc::new(AtomicUsize::new(0));
        let locked_at_start = ds.locked;
        let monitor = {
            let done = done.clone();
            let kick = kick.clone();
            let stop = stop.clone();
            let bytes_in = bytes_in.clone();
            let phone = phone.clone();
            let ev_mon = events.clone();
            let ctx_mon = ctx.clone();
            let native = Some((dw, dh));
            std::thread::spawn(move || {
                let mut last_bytes = 0usize;
                let mut last_progress = Instant::now();
                let mut locked_was = locked_at_start;
                loop {
                    // sleep in small slices so we exit quickly on done/stop/kick
                    for _ in 0..12 {
                        if done.load(Ordering::Relaxed) || stop.load(Ordering::Relaxed) || kick.load(Ordering::Relaxed) {
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    let ds = probe_display(&phone);
                    if ds.awake == Some(false) {
                        // display went off mid-stream: tell the UI and end
                        // this pipeline (a restart happens on wake)
                        info(&ev_mon, &ctx_mon, true, native, false, false);
                        kick.store(true, Ordering::Relaxed);
                        return;
                    }
                    if ds.awake == Some(true) && ds.locked != locked_was {
                        locked_was = ds.locked;
                        info(&ev_mon, &ctx_mon, true, native, true, ds.locked);
                    }
                    if ds.awake == Some(true) {
                        let b = bytes_in.load(Ordering::Relaxed);
                        if b != last_bytes {
                            last_bytes = b;
                            last_progress = Instant::now();
                        } else if last_progress.elapsed() >= STALL_RESTART {
                            kick.store(true, Ordering::Relaxed);
                            return;
                        }
                    }
                }
            })
        };

        // Reader: ffmpeg's stdout is a back-to-back MJPEG stream.
        let min_gap = Duration::from_secs_f32(1.0 / MAX_FPS);
        let mut last_sent: Option<Instant> = None;
        let mut frames_in_attempt = 0usize;
        let mut split = JpegSplitter::default();
        let mut buf = [0u8; 65536];
        loop {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            match out.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    bytes_in.fetch_add(n, Ordering::Relaxed);
                    split.push(&buf[..n]);
                    while let Some(frame) = split.next_frame() {
                        frames_in_attempt += 1;
                        let now = Instant::now();
                        if last_sent.map(|t| now.duration_since(t) >= min_gap).unwrap_or(true) {
                            last_sent = Some(now);
                            if events.send(Event::RemoteFrame(Ok(frame))).is_err() {
                                break;
                            }
                            wake(ctx);
                        }
                    }
                }
                Err(_) => break,
            }
        }
        drop(out);
        done.store(true, Ordering::Relaxed);
        let _ = monitor.join();
        let _ = killer.join();
        let was_kicked = kick.load(Ordering::Relaxed);

        if stop.load(Ordering::Relaxed) {
            return H264End::Stopped;
        }
        if was_kicked {
            // display went off / pipeline restarted on purpose → not a
            // capability failure; the loop decides whether to wait or restart
            sleep_unless_stopped(stop, Duration::from_millis(80));
        } else if frames_in_attempt == 0 {
            empty_attempts += 1;
            if empty_attempts >= 2 {
                return H264End::NotViable;
            }
            sleep_unless_stopped(stop, Duration::from_millis(350));
        } else {
            empty_attempts = 0;
            // --time-limit reached: restart the pipeline right away
            sleep_unless_stopped(stop, Duration::from_millis(80));
        }
    }
}

// ===========================================================================
// Fallback: repeated screenshots (screencap -p)
// ===========================================================================

fn screencap_loop(phone: &RealPhone, events: &Sender<Event>, ctx: &Option<egui::Context>, stop: &AtomicBool) {
    loop {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let t0 = Instant::now();
        let res = phone.screenshot();
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let failed = res.is_err();
        let _ = events.send(Event::RemoteFrame(res));
        wake(ctx);
        if failed {
            sleep_unless_stopped(stop, Duration::from_millis(500));
        } else {
            let elapsed = t0.elapsed();
            let min = Duration::from_millis(120);
            if elapsed < min {
                sleep_unless_stopped(stop, min - elapsed);
            }
        }
    }
}

fn sleep_unless_stopped(stop: &AtomicBool, total: Duration) {
    let end = Instant::now() + total;
    while Instant::now() < end {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

// ===========================================================================
// Helpers
// ===========================================================================

/// Target capture size for the remote stream: long edge ≤ 1230 px (half of a
/// 1080×2460 phone), both dimensions even (required by AVC encoders), never
/// upscaled.
pub fn scale_target(w: u32, h: u32) -> (u32, u32) {
    let even = |v: f32| -> u32 { ((v.round() as u32) / 2 * 2).max(2) };
    let long = w.max(h).max(1) as f32;
    let k = (LONG_EDGE / long).min(1.0);
    (even(w.max(1) as f32 * k), even(h.max(1) as f32 * k))
}

/// Locate ffmpeg: next to the exe, `tools/ffmpeg` in the app/project folder,
/// `FFMPEG_PATH`, or `PATH`.
pub fn find_ffmpeg() -> Option<PathBuf> {
    let name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    if let Ok(p) = std::env::var("FFMPEG_PATH") {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("ffmpeg").join(name));
            candidates.push(dir.join("tools").join("ffmpeg").join(name));
            candidates.push(dir.join(name));
            let mut anc = dir.parent();
            for _ in 0..4 {
                let Some(a) = anc else { break };
                candidates.push(a.join("tools").join("ffmpeg").join(name));
                candidates.push(a.join("ffmpeg").join(name));
                anc = a.parent();
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("tools").join("ffmpeg").join(name));
        candidates.push(cwd.join("ffmpeg").join(name));
    }
    for c in candidates {
        if c.is_file() {
            return Some(c);
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let c = dir.join(name);
            if c.is_file() {
                return Some(c);
            }
        }
    }
    None
}

/// Incremental splitter for back-to-back JPEG frames (SOI `FF D8` … EOI
/// `FF D9`), as produced by `ffmpeg -f image2pipe -vcodec mjpeg`.
#[derive(Default)]
pub struct JpegSplitter {
    buf: Vec<u8>,
}

impl JpegSplitter {
    pub fn push(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(data);
    }

    /// Returns the next complete JPEG frame, if the buffer holds one.
    pub fn next_frame(&mut self) -> Option<Vec<u8>> {
        loop {
            let start = match find_pair(&self.buf, 0, [0xFF, 0xD8]) {
                Some(i) => i,
                None => {
                    // No SOI yet: drop garbage, keeping a trailing 0xFF that
                    // may be the first half of a split SOI marker.
                    if self.buf.len() > 4096 {
                        let last = *self.buf.last().unwrap();
                        self.buf.clear();
                        if last == 0xFF {
                            self.buf.push(last);
                        }
                    }
                    return None;
                }
            };
            if start > 0 {
                self.buf.drain(..start);
            }
            match find_pair(&self.buf, 2, [0xFF, 0xD9]) {
                Some(end) => {
                    let frame = self.buf[..end + 2].to_vec();
                    self.buf.drain(..end + 2);
                    return Some(frame);
                }
                None => {
                    // Guard against a runaway frame if the stream is corrupt.
                    if self.buf.len() > 8 * 1024 * 1024 {
                        self.buf.drain(..1);
                    }
                    return None;
                }
            }
        }
    }
}

fn find_pair(buf: &[u8], from: usize, pair: [u8; 2]) -> Option<usize> {
    if buf.len() < 2 || from + 2 > buf.len() {
        return None;
    }
    let mut i = from;
    while i + 1 < buf.len() {
        if buf[i] == pair[0] && buf[i + 1] == pair[1] {
            return Some(i);
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_targets() {
        assert_eq!(scale_target(1080, 2460), (540, 1230));
        // already small: never upscaled, stays even
        assert_eq!(scale_target(720, 1200), (720, 1200));
        assert_eq!(scale_target(720, 1280), (692, 1230));
        assert_eq!(scale_target(1080, 2400), (554, 1230));
        // odd dimensions become even
        let (w, h) = scale_target(1081, 2401);
        assert_eq!(w % 2, 0);
        assert_eq!(h % 2, 0);
        // degenerate input never panics
        assert_eq!(scale_target(0, 0), (2, 2));
    }

    #[test]
    fn wakefulness_parsing() {
        assert_eq!(parse_wakefulness("  mWakefulness=Awake\n"), Some(true));
        assert_eq!(parse_wakefulness("  mWakefulness=Asleep\n"), Some(false));
        assert_eq!(parse_wakefulness("mWakefulness=Dozing\n"), Some(false));
        assert_eq!(parse_wakefulness("mWakefulness=Dreaming"), Some(false));
        assert_eq!(parse_wakefulness("mWakefulnessChanging=false"), None);
        assert_eq!(parse_wakefulness("no power dump here"), None);
    }

    #[test]
    fn keyguard_parsing() {
        assert!(parse_locked("  mShowingDream=false mDreamingLockscreen=true mAwake=true\n"));
        assert!(parse_locked("mDreamingLockscreen=true"));
        assert!(!parse_locked("  mShowingDream=false mDreamingLockscreen=false\n"));
        assert!(!parse_locked("mDreamingLockscreen=falsetrue"));
        assert!(!parse_locked("no window dump here"));
    }

    #[test]
    fn jpeg_splitter_handles_chunked_streams() {
        fn fake_jpeg(n: usize, fill: u8) -> Vec<u8> {
            let mut v = vec![0xFF, 0xD8, 0xFF, 0xE0, fill];
            v.extend(std::iter::repeat_n(fill, n));
            v.extend_from_slice(&[0xFF, 0xD9]);
            v
        }
        let f1 = fake_jpeg(100, 1);
        let f2 = fake_jpeg(250, 2);
        let f3 = fake_jpeg(50, 3);
        // garbage before the first SOI is skipped
        let mut stream = vec![0x00, 0x11, 0x22];
        stream.extend_from_slice(&f1);
        stream.extend_from_slice(&f2);
        stream.extend_from_slice(&f3);

        let mut sp = JpegSplitter::default();
        let mut got: Vec<Vec<u8>> = Vec::new();
        // feed in awkward 7-byte chunks so markers get split across pushes
        for chunk in stream.chunks(7) {
            sp.push(chunk);
            while let Some(f) = sp.next_frame() {
                got.push(f);
            }
        }
        assert_eq!(got.len(), 3);
        assert_eq!(got[0], f1);
        assert_eq!(got[1], f2);
        assert_eq!(got[2], f3);
        assert!(sp.next_frame().is_none());

        // partial frame stays buffered until the rest arrives
        let mut sp2 = JpegSplitter::default();
        sp2.push(&f1[..40]);
        assert!(sp2.next_frame().is_none());
        sp2.push(&f1[40..]);
        assert_eq!(sp2.next_frame().unwrap(), f1);
    }
}
