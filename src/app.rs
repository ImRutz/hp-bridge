//! HPBridge Desktop — egui user interface.
//!
//! Layout: fixed sidebar (brand, active device, navigation, mode badge) +
//! top bar (page title, refresh, connection pill) + one scrolling page area.
//! All device/disk work is delegated to the worker thread (`worker.rs`).

use crate::core::ActiveMode;
use crate::device::FileEntry;
use crate::theme::{self, *};
use crate::util::now_ms;
use crate::widgets::{self, BtnKind};
use crate::worker::{Job, ToastKind};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, ScrollArea, Sense, Stroke, TextureHandle,
    TextureOptions, Ui, Vec2,
};
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

// ===========================================================================
// Pages
// ===========================================================================

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Notifications,
    Screen,
    Remote,
    Files,
    Photos,
    Clipboard,
    Notes,
    Device,
    Settings,
}

impl Page {
    pub const ALL: [Page; 10] = [
        Page::Home,
        Page::Notifications,
        Page::Screen,
        Page::Remote,
        Page::Files,
        Page::Photos,
        Page::Clipboard,
        Page::Notes,
        Page::Device,
        Page::Settings,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Page::Home => "home",
            Page::Notifications => "notifications",
            Page::Screen => "screen",
            Page::Remote => "remote",
            Page::Files => "files",
            Page::Photos => "photos",
            Page::Clipboard => "clipboard",
            Page::Notes => "notes",
            Page::Device => "device",
            Page::Settings => "settings",
        }
    }

    pub fn from_slug(s: &str) -> Option<Page> {
        Page::ALL.iter().copied().find(|p| p.slug() == s.trim().to_lowercase())
    }

    fn title(self) -> &'static str {
        match self {
            Page::Home => "Ringkasan",
            Page::Notifications => "Notifikasi",
            Page::Screen => "Layar HP",
            Page::Remote => "Remote HP",
            Page::Files => "Berkas",
            Page::Photos => "Cadangan Foto",
            Page::Clipboard => "Clipboard",
            Page::Notes => "Catatan",
            Page::Device => "Perangkat",
            Page::Settings => "Pengaturan",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Page::Home => "Semua yang penting dari HP kamu.",
            Page::Notifications => "Notifikasi HP yang tercatat dan masih aktif.",
            Page::Screen => "Lihat dan simpan tangkapan layar HP dari PC.",
            Page::Remote => "Kendalikan layar HP langsung dari PC — tap, swipe, dan ketik.",
            Page::Files => "Jelajahi penyimpanan HP dan pindahkan berkas.",
            Page::Photos => "Salin foto dari HP ke folder cadangan di PC.",
            Page::Clipboard => "Pindahkan teks bolak-balik antara PC dan HP.",
            Page::Notes => "Catatan cepat yang tersimpan lokal di PC.",
            Page::Device => "Koneksi USB dan Wi-Fi, adb, serta mode demo.",
            Page::Settings => "Folder cadangan, interval, dan data aplikasi.",
        }
    }

    fn nav_label(self) -> &'static str {
        match self {
            Page::Home => "Ringkasan",
            Page::Notifications => "Notifikasi",
            Page::Screen => "Layar HP",
            Page::Remote => "Remote HP",
            Page::Files => "Berkas",
            Page::Photos => "Cadangan Foto",
            Page::Clipboard => "Clipboard",
            Page::Notes => "Catatan",
            Page::Device => "Perangkat",
            Page::Settings => "Pengaturan",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Page::Home => "home",
            Page::Notifications => "bell",
            Page::Screen => "phone",
            Page::Remote => "remote",
            Page::Files => "folder",
            Page::Photos => "image",
            Page::Clipboard => "clipboard",
            Page::Notes => "note",
            Page::Device => "plug",
            Page::Settings => "settings",
        }
    }
}

// ===========================================================================
// Modal & toasts
// ===========================================================================

enum ModalAction {
    ClearNotifications,
    DeleteFile { path: String },
    DeleteNote { id: u64 },
    ClearClipboard,
}

struct Toast {
    kind: ToastKind,
    text: String,
    born: Instant,
    ttl: Duration,
}

enum Modal {
    Confirm {
        title: String,
        text: String,
        confirm: String,
        danger: bool,
        action: ModalAction,
    },
    Prompt {
        title: String,
        text: String,
        placeholder: String,
        confirm: String,
        value: String,
        error: Option<String>,
    },
}

// ===========================================================================
// App
// ===========================================================================

pub struct App {
    tx: Sender<Job>,
    rx: Receiver<crate::worker::Event>,
    snap: crate::core::Snapshot,
    page: Page,
    toasts: Vec<Toast>,
    modal: Option<Modal>,

    // notifications
    notif_tab: u8,
    notif_app: String,
    notif_query: String,

    // screen
    screen_tex: Option<TextureHandle>,
    screen_dim: Option<(u32, u32)>,
    screen_time: i64,
    screen_error: Option<String>,
    screen_busy: bool,
    screen_bytes: Option<Vec<u8>>,

    // files
    files_path: String,
    files_entries: Vec<FileEntry>,
    files_error: Option<String>,
    files_loading: bool,

    // photos
    photo_thumbs: HashMap<String, Option<TextureHandle>>,
    photos_busy: bool,

    // clipboard / notes
    clip_input: String,
    pending_clip: Option<String>,
    note_input: String,
    home_note_input: String,

    // device
    adb_ip: String,
    adb_port: String,
    adb_output: Option<(String, bool)>,

    // remote control
    pub(super) remote_live: bool,
    pub(super) remote_auto: bool,
    pub(super) remote_frame_at: i64,
    pub(super) remote_fps: f32,
    /// True when the stream is the fast H.264 pipeline (screenrecord + ffmpeg).
    pub(super) remote_fast: bool,
    /// Phone's real screen size (for mapping touches) when frames are scaled.
    pub(super) remote_native: Option<(u32, u32)>,
    /// Phone display is on (the fast stream pauses while the phone sleeps).
    pub(super) remote_awake: bool,
    /// Keyguard (lock screen / PIN bouncer) is showing on the phone.
    pub(super) remote_locked: bool,
    /// At least one live stream frame has been received since streaming started.
    pub(super) remote_have_frame: bool,
    remote_last_frame: Option<Instant>,
    pub(super) remote_err: Option<String>,
    pub(super) remote_press: Option<RemotePress>,
    pub(super) remote_scroll_acc: f32,
    pub(super) remote_text: String,
    last_page: Page,

    last_frame_repaint: Instant,
}

/// Press tracked on the Remote screen preview (device-pixel coordinates).
#[derive(Clone, Copy)]
pub(super) struct RemotePress {
    pub start: (f32, f32),
    pub last: (f32, f32),
    pub start_time: Instant,
    pub moved: bool,
}

/// Outcome of a completed press on the Remote preview (device pixels).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Gesture {
    Tap(u32, u32),
    Swipe(u32, u32, u32, u32, u32),
}

/// Decide what a completed press means: swipe when the pointer travelled,
/// a long press (held ≥ 550 ms in place) becomes a swipe to the same point
/// with 750 ms duration, otherwise a tap.
pub(super) fn classify_press(start: (f32, f32), end: (f32, f32), moved_flag: bool, held_ms: u64) -> Gesture {
    let px = |v: f32| v.max(0.0).round() as u32;
    let dx = end.0 - start.0;
    let dy = end.1 - start.1;
    let dist = (dx * dx + dy * dy).sqrt();
    if moved_flag && dist > 12.0 {
        let ms = (150.0 + dist * 0.30).clamp(140.0, 900.0) as u32;
        return Gesture::Swipe(px(start.0), px(start.1), px(end.0), px(end.1), ms);
    }
    if held_ms >= 550 {
        return Gesture::Swipe(px(start.0), px(start.1), px(start.0), px(start.1), 750);
    }
    Gesture::Tap(px(start.0), px(start.1))
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, core: crate::core::Core, initial_page: Page, force_demo: bool) -> App {
        theme::setup(&cc.egui_ctx);
        let (tx, rx) = crate::worker::spawn(core, Some(cc.egui_ctx.clone()));
        if force_demo {
            // Core already forces demo via CLI; nothing else to do here.
        }
        App {
            tx,
            rx,
            snap: crate::core::Snapshot::default(),
            page: initial_page,
            toasts: Vec::new(),
            modal: None,
            notif_tab: 0,
            notif_app: "all".into(),
            notif_query: String::new(),
            screen_tex: None,
            screen_dim: None,
            screen_time: 0,
            screen_error: None,
            screen_busy: false,
            screen_bytes: None,
            files_path: "/sdcard".into(),
            files_entries: Vec::new(),
            files_error: None,
            files_loading: false,
            photo_thumbs: HashMap::new(),
            photos_busy: false,
            clip_input: String::new(),
            pending_clip: None,
            note_input: String::new(),
            home_note_input: String::new(),
            adb_ip: "192.168.1.25".into(),
            adb_port: "5555".into(),
            adb_output: None,
            remote_live: false,
            remote_auto: true,
            remote_frame_at: 0,
            remote_fps: 0.0,
            remote_fast: false,
            remote_native: None,
            remote_awake: true,
            remote_locked: false,
            remote_have_frame: false,
            remote_last_frame: None,
            remote_err: None,
            remote_press: None,
            remote_scroll_acc: 0.0,
            remote_text: String::new(),
            last_page: Page::Home,
            last_frame_repaint: Instant::now(),
        }
    }

    // ------------------------------------------------------------------ jobs
    fn send(&self, job: Job) {
        let _ = self.tx.send(job);
    }

    /// Start (or keep) the live screen stream used by the Remote page.
    pub(super) fn start_remote(&mut self) {
        self.remote_auto = true;
        self.remote_live = true;
        self.remote_err = None;
        self.remote_fps = 0.0;
        self.remote_fast = false;
        self.remote_native = None;
        self.remote_awake = true;
        self.remote_locked = false;
        self.remote_have_frame = false;
        self.remote_last_frame = None;
        self.remote_press = None;
        self.remote_scroll_acc = 0.0;
        self.send(Job::RemoteStream(true));
    }

    /// Stop streaming (leaving the page, device change, or manual stop).
    pub(super) fn stop_remote(&mut self) {
        if self.remote_live {
            self.send(Job::RemoteStream(false));
        }
        self.remote_live = false;
        self.remote_fps = 0.0;
        // keep remote_fast / remote_native so the last frame's engine label
        // stays accurate after stopping (they are reset by start_remote)
        self.remote_last_frame = None;
        self.remote_press = None;
        self.remote_scroll_acc = 0.0;
    }

    fn push_toast(&mut self, kind: ToastKind, text: impl Into<String>) {
        let text = text.into();
        // collapse duplicates that are still visible
        if let Some(t) = self.toasts.iter_mut().find(|t| t.text == text) {
            t.born = Instant::now();
            return;
        }
        self.toasts.push(Toast { kind, text, born: Instant::now(), ttl: Duration::from_millis(4600) });
        if self.toasts.len() > 5 {
            let overflow = self.toasts.len() - 5;
            self.toasts.drain(0..overflow);
        }
    }

    fn request_screenshot(&mut self) {
        if self.screen_busy {
            return;
        }
        self.screen_busy = true;
        self.screen_error = None;
        self.send(Job::Screenshot);
    }

    fn request_dir(&mut self, path: &str) {
        self.files_loading = true;
        self.files_error = None;
        self.files_path = path.to_string();
        self.send(Job::ListDir(path.to_string()));
    }

    fn open_confirm(&mut self, title: &str, text: &str, confirm: &str, danger: bool, action: ModalAction) {
        self.modal = Some(Modal::Confirm {
            title: title.into(),
            text: text.into(),
            confirm: confirm.into(),
            danger,
            action,
        });
    }

    // ---------------------------------------------------------------- events
    fn drain_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                crate::worker::Event::Snapshot(s) => self.apply_snapshot(ctx, *s),
                crate::worker::Event::Toast { kind, text } => self.push_toast(kind, text),
                crate::worker::Event::Screenshot(res) => {
                    self.screen_busy = false;
                    match res {
                        Ok(bytes) => self.set_screenshot(ctx, &bytes),
                        Err(e) => {
                            self.screen_error = Some(e);
                        }
                    }
                }
                crate::worker::Event::Dir { path, entries } => {
                    self.files_loading = false;
                    self.files_path = path;
                    match entries {
                        Ok(list) => {
                            self.files_entries = list;
                            self.files_error = None;
                        }
                        Err(e) => {
                            self.files_entries.clear();
                            self.files_error = Some(e);
                        }
                    }
                }
                crate::worker::Event::BackupDone { result } => {
                    self.photos_busy = false;
                    if let Ok(s) = &result {
                        if s.copied > 0 {
                            // drop cached thumbs of files that no longer exist on disk
                            let dir = self.snap.backup_dir.clone();
                            self.photo_thumbs.retain(|name, _| Path::new(&dir).join(name).exists());
                        }
                    }
                }
                crate::worker::Event::AdbOutput { title, output, ok } => {
                    self.adb_output = Some((format!("$ {}\n{}", title, output.trim()), ok));
                }
                crate::worker::Event::StreamInfo { fast, native, awake, locked } => {
                    if self.remote_live {
                        self.remote_fast = fast;
                        self.remote_native = native;
                        self.remote_awake = awake;
                        self.remote_locked = locked;
                    }
                }
                crate::worker::Event::RemoteFrame(res) => {
                    if !self.remote_live {
                        continue; // stale frame after stopping
                    }
                    match res {
                        Ok(bytes) => {
                            self.remote_have_frame = true;
                            let now = Instant::now();
                            if let Some(prev) = self.remote_last_frame {
                                let dt = prev.elapsed().as_secs_f32().max(0.001);
                                let fps = (1.0 / dt).min(30.0);
                                self.remote_fps = if self.remote_fps <= 0.0 { fps } else { self.remote_fps * 0.7 + fps * 0.3 };
                            }
                            self.remote_last_frame = Some(now);
                            self.remote_frame_at = now_ms();
                            self.remote_err = None;
                            self.set_screenshot(ctx, &bytes);
                        }
                        Err(e) => {
                            self.remote_err = Some(e);
                        }
                    }
                }
            }
        }
    }

    fn apply_snapshot(&mut self, ctx: &egui::Context, s: crate::core::Snapshot) {
        let prev_mode = self.snap.active_mode;
        let prev_serial = self.snap.active_serial.clone();
        let prev_backup_dir = self.snap.backup_dir.clone();
        let prev_clip_len = self.snap.clipboard.len();
        self.snap = s;

        let device_changed = prev_mode != self.snap.active_mode || prev_serial != self.snap.active_serial;
        if device_changed {
            // new phone (or demo <-> real): reset per-device views
            self.stop_remote();
            self.remote_auto = true;
            self.remote_frame_at = 0;
            self.files_path = "/sdcard".into();
            self.files_entries.clear();
            self.files_error = None;
            self.files_loading = false;
            self.screen_tex = None;
            self.screen_dim = None;
            self.screen_error = None;
            self.screen_bytes = None;
            self.screen_busy = false;
            self.photo_thumbs.clear();
            self.notif_app = "all".into();
            self.notif_query.clear();
            self.notif_tab = 0;
            self.clip_input.clear();
            self.pending_clip = None;
            if self.snap.active_mode != ActiveMode::None {
                self.request_dir("/sdcard");
                self.request_screenshot();
            }
        }
        if prev_backup_dir != self.snap.backup_dir {
            self.photo_thumbs.clear();
        }
        // pending clipboard send succeeded?
        if self.snap.clipboard.len() != prev_clip_len {
            if let (Some(pending), Some(top)) = (self.pending_clip.clone(), self.snap.clipboard.first()) {
                if top.direction == "pc" && top.text == pending {
                    self.clip_input.clear();
                    self.pending_clip = None;
                }
            }
        }
        let _ = ctx;
    }

    fn set_screenshot(&mut self, ctx: &egui::Context, bytes: &[u8]) {
        match decode_image(bytes) {
            Some((w, h, img)) => {
                match &mut self.screen_tex {
                    Some(tex) => tex.set(img, TextureOptions::LINEAR),
                    None => self.screen_tex = Some(ctx.load_texture("hpb-screen", img, TextureOptions::LINEAR)),
                }
                self.screen_dim = Some((w, h));
                self.screen_time = now_ms();
                self.screen_error = None;
                self.screen_bytes = Some(bytes.to_vec());
            }
            None => {
                self.screen_error = Some("Tangkapan layar tidak bisa dibaca sebagai gambar".into());
            }
        }
    }

    // ----------------------------------------------------------------- modal
    fn render_modal(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.modal.take() else { return };
        let screen = ctx.viewport_rect();
        // Order::Middle keeps the dim layer above the panels (Background) but
        // below the modal window (Foreground), so the dialog itself stays crisp.
        let dim_layer = egui::LayerId::new(egui::Order::Middle, egui::Id::unique("hpb-modal-dim"));
        ctx.layer_painter(dim_layer).rect_filled(screen, 0.0, Color32::from_black_alpha(170));

        let mut submitted = false;
        let mut cancel = false;

        let frame = Frame::new()
            .fill(SURFACE)
            .stroke(Stroke::new(1.0, Color32::from_rgb(0x2a, 0x3c, 0x5c)))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(22));

        egui::Window::new("hpb-modal")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .fade_in(false)
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(420.0);
                match &mut modal {
                    Modal::Confirm { title, text, confirm, danger, .. } => {
                        ui.label(rich(title.as_str(), 700, 16.5, TEXT));
                        ui.add_space(6.0);
                        ui.add(egui::Label::new(rich(text.as_str(), 400, 12.8, MUTED)).wrap());
                        ui.add_space(16.0);
                        ui.horizontal(|ui| {
                            if widgets::button(ui, "Batal", None, BtnKind::Soft).clicked() {
                                cancel = true;
                            }
                            if widgets::button(ui, confirm.as_str(), None, if *danger { BtnKind::Danger } else { BtnKind::Primary }).clicked() {
                                submitted = true;
                            }
                        });
                    }
                    Modal::Prompt { title, text, placeholder, confirm, value, error } => {
                        ui.label(rich(title.as_str(), 700, 16.5, TEXT));
                        ui.add_space(6.0);
                        ui.add(egui::Label::new(rich(text.as_str(), 400, 12.8, MUTED)).wrap());
                        ui.add_space(12.0);
                        let resp = widgets::text_input(ui, value, placeholder.as_str(), 376.0);
                        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            submitted = true;
                        }
                        if !resp.has_focus() && value.is_empty() && error.is_none() {
                            resp.request_focus();
                        }
                        if let Some(err) = error {
                            ui.add_space(4.0);
                            ui.label(rich(err.as_str(), 500, 12.0, DANGER));
                        }
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            if widgets::button(ui, "Batal", None, BtnKind::Soft).clicked() {
                                cancel = true;
                            }
                            if widgets::button(ui, confirm.as_str(), None, BtnKind::Primary).clicked() {
                                submitted = true;
                            }
                        });
                    }
                }
            });

        if cancel {
            return;
        }
        if submitted {
            if let Some(reopen) = self.apply_modal(modal) {
                self.modal = Some(reopen);
            }
        } else {
            // still open: put it back for the next frame
            self.modal = Some(modal);
        }
    }

    fn apply_modal(&mut self, modal: Modal) -> Option<Modal> {
        match modal {
            Modal::Confirm { action, .. } => {
                match action {
                    ModalAction::ClearNotifications => self.send(Job::ClearNotifications),
                    ModalAction::DeleteFile { path } => {
                        self.files_loading = true;
                        self.send(Job::Delete { path });
                    }
                    ModalAction::DeleteNote { id } => self.send(Job::DeleteNote(id)),
                    ModalAction::ClearClipboard => self.send(Job::ClearClipboard),
                }
                None
            }
            Modal::Prompt { title, text, placeholder, confirm, value, error: _ } => {
                let raw = value.trim().to_string();
                let invalid = if raw.is_empty() {
                    Some("Nama folder masih kosong".to_string())
                } else if raw.contains('/') || raw.contains('\\') || raw == "." || raw == ".." {
                    Some("Nama folder tidak boleh mengandung / atau ..".to_string())
                } else {
                    None
                };
                if let Some(err) = invalid {
                    return Some(Modal::Prompt { title, text, placeholder, confirm, value, error: Some(err) });
                }
                let base = self.files_path.trim_end_matches('/').to_string();
                let path = format!("{}/{}", base, raw);
                self.send(Job::Mkdir { path });
                None
            }
        }
    }

    // ---------------------------------------------------------------- toasts
    fn render_toasts(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        self.toasts.retain(|t| now.duration_since(t.born) < t.ttl);
        if self.toasts.is_empty() {
            return;
        }
        egui::Area::new(egui::Id::unique("hpb-toasts"))
            .order(egui::Order::Foreground)
            .anchor(Align2::RIGHT_BOTTOM, [-22.0, -20.0])
            .interactable(false)
            .show(ctx, |ui| {
                ui.with_layout(Layout::bottom_up(Align::RIGHT), |ui| {
                    for t in self.toasts.iter().rev() {
                        let (fg, ico) = match t.kind {
                            ToastKind::Ok => (ACCENT, "check"),
                            ToastKind::Err => (DANGER, "info"),
                            ToastKind::Info => (AMBER, "info"),
                        };
                        Frame::new()
                            .fill(Color32::from_rgb(0x11, 0x1c, 0x31))
                            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(60, 80, 112, 200)))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.set_max_width(420.0);
                                ui.horizontal(|ui| {
                                    let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                                    widgets::icon(ui.painter(), r, ico, fg);
                                    ui.add(egui::Label::new(rich(t.text.as_str(), 500, 12.5, TEXT)).wrap());
                                });
                            });
                        ui.add_space(6.0);
                    }
                });
            });
    }
}

fn decode_image(bytes: &[u8]) -> Option<(u32, u32, egui::ColorImage)> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = (img.width(), img.height());
    let color = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
    Some((w, h, color))
}

// ===========================================================================
// eframe::App
// ===========================================================================

impl eframe::App for App {
    /// Stop the Remote HP stream gracefully so its child processes (adb
    /// `screenrecord` client + ffmpeg) are killed instead of lingering as
    /// orphans after the window closes.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.remote_live {
            self.send(Job::RemoteStream(false));
            std::thread::sleep(Duration::from_millis(260));
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        self.drain_events(ctx);
        if self.page != self.last_page {
            if self.last_page == Page::Remote {
                self.stop_remote();
            }
            self.remote_auto = true;
            self.last_page = self.page;
        }
        self.render_sidebar(ui);
        self.render_topbar(ui);
        self.render_page(ui);
        self.render_toasts(ctx);
        self.render_modal(ctx);

        // Keep the UI responsive to worker events. The worker also wakes us
        // immediately (ctx.request_repaint) whenever it sends something; this
        // timer is the fallback.
        let fast = self.remote_live || self.screen_busy || self.photos_busy || self.files_loading || !self.toasts.is_empty();
        let wait = if fast { 80 } else { 350 };
        if self.last_frame_repaint.elapsed() >= Duration::from_millis(wait as u64) {
            self.last_frame_repaint = Instant::now();
            ctx.request_repaint_after(Duration::from_millis(wait));
        } else {
            ctx.request_repaint_after(Duration::from_millis(wait));
        }
    }
}

mod pages;

// ===========================================================================
// Small helpers shared with the page renderers (in app/pages.rs)
// ===========================================================================

impl App {
    pub(crate) fn toast(&mut self, kind: ToastKind, text: impl Into<String>) {
        self.push_toast(kind, text)
    }
    #[allow(dead_code)]
    pub(crate) fn toast_info(&mut self, text: impl Into<String>) {
        self.push_toast(ToastKind::Info, text)
    }
    pub(crate) fn open_new_folder_modal(&mut self) {
        let base = self.files_path.clone();
        self.modal = Some(Modal::Prompt {
            title: "Folder baru".into(),
            text: if base == "/sdcard" {
                "Dibuat di penyimpanan HP (/sdcard).".into()
            } else {
                format!("Dibuat di dalam {}.", base)
            },
            placeholder: "Nama folder".into(),
            confirm: "Buat folder".into(),
            value: String::new(),
            error: None,
        });
    }
    pub(crate) fn ask_delete_file(&mut self, name: &str, path: &str, is_dir: bool) {
        let text = if is_dir {
            format!("{} akan dihapus permanen dari HP beserta seluruh isinya. Tindakan ini tidak bisa dibatalkan.", name)
        } else {
            format!("{} akan dihapus permanen dari HP. Tindakan ini tidak bisa dibatalkan.", name)
        };
        self.open_confirm(if is_dir { "Hapus folder ini?" } else { "Hapus berkas ini?" }, &text, "Hapus", true, ModalAction::DeleteFile { path: path.to_string() });
    }
    pub(crate) fn ask_delete_note(&mut self, id: u64, text: &str) {
        let preview: String = text.chars().take(140).collect();
        let preview = if text.chars().count() > 140 { format!("{}…", preview) } else { preview };
        self.modal = Some(Modal::Confirm {
            title: "Hapus catatan ini?".into(),
            text: preview,
            confirm: "Hapus".into(),
            danger: true,
            action: ModalAction::DeleteNote { id },
        });
    }
    pub(crate) fn ask_clear_notifications(&mut self) {
        self.open_confirm(
            "Hapus semua notifikasi?",
            "Semua riwayat notifikasi di aplikasi akan dihapus. Notifikasi yang masih aktif di HP bisa terdeteksi lagi pada pemeriksaan berikutnya.",
            "Hapus semua",
            true,
            ModalAction::ClearNotifications,
        );
    }
    pub(crate) fn ask_clear_clipboard(&mut self) {
        self.open_confirm(
            "Bersihkan riwayat clipboard?",
            "Semua teks yang tersimpan di riwayat clipboard akan dihapus. Isi clipboard di HP dan PC tidak ikut berubah.",
            "Bersihkan",
            true,
            ModalAction::ClearClipboard,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn press_classification() {
        // short press in place → tap
        assert_eq!(classify_press((100.0, 200.0), (102.0, 201.0), false, 120), Gesture::Tap(100, 200));
        // small jitter while held ≥ 550 ms → long press = swipe in place
        assert_eq!(
            classify_press((100.0, 200.0), (105.0, 203.0), true, 800),
            Gesture::Swipe(100, 200, 100, 200, 750)
        );
        // drag → swipe with duration proportional to distance
        assert_eq!(
            classify_press((540.0, 2000.0), (540.0, 500.0), true, 400),
            Gesture::Swipe(540, 2000, 540, 500, 600)
        );
        // very short drag still gets a sane minimum-ish duration
        match classify_press((10.0, 10.0), (10.0, 30.0), true, 40) {
            Gesture::Swipe(_, _, _, _, ms) => assert!((140..=900).contains(&ms)),
            other => panic!("expected swipe, got {:?}", other),
        }
        // pointer released outside the image → coordinates clamp to ≥ 0
        assert_eq!(classify_press((-5.0, -10.0), (-5.0, -10.0), false, 100), Gesture::Tap(0, 0));
    }
}
