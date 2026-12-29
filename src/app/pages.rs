//! Page renderers + app chrome (sidebar, topbar). Part of the `app` module so
//! it can touch `App`'s private state directly.

use super::*;
use crate::core::ActiveMode;
use crate::device::{join_path, ClipboardRead};
use crate::store::{AppNotification, BackupEntry, ClipItem, Note};
use crate::theme;
use crate::util::{fmt_bytes, fmt_clock, fmt_datetime, fmt_day_time, fmt_relative};
use crate::widgets::{self, BtnKind};
use crate::worker::{Job, ToastKind};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, Pos2, Rect, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, Vec2,
};
use std::path::Path;
use std::time::Instant;

enum RowAction {
    Open(String),
    Pull(String),
    Delete(String, bool),
}

impl App {
    // ======================================================================
    // Chrome: sidebar + top bar
    // ======================================================================
    pub(super) fn render_sidebar(&mut self, ui: &mut Ui) {
        let panel = egui::Panel::left("hpb-sidebar")
            .resizable(false)
            .exact_size(238.0)
            .frame(Frame::new().fill(SIDEBAR).inner_margin(Margin { left: 14, right: 14, top: 18, bottom: 14 }));
        panel.show(ui, |ui| {
            // Brand ---------------------------------------------------------
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                ui.painter().rect_filled(rect, CornerRadius::same(11), ACCENT);
                ui.painter().rect_filled(
                    Rect::from_min_max(Pos2::new(rect.left(), rect.top() + 20.0), rect.max),
                    CornerRadius { nw: 0, ne: 0, sw: 11, se: 11 },
                    Color32::from_rgb(0x0e, 0x74, 0x90),
                );
                widgets::icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(22.0)), "phone", Color32::from_rgb(0x04, 0x16, 0x1c));
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.add_space(1.0);
                    ui.label(theme::rich("HPBridge", 800, 18.0, TEXT));
                    ui.label(theme::rich("HP ↔ PC Desktop", 500, 10.5, FAINT));
                });
            });
            ui.add_space(14.0);

            // Active device chip --------------------------------------------
            self.sidebar_device_chip(ui);
            ui.add_space(14.0);

            // Navigation ------------------------------------------------------
            let active = self.page;
            for p in Page::ALL {
                if self.nav_item(ui, p, p == active) {
                    self.page = p;
                }
                ui.add_space(3.0);
            }

            // Footer ----------------------------------------------------------
            let rest = ui.available_height() - 56.0;
            if rest > 0.0 {
                ui.add_space(rest);
            }
            let mode = self.snap.active_mode;
            let (dot, label, col) = match mode {
                ActiveMode::Demo => (AMBER, "Mode Demo", AMBER),
                ActiveMode::Real => (ACCENT, "Perangkat fisik", ACCENT),
                ActiveMode::None => (DANGER, "Tidak ada perangkat", DANGER),
            };
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, dot);
                ui.label(theme::rich(label, 600, 11.0, col));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(theme::rich("v1.0.0", 500, 10.5, FAINT));
                });
            });
        });
    }

    fn sidebar_device_chip(&mut self, ui: &mut Ui) {
        let mode = self.snap.active_mode;
        let dev = self.snap.device.clone();
        Frame::new()
            .fill(SURFACE)
            .stroke(Stroke::new(1.0, LINE))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(9), accent_a(26));
                    let ic = if mode == ActiveMode::Real { "usb" } else { "phone" };
                    widgets::icon(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(17.0)), ic, ACCENT);
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        let name = dev.as_ref().map(|d| d.model.clone()).unwrap_or_else(|| "Tidak ada perangkat".into());
                        ui.label(theme::rich(widgets::ellipsize(&name, 19), 600, 12.5, TEXT));
                        let sub = match mode {
                            ActiveMode::Demo => "Perangkat demo · semua fitur aktif".to_string(),
                            ActiveMode::Real => format!(
                                "Android {} · {}",
                                dev.as_ref().map(|d| d.android.clone()).unwrap_or_default(),
                                conn_label(dev.as_ref().map(|d| d.connection.as_str()).unwrap_or("usb"))
                            ),
                            ActiveMode::None => "Sambungkan HP lewat USB / Wi-Fi".to_string(),
                        };
                        ui.label(theme::rich(widgets::ellipsize(&sub, 27), 400, 10.5, MUTED));
                    });
                });
            });
    }

    fn nav_item(&self, ui: &mut Ui, page: Page, active: bool) -> bool {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), Sense::click());
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            if active {
                p.rect_filled(rect, CornerRadius::same(10), accent_a(24));
                p.rect_filled(
                    Rect::from_min_size(Pos2::new(rect.left(), rect.center().y - 9.0), Vec2::new(3.0, 18.0)),
                    CornerRadius::same(2),
                    ACCENT,
                );
            } else if resp.hovered() {
                p.rect_filled(rect, CornerRadius::same(10), white_a(8));
            }
            let fg = if active { ACCENT } else if resp.hovered() { TEXT } else { MUTED };
            widgets::icon(
                p,
                Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.center().y - 9.0), Vec2::splat(18.0)),
                page.icon(),
                fg,
            );
            p.text(
                Pos2::new(rect.left() + 42.0, rect.center().y),
                Align2::LEFT_CENTER,
                page.nav_label(),
                theme::f(if active { 700 } else { 500 }, 13.0),
                if active { Color32::WHITE } else { fg },
            );
            if page == Page::Notifications {
                let count = self.snap.notifications.iter().filter(|n| n.active()).count();
                if count > 0 {
                    let txt = if count > 99 { "99+".to_string() } else { count.to_string() };
                    let badge = Rect::from_center_size(Pos2::new(rect.right() - 22.0, rect.center().y), Vec2::new(26.0, 18.0));
                    p.rect_filled(badge, CornerRadius::same(9), accent_a(34));
                    p.text(badge.center(), Align2::CENTER_CENTER, txt, theme::f(700, 10.0), ACCENT);
                }
            }
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        resp.clicked()
    }

    fn mode_pill(&self, ui: &mut Ui) {
        match self.snap.active_mode {
            ActiveMode::Demo => {
                widgets::pill_with_dot(ui, "Mode Demo", AMBER, amber_a(26), true);
            }
            ActiveMode::Real => {
                widgets::pill_with_dot(ui, "Perangkat fisik", ACCENT, accent_a(26), true);
            }
            ActiveMode::None => {
                widgets::pill_with_dot(ui, "Tidak ada perangkat", DANGER, danger_a(26), true);
            }
        }
    }

    pub(super) fn render_topbar(&mut self, ui: &mut Ui) {
        let frame = Frame::new().fill(BG).inner_margin(Margin { left: 26, right: 26, top: 18, bottom: 10 });
        egui::Panel::top("hpb-topbar").resizable(false).frame(frame).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(theme::rich(self.page.title(), 800, 23.0, TEXT));
                    ui.add_space(1.0);
                    ui.label(theme::rich(self.page.subtitle(), 400, 12.3, MUTED));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.mode_pill(ui);
                    ui.add_space(6.0);
                    if widgets::button(ui, "Segarkan", Some("refresh"), BtnKind::Soft)
                        .on_hover_text("Muat ulang status perangkat dan notifikasi")
                        .clicked()
                    {
                        self.send(Job::Refresh);
                        if matches!(self.page, Page::Home | Page::Screen) {
                            self.request_screenshot();
                        }
                        if self.page == Page::Files {
                            let p = self.files_path.clone();
                            self.request_dir(&p);
                        }
                        if self.page == Page::Photos {
                            self.toast(ToastKind::Info, "Daftar cadangan diperbarui");
                        }
                    }
                });
            });
        });
    }

    // ======================================================================
    // Central page area
    // ======================================================================
    pub(super) fn render_page(&mut self, ui: &mut Ui) {
        let frame = Frame::new().fill(BG).inner_margin(Margin { left: 26, right: 26, top: 6, bottom: 18 });
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt(("hpb-page", self.page.slug()))
                .auto_shrink([false, false])
                .show(ui, |ui| match self.page {
                    Page::Home => self.page_home(ui),
                    Page::Notifications => self.page_notifications(ui),
                    Page::Screen => self.page_screen(ui),
                    Page::Remote => self.page_remote(ui),
                    Page::Files => self.page_files(ui),
                    Page::Photos => self.page_photos(ui),
                    Page::Clipboard => self.page_clipboard(ui),
                    Page::Notes => self.page_notes(ui),
                    Page::Device => self.page_device(ui),
                    Page::Settings => self.page_settings(ui),
                });
        });
    }

    // ======================================================================
    // HOME
    // ======================================================================
    fn page_home(&mut self, ui: &mut Ui) {
        let avail = ui.available_width();
        let two = avail >= 900.0;
        let right_w = 320.0_f32;
        if two {
            let lw = (avail - right_w - 16.0).max(420.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.allocate_ui_with_layout(Vec2::new(lw, 0.0), Layout::top_down(Align::LEFT), |ui| self.home_left(ui));
                ui.allocate_ui_with_layout(Vec2::new(right_w, 0.0), Layout::top_down(Align::LEFT), |ui| self.home_right(ui));
            });
        } else {
            self.home_left(ui);
            ui.add_space(14.0);
            self.home_right(ui);
        }
    }

    fn home_left(&mut self, ui: &mut Ui) {
        self.home_device_card(ui);
        ui.add_space(14.0);
        self.home_quick_actions(ui);
        ui.add_space(14.0);
        let avail = ui.available_width();
        if avail >= 740.0 {
            let note_w = 292.0_f32.min(avail * 0.40);
            let left_w = avail - note_w - 14.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                ui.allocate_ui_with_layout(Vec2::new(left_w, 0.0), Layout::top_down(Align::LEFT), |ui| self.home_notif_card(ui));
                ui.allocate_ui_with_layout(Vec2::new(note_w, 0.0), Layout::top_down(Align::LEFT), |ui| self.home_note_card(ui));
            });
        } else {
            self.home_notif_card(ui);
            ui.add_space(14.0);
            self.home_note_card(ui);
        }
    }

    fn home_device_card(&mut self, ui: &mut Ui) {
        let dev = self.snap.device.clone();
        let mode = self.snap.active_mode;
        let active_notifs = self.snap.notifications.iter().filter(|n| n.active()).count();
        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    widgets::eyebrow(ui, "Perangkat aktif", ACCENT);
                    ui.add_space(4.0);
                    let name = dev.as_ref().map(|d| d.model.clone()).unwrap_or_else(|| "Tidak ada perangkat terhubung".into());
                    ui.label(theme::rich(name, 800, 24.0, TEXT));
                    ui.add_space(1.0);
                    let sub = match (mode, &dev) {
                        (ActiveMode::Demo, Some(d)) => format!("Simulasi perangkat · {}", d.serial),
                        (ActiveMode::Real, Some(d)) => format!("Android {} · {} · {}", d.android, conn_label(&d.connection), d.serial),
                        _ => "Sambungkan HP lewat USB atau Wi-Fi, lalu buka halaman Perangkat.".to_string(),
                    };
                    ui.label(theme::rich(sub, 400, 12.3, MUTED));
                });
                ui.with_layout(Layout::right_to_left(Align::TOP), |ui| match mode {
                    ActiveMode::Demo => {
                        widgets::pill_with_dot(ui, "Mode Demo", AMBER, amber_a(28), true);
                    }
                    ActiveMode::Real => {
                        widgets::pill_with_dot(ui, "Terhubung", ACCENT, accent_a(26), true);
                    }
                    ActiveMode::None => {
                        widgets::pill_with_dot(ui, "Terputus", DANGER, danger_a(26), true);
                    }
                });
            });

            if let Some(d) = &dev {
                ui.add_space(16.0);
                let avail = ui.available_width();
                let col_w = ((avail - 18.0) / 2.0).floor();
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    // Battery
                    ui.allocate_ui_with_layout(Vec2::new(col_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                        ui.horizontal(|ui| {
                            ui.label(theme::rich("Baterai", 500, 11.8, MUTED));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let val = match &d.battery {
                                    Some(b) => format!("{}%{}", b.level, if b.charging { " · mengisi daya" } else { "" }),
                                    None => "—".into(),
                                };
                                ui.label(theme::rich(val, 700, 12.3, TEXT));
                            });
                        });
                        ui.add_space(5.0);
                        match &d.battery {
                            Some(b) => {
                                let col = if b.level <= 20 { DANGER } else if b.level <= 50 && !b.charging { AMBER } else { ACCENT };
                                widgets::bar(ui, b.level as f32 / 100.0, col, col_w, 8.0);
                                ui.add_space(3.0);
                                let note = match b.temperature {
                                    Some(t) => format!("Suhu {}°C", format!("{:.0}", t)),
                                    None => "Tanpa data suhu".into(),
                                };
                                ui.label(theme::rich(note, 400, 11.0, FAINT));
                            }
                            None => {
                                ui.label(theme::rich("Data baterai tidak tersedia", 400, 11.5, FAINT));
                            }
                        }
                    });
                    // Storage
                    ui.allocate_ui_with_layout(Vec2::new(col_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                        ui.horizontal(|ui| {
                            ui.label(theme::rich("Penyimpanan", 500, 11.8, MUTED));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let val = match &d.storage {
                                    Some(s) if s.total_bytes > 0 => format!("{} / {}", fmt_bytes(s.used_bytes), fmt_bytes(s.total_bytes)),
                                    _ => "—".into(),
                                };
                                ui.label(theme::rich(val, 700, 12.3, TEXT));
                            });
                        });
                        ui.add_space(5.0);
                        match &d.storage {
                            Some(s) if s.total_bytes > 0 => {
                                let frac = s.used_bytes as f32 / s.total_bytes as f32;
                                let pct = (frac * 100.0).round() as u32;
                                let col = if pct >= 90 { DANGER } else if pct >= 70 { AMBER } else { BLUE };
                                widgets::bar(ui, frac, col, col_w, 8.0);
                                ui.add_space(3.0);
                                ui.label(theme::rich(format!("{}% terpakai · {} bebas", pct, fmt_bytes(s.total_bytes.saturating_sub(s.used_bytes))), 400, 11.0, FAINT));
                            }
                            _ => {
                                ui.label(theme::rich("Data penyimpanan tidak tersedia", 400, 11.5, FAINT));
                            }
                        }
                    });
                });
            }

            ui.add_space(16.0);
            let tiles: [(&str, String); 4] = match &dev {
                Some(d) => [
                    ("Android", d.android.clone()),
                    ("Koneksi", conn_label(&d.connection).to_string()),
                    ("Pengisian", match &d.battery { Some(b) if b.charging => "Mengisi daya".into(), Some(_) => "Dilepas".into(), None => "—".into() }),
                    ("Notifikasi", active_notifs.to_string()),
                ],
                None => [
                    ("Android", "—".into()),
                    ("Koneksi", "—".into()),
                    ("Pengisian", "—".into()),
                    ("Notifikasi", active_notifs.to_string()),
                ],
            };
            let gap = 10.0;
            let avail = ui.available_width();
            let tw = ((avail - gap * 3.0) / 4.0).floor();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (label, value) in &tiles {
                    spec_tile(ui, tw, label, value);
                }
            });
        });
    }

    fn home_quick_actions(&mut self, ui: &mut Ui) {
        let items: [(&str, &str, &str); 4] = [
            ("Tangkapan Layar", "Ambil layar HP sekarang", "monitor"),
            ("Cadangkan Foto", "Salin foto baru ke PC", "image"),
            ("Kirim Clipboard", "PC → HP dalam sekali klik", "clipboard"),
            ("Tulis Catatan", "Simpan ide cepat di PC", "note"),
        ];
        let gap = 12.0;
        let avail = ui.available_width();
        // 4 in a row on wide screens, 2x2 when the column is narrower.
        let cols = if avail >= 660.0 { 4 } else if avail >= 320.0 { 2 } else { 1 };
        let w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor().max(120.0);
        let mut idx = 0usize;
        while idx < items.len() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for j in 0..cols {
                    let k = idx + j;
                    if k >= items.len() {
                        break;
                    }
                    let (title, sub, ic) = items[k];
                    if quick_tile(ui, w, ic, title, sub) {
                        match k {
                            0 => self.page = Page::Screen,
                            1 => {
                                self.page = Page::Photos;
                                if self.snap.active_mode != ActiveMode::None && !self.photos_busy {
                                    self.photos_busy = true;
                                    self.send(Job::BackupNow);
                                }
                            }
                            2 => self.page = Page::Clipboard,
                            3 => self.page = Page::Notes,
                            _ => {}
                        }
                    }
                }
            });
            ui.add_space(gap);
            idx += cols;
        }
    }

    fn home_notif_card(&mut self, ui: &mut Ui) {
        let items: Vec<AppNotification> = self.snap.notifications.iter().take(5).cloned().collect();
        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    widgets::eyebrow(ui, "Terbaru", ACCENT);
                    ui.add_space(2.0);
                    ui.label(theme::rich("Notifikasi masuk", 700, 16.0, TEXT));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.link(theme::rich("Lihat semua", 600, 12.0, ACCENT)).clicked() {
                        self.page = Page::Notifications;
                    }
                });
            });
            ui.add_space(8.0);
            if items.is_empty() {
                ui.add_space(6.0);
                ui.label(theme::rich("Belum ada notifikasi. Begitu ada pesan masuk di HP, ringkasannya muncul di sini.", 400, 12.0, FAINT));
                ui.add_space(6.0);
            } else {
                let muted: Vec<String> = self.snap.muted.iter().map(|m| m.pkg.clone()).collect();
                for n in &items {
                    let m = muted.iter().any(|p| p == &n.pkg);
                    home_notif_row(ui, n, m);
                    ui.add_space(4.0);
                }
            }
        });
    }

    fn home_note_card(&mut self, ui: &mut Ui) {
        let notes: Vec<Note> = self.snap.notes.iter().take(3).cloned().collect();
        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    widgets::eyebrow(ui, "Catatan cepat", ACCENT);
                    ui.add_space(2.0);
                    ui.label(theme::rich("Simpan pengingat", 700, 16.0, TEXT));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.link(theme::rich("Semua catatan", 600, 12.0, ACCENT)).clicked() {
                        self.page = Page::Notes;
                    }
                });
            });
            ui.add_space(8.0);
            let w = ui.available_width();
            widgets::text_area(ui, &mut self.home_note_input, "Tulis ide, link, atau pengingat…", 3, w);
            ui.add_space(8.0);
            if widgets::button(ui, "Simpan catatan", Some("note"), BtnKind::Primary).clicked() {
                let text = self.home_note_input.trim().to_string();
                if text.is_empty() {
                    self.toast(ToastKind::Err, "Catatan masih kosong");
                } else {
                    self.home_note_input.clear();
                    self.send(Job::SaveNote(text));
                }
            }
            ui.add_space(8.0);
            if notes.is_empty() {
                ui.label(theme::rich("Belum ada catatan. Tulis di atas atau buka halaman Catatan.", 400, 11.5, FAINT));
            } else {
                for n in &notes {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(Rect::from_min_size(rect.min + Vec2::new(0.0, 6.0), Vec2::new(2.5, rect.height() - 12.0)), CornerRadius::same(1), accent_a(150));
                    let font = theme::f(500, 12.2);
                    let line1 = widgets::fit_text(p, &n.text.replace('\n', " "), &font, rect.width() - 16.0);
                    p.text(Pos2::new(rect.left() + 10.0, rect.top() + 15.0), Align2::LEFT_CENTER, line1, font, TEXT_SOFT);
                    p.text(
                        Pos2::new(rect.left() + 10.0, rect.top() + 33.0),
                        Align2::LEFT_CENTER,
                        format!("Dari PC · {}", fmt_relative(n.updated_at)),
                        theme::f(400, 10.5),
                        FAINT,
                    );
                }
            }
        });
    }

    fn home_right(&mut self, ui: &mut Ui) {
        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    widgets::eyebrow(ui, "Layar HP", ACCENT);
                    ui.add_space(2.0);
                    ui.label(theme::rich("Lihat layar dari PC", 700, 16.0, TEXT));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::button_small(ui, "Perbesar", None, BtnKind::Soft).clicked() {
                        self.page = Page::Screen;
                    }
                });
            });
            ui.add_space(10.0);
            self.screen_preview(ui, 430.0);
            ui.add_space(8.0);
            let (desc, can_retry) = self.screen_desc();
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(theme::rich(desc, 400, 11.5, if self.screen_error.is_some() { DANGER } else { MUTED })).wrap());
            });
            if can_retry && widgets::button_small(ui, "Ambil ulang", Some("refresh"), BtnKind::Ghost).clicked() {
                self.request_screenshot();
            }
        });
    }

    fn screen_desc(&self) -> (String, bool) {
        let dev = self.snap.device.as_ref();
        if let Some(err) = &self.screen_error {
            return (format!("Gagal memuat layar: {}", err), true);
        }
        match (dev, self.screen_dim) {
            (Some(d), Some((w, h))) => (
                format!(
                    "{} · {} · {} piksel · {}{}",
                    d.model,
                    if d.demo { "contoh layar demo" } else { "tangkapan terbaru" },
                    format!("{} × {}", w, h),
                    fmt_clock(self.screen_time),
                    ""
                ),
                true,
            ),
            (Some(d), None) => (format!("{} · memuat tangkapan layar…", d.model), false),
            _ => ("Tidak ada perangkat terhubung.".to_string(), false),
        }
    }

    /// Shared screenshot preview. `max_h` limits the rendered height.
    fn screen_preview(&mut self, ui: &mut Ui, max_h: f32) {
        if let Some(tex) = &self.screen_tex {
            let (w, h) = self.screen_dim.unwrap_or((720, 1600));
            let avail_w = ui.available_width().max(80.0);
            let scale = (avail_w / w as f32).min(max_h / h as f32);
            let size = Vec2::new((w as f32 * scale).floor(), (h as f32 * scale).floor());
            ui.vertical_centered(|ui| {
                ui.add(egui::Image::new(egui::load::SizedTexture::new(tex.id(), size)).corner_radius(14));
            });
        } else if let Some(err) = self.screen_error.clone() {
            widgets::empty_state(ui, "monitor", "Gagal memuat layar", &err);
            ui.add_space(6.0);
            ui.vertical_centered(|ui| {
                if widgets::button_small(ui, "Coba lagi", Some("refresh"), BtnKind::Soft).clicked() {
                    self.request_screenshot();
                }
            });
        } else {
            widgets::empty_state(ui, "monitor", "Mengambil layar…", "Tangkapan layar HP akan muncul di sini.");
        }
    }

    // ======================================================================
    // NOTIFICATIONS
    // ======================================================================
    fn page_notifications(&mut self, ui: &mut Ui) {
        let all: Vec<AppNotification> = self.snap.notifications.clone();
        let muted: Vec<String> = self.snap.muted.iter().map(|m| m.pkg.clone()).collect();
        let is_muted = |n: &AppNotification| muted.iter().any(|p| p == &n.pkg);
        let mode = self.snap.active_mode;

        // Toolbar --------------------------------------------------------
        widgets::card_tight().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                for (i, label) in ["Semua", "Aktif", "Diabaikan"].iter().enumerate() {
                    if seg_button(ui, label, self.notif_tab == i as u8) {
                        self.notif_tab = i as u8;
                    }
                }
                ui.add_space(4.0);
                let search_w = (ui.available_width() - 150.0).clamp(170.0, 560.0);
                widgets::text_input(ui, &mut self.notif_query, "Cari aplikasi, judul, atau isi…", search_w);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let can_clear = !all.is_empty();
                    let clicked = ui
                        .add_enabled_ui(can_clear, |ui| widgets::button(ui, "Hapus semua", Some("trash"), BtnKind::Danger))
                        .inner
                        .clicked();
                    if clicked {
                        self.ask_clear_notifications();
                    }
                });
            });
            if self.notif_app != "all" || !self.notif_query.is_empty() || self.notif_tab != 0 {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let mut reset = false;
                    if !self.notif_query.is_empty() || self.notif_tab != 0 || self.notif_app != "all" {
                        if ui.link(theme::rich("Reset filter", 600, 11.5, ACCENT)).clicked() {
                            reset = true;
                        }
                    }
                    if reset {
                        self.notif_query.clear();
                        self.notif_tab = 0;
                        self.notif_app = "all".into();
                    }
                });
            }
        });
        ui.add_space(10.0);

        if all.is_empty() {
            if mode == ActiveMode::None {
                widgets::empty_state(ui, "bell", "Tidak ada perangkat terhubung", "Sambungkan HP lewat USB atau Wi-Fi untuk mulai memantau notifikasi.");
            } else {
                widgets::empty_state(ui, "bell", "Belum ada notifikasi", "Notifikasi dari HP akan muncul di sini begitu perangkat terhubung dan ada yang masuk.");
            }
            return;
        }

        // App chips ------------------------------------------------------
        let mut counts: Vec<(String, String, [u8; 3], usize)> = Vec::new();
        for n in &all {
            if let Some(c) = counts.iter_mut().find(|c| c.0 == n.pkg) {
                c.3 += 1;
            } else {
                counts.push((n.pkg.clone(), n.app_name.clone(), n.app_color, 1));
            }
        }
        counts.sort_by(|a, b| b.3.cmp(&a.3).then_with(|| a.1.cmp(&b.1)));
        if self.notif_app != "all" && !counts.iter().any(|c| c.0 == self.notif_app) {
            let name = all.iter().find(|n| n.pkg == self.notif_app).map(|n| n.app_name.clone()).unwrap_or_else(|| self.notif_app.clone());
            counts.push((self.notif_app.clone(), name, [100, 116, 139], 0));
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            if app_chip(ui, "Semua aplikasi", None, 0, self.notif_app == "all") {
                self.notif_app = "all".into();
            }
            for (pkg, name, color, count) in &counts {
                if app_chip(ui, name, Some(*color), *count, self.notif_app == *pkg) {
                    self.notif_app = pkg.clone();
                }
            }
        });
        ui.add_space(8.0);

        // Filter ---------------------------------------------------------
        let q = self.notif_query.trim().to_lowercase();
        let filtered: Vec<AppNotification> = all
            .iter()
            .filter(|n| match self.notif_tab {
                1 => n.active(),
                2 => is_muted(n),
                _ => true,
            })
            .filter(|n| self.notif_app == "all" || n.pkg == self.notif_app)
            .filter(|n| q.is_empty() || format!("{} {} {} {}", n.app_name, n.pkg, n.title, n.body).to_lowercase().contains(&q))
            .cloned()
            .collect();
        let active_count = all.iter().filter(|n| n.active()).count();
        let muted_count = all.iter().filter(|n| is_muted(n)).count();
        ui.label(theme::rich(
            format!("{} dari {} notifikasi ditampilkan · {} aktif · {} diabaikan", filtered.len(), all.len(), active_count, muted_count),
            400,
            11.5,
            FAINT,
        ));
        ui.add_space(8.0);

        if filtered.is_empty() {
            widgets::empty_state(ui, "search", "Tidak ada yang cocok", "Coba ganti filter, kata kunci, atau pilih aplikasi lain.");
            return;
        }
        for n in &filtered {
            let m = is_muted(n);
            self.notif_card(ui, n, m);
            ui.add_space(8.0);
        }
    }

    fn notif_card(&mut self, ui: &mut Ui, n: &AppNotification, muted: bool) {
        let removed = !n.active();
        let is_demo = self.snap.active_mode == ActiveMode::Demo;
        Frame::new()
            .fill(SURFACE)
            .stroke(Stroke::new(1.0, if muted { amber_a(70) } else { LINE }))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    let (tile, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                    widgets::app_tile(ui.painter(), tile, &n.app_short, n.app_color);
                    let action_w = if is_demo { 74.0 } else { 38.0 };
                    let text_w = (ui.available_width() - action_w - 8.0).max(120.0);
                    ui.allocate_ui_with_layout(Vec2::new(text_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                            ui.label(theme::rich(&n.app_name, 600, 12.3, if removed { FAINT } else { MUTED }));
                            ui.label(theme::rich(format!("· {}", fmt_relative(n.received_at)), 400, 11.0, FAINT));
                            if n.ongoing {
                                widgets::pill(ui, "BERJALAN", ACCENT, accent_a(26));
                            }
                            if muted {
                                widgets::pill(ui, "DIABAIKAN", AMBER, amber_a(26));
                            }
                            if removed {
                                widgets::pill(ui, "SUDAH HILANG", MUTED, white_a(14));
                            }
                        });
                        if !n.title.is_empty() {
                            ui.add(egui::Label::new(theme::rich(&n.title, 700, 13.5, if removed { MUTED } else { TEXT })).wrap());
                        }
                        if !n.body.is_empty() {
                            ui.add(egui::Label::new(theme::rich(&n.body, 400, 12.4, if removed { FAINT } else { MUTED })).wrap());
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if is_demo && n.active() && !n.ongoing {
                            if widgets::icon_button(ui, "trash", true).on_hover_text("Hapus notifikasi").clicked() {
                                self.send(Job::Dismiss(n.key.clone()));
                            }
                        }
                        let (icon, tip, new_muted) = if muted {
                            ("bell", "Tampilkan lagi aplikasi ini", false)
                        } else {
                            ("mute", "Abaikan aplikasi ini", true)
                        };
                        if widgets::icon_button(ui, icon, false).on_hover_text(tip).clicked() {
                            self.send(Job::Mute { pkg: n.pkg.clone(), name: n.app_name.clone(), muted: new_muted });
                        }
                    });
                });
            });
    }

    // ======================================================================
    // SCREEN
    // ======================================================================
    fn page_screen(&mut self, ui: &mut Ui) {
        let mode = self.snap.active_mode;
        if mode == ActiveMode::None {
            widgets::empty_state(ui, "monitor", "Tidak ada perangkat terhubung", "Sambungkan HP lewat USB atau Wi-Fi, lalu buka halaman Perangkat.");
            return;
        }
        let model = self.snap.device.as_ref().map(|d| d.model.clone()).unwrap_or_else(|| "perangkat".into());
        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    widgets::eyebrow(ui, "Tangkapan layar", ACCENT);
                    ui.add_space(3.0);
                    ui.label(theme::rich(format!("Layar {}", model), 700, 17.0, TEXT));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let can = !self.screen_busy && mode != ActiveMode::None;
                    let clicked = ui
                        .add_enabled_ui(can, |ui| widgets::button(ui, "Ambil Ulang", Some("refresh"), BtnKind::Soft))
                        .inner
                        .clicked();
                    if clicked {
                        self.request_screenshot();
                    }
                    ui.add_space(2.0);
                    let can_save = self.screen_bytes.is_some() && !self.screen_busy;
                    let save = ui
                        .add_enabled_ui(can_save, |ui| widgets::button(ui, "Simpan PNG", Some("download"), BtnKind::Primary))
                        .inner
                        .clicked();
                    if save {
                        self.save_screenshot_dialog();
                    }
                    if let Some((w, h)) = self.screen_dim {
                        ui.add_space(2.0);
                        widgets::pill(ui, &format!("{} × {}", w, h), TEXT_SOFT, white_a(16));
                    }
                });
            });
            ui.add_space(12.0);
            Frame::new()
                .fill(Color32::from_rgb(0x05, 0x09, 0x14))
                .stroke(Stroke::new(1.0, LINE))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if self.screen_busy {
                        ui.add_space(220.0);
                        ui.vertical_centered(|ui| {
                            ui.spinner();
                            ui.add_space(6.0);
                            ui.label(theme::rich("Mengambil layar…", 500, 12.0, MUTED));
                        });
                        ui.add_space(220.0);
                    } else {
                        self.screen_preview(ui, 560.0);
                    }
                });
            ui.add_space(10.0);
            let (desc, can_retry) = self.screen_desc();
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(theme::rich(desc, 400, 12.0, if self.screen_error.is_some() { DANGER } else { MUTED })).wrap());
                if can_retry && self.screen_error.is_some() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::button_small(ui, "Coba lagi", Some("refresh"), BtnKind::Soft).clicked() {
                            self.request_screenshot();
                        }
                    });
                }
            });
        });
    }

    fn save_screenshot_dialog(&mut self) {
        if self.screen_bytes.is_none() {
            self.request_screenshot();
            self.toast(ToastKind::Info, "Sedang mengambil tangkapan layar — coba simpan sebentar lagi");
            return;
        }
        let bytes = self.screen_bytes.clone().unwrap_or_default();
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Simpan tangkapan layar")
            .set_file_name(format!("tangkapan-layar-{}.png", stamp))
            .add_filter("PNG", &["png"])
            .save_file()
        {
            let p = if path.extension().is_none() { path.with_extension("png") } else { path };
            match std::fs::write(&p, &bytes) {
                Ok(_) => self.toast(ToastKind::Ok, format!("Tersimpan di {}", p.display())),
                Err(e) => self.toast(ToastKind::Err, format!("Gagal menyimpan: {}", e)),
            }
        }
    }

    // ======================================================================
    // REMOTE (kontrol layar HP: lihat live, tap, swipe, tombol, ketik)
    // ======================================================================
    fn page_remote(&mut self, ui: &mut Ui) {
        let mode = self.snap.active_mode;
        let is_real = mode == ActiveMode::Real;
        if !self.remote_live && self.remote_auto && mode != ActiveMode::None {
            self.start_remote();
        }
        let (dw, dh) = self.screen_dim.unwrap_or((720, 1600));
        let device_name = self.snap.device.as_ref().map(|d| d.model.clone()).unwrap_or_else(|| "Perangkat".into());
        let live = self.remote_live;
        let fps = self.remote_fps;
        let fast = self.remote_fast;

        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    widgets::eyebrow(ui, "Kendali jarak jauh", ACCENT);
                    ui.add_space(3.0);
                    ui.label(theme::rich("Remote layar HP", 700, 17.0, TEXT));
                    ui.add_space(2.0);
                    let sub = if live {
                        let engine = if is_real {
                            if fast {
                                "H.264"
                            } else {
                                "screencap"
                            }
                        } else {
                            "demo"
                        };
                        let sleep_note = if is_real && !self.remote_awake { " · layar HP mati" } else { "" };
                        format!("{} · layar {} × {} · {:.1} fps · {}{}", device_name, dw, dh, fps, engine, sleep_note)
                    } else {
                        format!("{} · siaran layar berhenti", device_name)
                    };
                    ui.label(theme::rich(sub, 400, 12.0, MUTED));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if live {
                        if widgets::button(ui, "Hentikan Live", Some("x"), BtnKind::Soft).clicked() {
                            self.stop_remote();
                            self.remote_auto = false;
                        }
                    } else if widgets::button(ui, "Mulai Live", Some("refresh"), BtnKind::Primary).clicked() {
                        self.start_remote();
                    }
                    ui.add_space(4.0);
                    if live {
                        widgets::pill_with_dot(ui, "LIVE", ACCENT, accent_a(26), true);
                    } else {
                        widgets::pill_with_dot(ui, "BERHENTI", MUTED, white_a(14), true);
                    }
                });
            });
        });
        ui.add_space(12.0);

        let avail = ui.available_width();
        if avail >= 820.0 {
            let left_w = 304.0_f32.min(avail * 0.34);
            let right_w = avail - left_w - 14.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                ui.allocate_ui_with_layout(Vec2::new(left_w, 0.0), Layout::top_down(Align::LEFT), |ui| self.remote_screen(ui, is_real));
                ui.allocate_ui_with_layout(Vec2::new(right_w, 0.0), Layout::top_down(Align::LEFT), |ui| self.remote_controls(ui, is_real));
            });
        } else {
            self.remote_screen(ui, is_real);
            ui.add_space(12.0);
            self.remote_controls(ui, is_real);
        }
    }

    /// Live screen preview + pointer mapping. Returns nothing; sends Tap/Swipe
    /// jobs through the worker when a gesture completes.
    fn remote_screen(&mut self, ui: &mut Ui, is_real: bool) {
        let (dw, dh) = self.screen_dim.unwrap_or((720, 1600));
        // Touch coordinates go to the phone's real pixels even when the
        // streamed frames are scaled down (H.264 fast mode).
        let (nw, nh) = self.remote_native.unwrap_or((dw, dh));
        // While the phone display is off and no live frame has arrived yet,
        // don't show the stale black one-shot screenshot — show a hint instead.
        let show_sleep_placeholder = is_real && !self.remote_awake && !self.remote_have_frame;
        let tex_id = if show_sleep_placeholder { None } else { self.screen_tex.as_ref().map(|t| t.id()) };
        let mut action: Option<Gesture> = None;
        let mut wake_clicked = false;

        widgets::card_tight().show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Keyguard visible: warn (above the preview so it is visible
            // without scrolling) that the secure PIN/pattern screen is masked
            // by Android — screenrecord/screencap capture black there.
            if is_real && self.remote_awake && self.remote_locked {
                ui.horizontal_top(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    widgets::icon(ui.painter(), r, "info", AMBER);
                    ui.add(egui::Label::new(theme::rich(
                        "Layar kunci HP tampil. PIN/pola dilindungi Android: swipe-up di sini memunculkan layar PIN yang terekam hitam. Buka kunci langsung di HP — setelah terbuka, HP bisa dikendalikan penuh dari Remote ini.",
                        500,
                        11.3,
                        AMBER,
                    )).wrap());
                });
                ui.add_space(8.0);
            }
            let avail_w = ui.available_width();
            // Keep the whole phone screen inside the 820px-tall default window
            // so the bottom edge (gesture bar / unlock hint) is reachable.
            let max_h = 500.0_f32;
            let scale = (avail_w / dw as f32).min(max_h / dh as f32);
            let size = Vec2::new((dw as f32 * scale).floor().max(90.0), (dh as f32 * scale).floor().max(90.0));

            match tex_id {
                Some(id) => {
                    ui.vertical_centered(|ui| {
                        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
                        let p = ui.painter().clone();
                        p.rect_filled(rect.expand(3.0), CornerRadius::same(14), Color32::from_rgb(0x05, 0x08, 0x12));
                        p.image(id, rect, Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)), Color32::WHITE);
                        if !is_real {
                            return;
                        }
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                        }
                        let to_dev = |pos: Pos2| -> (f32, f32) {
                            let nx = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                            let ny = ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
                            ((nx * (nw as f32 - 1.0)).round(), (ny * (nh as f32 - 1.0)).round())
                        };
                        let now = Instant::now();
                        if resp.is_pointer_button_down_on() {
                            if let Some(pos) = resp.interact_pointer_pos() {
                                let dev = to_dev(pos);
                                match &mut self.remote_press {
                                    None => {
                                        self.remote_press = Some(RemotePress { start: dev, last: dev, start_time: now, moved: false });
                                    }
                                    Some(press) => {
                                        press.last = dev;
                                        let dx = dev.0 - press.start.0;
                                        let dy = dev.1 - press.start.1;
                                        if dx * dx + dy * dy > 14.0 * 14.0 {
                                            press.moved = true;
                                        }
                                    }
                                }
                            }
                        } else if let Some(press) = self.remote_press.take() {
                            let held_ms = now.duration_since(press.start_time).as_millis() as u64;
                            action = Some(classify_press(press.start, press.last, press.moved, held_ms));
                        }
                        // Mouse wheel → vertical swipe on the phone screen.
                        if resp.hovered() {
                            let delta_y = ui.input(|i| i.smooth_scroll_delta.y);
                            if delta_y.abs() > 0.5 {
                                self.remote_scroll_acc += delta_y;
                                // don't let the outer page scroll while scrolling the phone
                                ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
                                if self.remote_scroll_acc.abs() >= 24.0 {
                                    let wheel_up = self.remote_scroll_acc > 0.0;
                                    self.remote_scroll_acc = 0.0;
                                    let cx = (dw as f32 - 1.0) * 0.5;
                                    let a = dh as f32 * 0.34;
                                    let b = dh as f32 * 0.66;
                                    let (from_y, to_y) = if wheel_up { (a, b) } else { (b, a) };
                                    action = Some(Gesture::Swipe(
                                        cx.round() as u32,
                                        from_y.round() as u32,
                                        cx.round() as u32,
                                        to_y.round() as u32,
                                        190,
                                    ));
                                }
                            }
                        }
                    });
                }
                None => {
                    if is_real && !self.remote_awake {
                        widgets::empty_state(
                            ui,
                            "power",
                            "Layar HP mati",
                            "Tekan Bangunkan Layar untuk menyalakan layar HP dari jauh — siaran mulai otomatis setelah layar menyala.",
                        );
                    } else {
                        widgets::empty_state(ui, "monitor", "Menunggu layar HP…", "Tekan Mulai Live untuk mengambil tangkapan layar dari HP.");
                    }
                }
            }
            // Remote wake: the phone can still be woken from here while its
            // display is off (tap/swipe/key/text keep working through adb).
            if is_real && !self.remote_awake {
                ui.add_space(10.0);
                ui.vertical_centered(|ui| {
                    if widgets::button(ui, "Bangunkan Layar", Some("power"), BtnKind::Primary).clicked() {
                        wake_clicked = true;
                    }
                });
                ui.add_space(2.0);
                ui.add(egui::Label::new(theme::rich(
                    "HP sedang tidur. Tekan Bangunkan Layar (atau tombol Power di kanan) untuk menyalakannya. Jika HP memakai PIN/pola, buka kunci langsung di HP — layar PIN dilindungi Android dan tidak bisa direkam.",
                    400,
                    11.3,
                    AMBER,
                )).wrap());
            }
            ui.add_space(8.0);
            if let Some(err) = self.remote_err.clone() {
                ui.add(egui::Label::new(theme::rich(format!("Gagal mengambil layar: {}", err), 400, 11.5, DANGER)).wrap());
            } else if self.remote_frame_at > 0 {
                let engine = if !self.remote_live {
                    String::new()
                } else if is_real {
                    if self.remote_fast {
                        " · H.264 (screenrecord + ffmpeg)".to_string()
                    } else {
                        " · screencap (lambat — ffmpeg tidak ditemukan / screenrecord gagal)".to_string()
                    }
                } else {
                    " · demo".to_string()
                };
                ui.add(egui::Label::new(theme::rich(
                    format!("Frame terakhir {} · {} × {}{}", fmt_clock(self.remote_frame_at), dw, dh, engine),
                    400,
                    11.3,
                    FAINT,
                )).wrap());
            }
            ui.add_space(3.0);
            if is_real {
                ui.add(egui::Label::new(theme::rich(
                    "Klik = tap · tahan = tekan lama · geser = swipe · scroll = gulir",
                    400,
                    11.3,
                    FAINT,
                )).wrap());
            } else {
                ui.add(egui::Label::new(theme::rich(
                    "Mode demo: layar hanya contoh statis — kontrol sentuh & ketik aktif untuk perangkat fisik.",
                    400,
                    11.3,
                    AMBER,
                )).wrap());
            }
        });

        if wake_clicked {
            self.send(Job::Wake);
        }
        match action {
            Some(Gesture::Tap(x, y)) => self.send(Job::Tap { x, y }),
            Some(Gesture::Swipe(x1, y1, x2, y2, ms)) => self.send(Job::Swipe { x1, y1, x2, y2, ms }),
            None => {}
        }
    }

    fn remote_controls(&mut self, ui: &mut Ui, is_real: bool) {
        // Hardware / navigation buttons --------------------------------------
        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::eyebrow(ui, "Tombol HP", ACCENT);
            ui.add_space(3.0);
            ui.label(theme::rich("Navigasi & tombol fisik", 700, 16.0, TEXT));
            ui.add_space(10.0);
            let keys: [(&str, &str, u32); 6] = [
                ("back", "Kembali", 4),
                ("home", "Home", 3),
                ("recents", "Recents", 187),
                ("power", "Power", 26),
                ("vol-up", "Volume +", 24),
                ("vol-down", "Volume −", 25),
            ];
            let gap = 8.0;
            let total = ui.available_width();
            let key_w = ((total - gap * 5.0) / 6.0).floor().clamp(58.0, 112.0);
            let mut pressed: Option<u32> = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (ic, label, code) in keys {
                    if key_tile(ui, key_w, ic, label, is_real) {
                        pressed = Some(code);
                    }
                }
            });
            if let Some(code) = pressed {
                self.send(Job::Key(code));
            }
            if !is_real {
                ui.add_space(6.0);
                ui.label(theme::rich("Tombol dinonaktifkan di mode demo.", 400, 11.3, AMBER));
            }
        });
        ui.add_space(12.0);

        // Text input ---------------------------------------------------------
        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::eyebrow(ui, "Ketik ke HP", ACCENT);
            ui.add_space(3.0);
            ui.label(theme::rich("Kirim teks ke kolom yang sedang aktif", 700, 16.0, TEXT));
            ui.add_space(10.0);
            let avail = ui.available_width();
            let field_w = (avail - 186.0).max(150.0);
            let mut send = false;
            let mut enter = false;
            ui.horizontal(|ui| {
                let resp = widgets::text_input(ui, &mut self.remote_text, "Tulis teks (ASCII)…", field_w);
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    send = true;
                }
                ui.add_space(2.0);
                let can_send = is_real && !self.remote_text.trim().is_empty();
                if ui
                    .add_enabled_ui(can_send, |ui| widgets::button(ui, "Kirim", Some("send"), BtnKind::Primary))
                    .inner
                    .clicked()
                {
                    send = true;
                }
                ui.add_space(2.0);
                if ui
                    .add_enabled_ui(is_real, |ui| widgets::button(ui, "Enter", None, BtnKind::Soft))
                    .inner
                    .clicked()
                {
                    enter = true;
                }
            });
            if send && is_real {
                let text = self.remote_text.trim().to_string();
                if text.is_empty() {
                    self.toast(ToastKind::Err, "Tulis teks yang mau dikirim dulu");
                } else if !text.is_ascii() {
                    // keep the text so the user can fix it, but tell them what happens
                    let cleaned = crate::real::sanitize_input_text(&text);
                    if cleaned.is_empty() {
                        self.toast(ToastKind::Err, "Teks non-ASCII tidak bisa dikirim lewat input text");
                    } else {
                        self.remote_text.clear();
                        self.send(Job::InputText(text));
                    }
                } else {
                    self.remote_text.clear();
                    self.send(Job::InputText(text));
                }
            }
            if enter && is_real {
                self.send(Job::Key(66));
            }
            ui.add_space(8.0);
            ui.add(egui::Label::new(theme::rich(
                "Teks dikirim ke kolom input yang sedang fokus di HP. Hanya huruf, angka, dan simbol ASCII yang didukung `input text` — emoji/aksara lain tidak bisa dikirim; ketik langsung di HP untuk itu.",
                400,
                11.3,
                FAINT,
            )).wrap());
        });
        ui.add_space(12.0);

        // Tips ----------------------------------------------------------------
        widgets::card_tight().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                widgets::icon(ui.painter(), r, "info", FAINT);
                ui.vertical(|ui| {
                    ui.label(theme::rich("Tentang siaran layar", 600, 12.0, TEXT_SOFT));
                    ui.add(egui::Label::new(theme::rich(
                        "Mode cepat: `screenrecord` (encoder H.264 hardware HP) didekode ffmpeg → hingga 30 fps. Android hanya mengirim frame saat isi layar berubah, jadi angka fps rendah saat layar diam dan naik saat ada gerakan/animasi. Saat layar HP mati, siaran cepat dijeda; tekan Bangunkan Layar (atau tombol Power) untuk menyalakan layar HP dari jauh, lalu siaran dimulai ulang otomatis. Fallback `screencap -p` (±1–2 fps) hanya dipakai bila ffmpeg tidak ada / screenrecord gagal. Tiap aksi dikirim sebagai `input tap / swipe / text / keyevent` dan diproses langsung tanpa menunggu frame. Catatan: layar kunci ber-PIN/pola dilindungi Android (secure window) — swipe-up di pratinjau membuka layar PIN yang terekam hitam dan screencap gagal; buka kunci langsung di HP. Siaran berhenti otomatis saat pindah halaman atau Hentikan Live.",
                        400,
                        11.3,
                        FAINT,
                    )).wrap());
                });
            });
        });
    }

    // ======================================================================
    // FILES
    // ======================================================================
    fn page_files(&mut self, ui: &mut Ui) {
        let mode = self.snap.active_mode;
        if mode == ActiveMode::None {
            widgets::empty_state(ui, "folder", "Tidak ada perangkat terhubung", "Sambungkan HP lewat USB atau Wi-Fi, lalu buka halaman Perangkat.");
            return;
        }
        widgets::card_tight().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let path = self.files_path.clone();
                let parts: Vec<&str> = path.trim_start_matches("/sdcard").split('/').filter(|s| !s.is_empty()).collect();
                if crumb_button(ui, "Penyimpanan HP", parts.is_empty()) {
                    self.request_dir("/sdcard");
                }
                let mut acc = String::from("/sdcard");
                for (i, part) in parts.iter().enumerate() {
                    ui.label(theme::rich("/", 500, 12.0, FAINT));
                    acc.push('/');
                    acc.push_str(part);
                    let last = i == parts.len() - 1;
                    if crumb_button(ui, part, last) {
                        self.request_dir(&acc.clone());
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let dest = self.files_path.clone();
                    if widgets::button(ui, "Unggah", Some("upload"), BtnKind::Primary).clicked() {
                        if let Some(local) = rfd::FileDialog::new().set_title("Pilih berkas untuk diunggah ke HP").pick_file() {
                            self.files_loading = true;
                            self.send(Job::Push { local: local.to_string_lossy().to_string(), dest_dir: dest });
                        }
                    }
                    ui.add_space(2.0);
                    if widgets::button(ui, "Folder baru", Some("folder"), BtnKind::Soft).clicked() {
                        self.open_new_folder_modal();
                    }
                });
            });
        });
        ui.add_space(8.0);
        ui.label(theme::rich(
            format!(
                "{} item · {} · {}",
                self.files_entries.len(),
                if mode == ActiveMode::Demo { "perangkat demo" } else { "perangkat fisik" },
                self.files_path
            ),
            400,
            11.3,
            FAINT,
        ));
        ui.add_space(8.0);

        let entries = self.files_entries.clone();
        let loading = self.files_loading;
        let error = self.files_error.clone();
        let mut action: Option<RowAction> = None;
        let mut retry = false;
        let base = self.files_path.clone();

        widgets::card_tight().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let avail = ui.available_width();
            let actions_w = 68.0_f32;
            let date_w = 112.0_f32;
            let size_w = 88.0_f32;
            let name_x = avail.mul_add(0.0, 42.0);
            let actions_left = avail - actions_w;
            let date_right = actions_left - 8.0;
            let size_right = date_right - date_w;
            let name_w = (size_right - size_w - 8.0 - name_x).max(80.0);

            // header row
            let (hrect, _) = ui.allocate_exact_size(Vec2::new(avail, 24.0), Sense::hover());
            {
                let p = ui.painter();
                p.text(Pos2::new(hrect.left() + name_x, hrect.center().y), Align2::LEFT_CENTER, "NAMA", theme::f(700, 9.8), FAINT);
                p.text(Pos2::new(hrect.left() + size_right, hrect.center().y), Align2::RIGHT_CENTER, "UKURAN", theme::f(700, 9.8), FAINT);
                p.text(Pos2::new(hrect.left() + date_right, hrect.center().y), Align2::RIGHT_CENTER, "DIUBAH", theme::f(700, 9.8), FAINT);
            }
            let (lrect, _) = ui.allocate_exact_size(Vec2::new(avail, 1.0), Sense::hover());
            ui.painter().rect_filled(lrect, CornerRadius::ZERO, LINE_SOFT);
            ui.add_space(2.0);

            if let Some(err) = &error {
                widgets::empty_state(ui, "folder", "Tidak bisa membaca folder", err);
                ui.add_space(6.0);
                ui.vertical_centered(|ui| {
                    if widgets::button_small(ui, "Coba lagi", Some("refresh"), BtnKind::Soft).clicked() {
                        retry = true;
                    }
                });
                return;
            }
            if entries.is_empty() {
                if loading {
                    ui.add_space(30.0);
                    ui.vertical_centered(|ui| {
                        ui.spinner();
                        ui.add_space(6.0);
                        ui.label(theme::rich("Membaca folder…", 400, 12.0, MUTED));
                    });
                    ui.add_space(30.0);
                } else {
                    widgets::empty_state(ui, "folder", "Folder kosong", "Belum ada berkas di folder ini. Unggah dari PC atau buat folder baru.");
                }
                return;
            }

            for (idx, e) in entries.iter().enumerate() {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail, 44.0), Sense::click());
                let p = ui.painter().clone();
                let pointer = ui.ctx().pointer_interact_pos();
                if resp.hovered() {
                    p.rect_filled(rect.shrink2(Vec2::new(0.0, 1.0)), CornerRadius::same(10), white_a(7));
                }
                // icon tile
                let tile = Rect::from_min_size(Pos2::new(rect.left() + 6.0, rect.center().y - 15.0), Vec2::splat(30.0));
                if e.is_dir {
                    p.rect_filled(tile, CornerRadius::same(8), accent_a(24));
                    widgets::icon(&p, Rect::from_center_size(tile.center(), Vec2::splat(17.0)), "folder", ACCENT);
                } else {
                    p.rect_filled(tile, CornerRadius::same(8), SURFACE_2);
                    let ext = e.name.rsplit('.').next().unwrap_or("FILE").to_uppercase();
                    let ext: String = ext.chars().take(4).collect();
                    p.text(tile.center(), Align2::CENTER_CENTER, ext, theme::f(700, 8.5), TEXT_SOFT);
                }
                // name
                let name_font = theme::f(if e.is_dir { 600 } else { 500 }, 12.8);
                let name = widgets::fit_text(&p, &e.name, &name_font, name_w);
                p.text(Pos2::new(rect.left() + name_x, rect.center().y), Align2::LEFT_CENTER, name, name_font, if e.is_dir { TEXT } else { TEXT_SOFT });
                // size + date
                p.text(
                    Pos2::new(rect.left() + size_right, rect.center().y),
                    Align2::RIGHT_CENTER,
                    if e.is_dir { "Folder".to_string() } else { fmt_bytes(e.size) },
                    theme::f(400, 11.8),
                    MUTED,
                );
                p.text(
                    Pos2::new(rect.left() + date_right, rect.center().y),
                    Align2::RIGHT_CENTER,
                    if e.mtime_ms > 0 { fmt_day_time(e.mtime_ms) } else { "-".into() },
                    theme::f(400, 11.8),
                    MUTED,
                );
                // action buttons
                let dl_rect = Rect::from_center_size(Pos2::new(rect.left() + actions_left + 16.0, rect.center().y), Vec2::splat(28.0));
                let del_rect = Rect::from_center_size(Pos2::new(rect.left() + actions_left + 48.0, rect.center().y), Vec2::splat(28.0));
                let over_action = matches!(pointer, Some(pt) if dl_rect.contains(pt) || del_rect.contains(pt));
                if !e.is_dir {
                    let dl = ui.interact(dl_rect, ui.scope_id().with(("dl", idx, &base)), Sense::click());
                    if dl.hovered() {
                        p.rect_filled(dl_rect, CornerRadius::same(7), white_a(14));
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    widgets::icon(&p, Rect::from_center_size(dl_rect.center(), Vec2::splat(16.0)), "download", if dl.hovered() { Color32::WHITE } else { MUTED });
                    if dl.clicked() {
                        action = Some(RowAction::Pull(e.name.clone()));
                    }
                }
                let del = ui.interact(del_rect, ui.scope_id().with(("del", idx, &base)), Sense::click());
                if del.hovered() {
                    p.rect_filled(del_rect, CornerRadius::same(7), danger_a(40));
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                widgets::icon(
                    &p,
                    Rect::from_center_size(del_rect.center(), Vec2::splat(16.0)),
                    "trash",
                    if del.hovered() { Color32::from_rgb(0xff, 0xa3, 0xaf) } else { MUTED },
                );
                if del.clicked() {
                    action = Some(RowAction::Delete(e.name.clone(), e.is_dir));
                }
                if resp.clicked() && e.is_dir && !over_action {
                    action = Some(RowAction::Open(e.name.clone()));
                }
                if resp.hovered() && e.is_dir && !over_action {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
        });

        if retry {
            let p = self.files_path.clone();
            self.request_dir(&p);
        }
        match action {
            Some(RowAction::Open(name)) => {
                let child = join_path(self.files_path.trim_end_matches('/'), &name);
                self.request_dir(&child);
            }
            Some(RowAction::Pull(name)) => {
                let remote = join_path(self.files_path.trim_end_matches('/'), &name);
                self.send(Job::Pull { remote });
            }
            Some(RowAction::Delete(name, is_dir)) => {
                let full = join_path(self.files_path.trim_end_matches('/'), &name);
                self.ask_delete_file(&name, &full, is_dir);
            }
            None => {}
        }
    }

    // ======================================================================
    // PHOTOS
    // ======================================================================
    fn page_photos(&mut self, ui: &mut Ui) {
        let mode = self.snap.active_mode;
        let backups: Vec<BackupEntry> = self.snap.backups.clone();
        let total_bytes: u64 = backups.iter().map(|b| b.size).sum();
        let last_at = backups.iter().map(|b| b.saved_at).max().unwrap_or(0);
        let backup_dir = self.snap.backup_dir.clone();
        let settings = self.snap.settings.clone();

        // Header card ------------------------------------------------------
        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    widgets::eyebrow(ui, "Cadangan foto", ACCENT);
                    ui.add_space(3.0);
                    ui.label(theme::rich("Cadangkan foto dari HP", 700, 17.0, TEXT));
                    ui.add_space(2.0);
                    ui.add(egui::Label::new(theme::rich("Foto dari DCIM/Camera dan Pictures/Screenshots disalin ke folder cadangan di PC.", 400, 12.0, MUTED)).wrap());
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let can = !self.photos_busy && mode != ActiveMode::None;
                    let scan = ui
                        .add_enabled_ui(can, |ui| widgets::button(ui, "Cadangkan Sekarang", Some("bolt"), BtnKind::Primary))
                        .inner
                        .clicked();
                    if scan {
                        self.photos_busy = true;
                        self.send(Job::BackupNow);
                    }
                    ui.add_space(2.0);
                    if widgets::button(ui, "Buka folder", Some("folder-open"), BtnKind::Soft).clicked() {
                        open_in_explorer(&backup_dir);
                    }
                    ui.add_space(2.0);
                    if widgets::button(ui, "Ubah folder…", None, BtnKind::Ghost).clicked() {
                        let start = if !backup_dir.is_empty() { Some(backup_dir.clone()) } else { None };
                        let mut dlg = rfd::FileDialog::new().set_title("Pilih folder cadangan foto");
                        if let Some(s) = start {
                            dlg = dlg.set_directory(s);
                        }
                        if let Some(dir) = dlg.pick_folder() {
                            self.send(Job::SetBackupDir(dir.to_string_lossy().to_string()));
                        }
                    }
                });
            });
            ui.add_space(10.0);
            Frame::new()
                .fill(INPUT_BG)
                .stroke(Stroke::new(1.0, LINE))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(egui::RichText::new(format!("Folder cadangan: {}", backup_dir)).font(theme::mono(11.5)).color(TEXT_SOFT)).wrap());
                });
            ui.add_space(8.0);
            let status = format!(
                "{} foto · {} tersimpan di PC{}",
                backups.len(),
                fmt_bytes(total_bytes),
                if last_at > 0 { format!(" · terakhir {}", fmt_relative(last_at)) } else { String::new() }
            );
            ui.label(theme::rich(status, 500, 12.3, TEXT_SOFT));
            if self.photos_busy {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(theme::rich("Mencadangkan foto dari HP…", 400, 11.8, MUTED));
                });
            }
        });
        ui.add_space(12.0);

        // Auto backup card ---------------------------------------------------
        widgets::card_tight().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if widgets::toggle(ui, settings.auto_backup, "Backup otomatis").clicked() {
                    self.send(Job::SetAutoBackup(!settings.auto_backup));
                }
                ui.add_space(12.0);
                ui.label(theme::rich("Setiap", 400, 12.0, MUTED));
                let mins = settings.auto_backup_minutes.max(1);
                egui::ComboBox::from_id_salt("hpb-backup-interval")
                    .width(98.0)
                    .selected_text(theme::rich(format!("{} menit", mins), 600, 12.0, TEXT))
                    .show_ui(ui, |ui| {
                        for opt in [5u32, 10, 15, 30, 60] {
                            if ui.selectable_label(mins == opt, format!("{} menit", opt)).clicked() {
                                self.send(Job::SetAutoBackupMinutes(opt));
                            }
                        }
                    });
                ui.add_space(8.0);
                ui.add(egui::Label::new(theme::rich("Berjalan di latar belakang selama aplikasi terbuka.", 400, 11.5, FAINT)).wrap());
            });
        });
        ui.add_space(12.0);

        // Gallery ------------------------------------------------------------
        widgets::card_tight().show(ui, |ui| {
            ui.set_width(ui.available_width());
            if backups.is_empty() {
                if mode == ActiveMode::None {
                    widgets::empty_state(ui, "image", "Tidak ada perangkat terhubung", "Sambungkan HP dulu untuk mencadangkan foto.");
                } else {
                    widgets::empty_state(ui, "image", "Belum ada foto dicadangkan", "Tekan \"Cadangkan Sekarang\" untuk menyalin foto dari HP ke folder cadangan di PC.");
                }
                return;
            }
            // lazily load thumbnails from the backup folder
            let dir = std::path::PathBuf::from(&backup_dir);
            for b in &backups {
                if !self.photo_thumbs.contains_key(&b.saved_name) {
                    let tex = load_thumb(ui.ctx(), &dir.join(&b.saved_name), &b.saved_name);
                    self.photo_thumbs.insert(b.saved_name.clone(), tex);
                }
            }
            let avail = ui.available_width();
            let gap = 12.0;
            let cols = (((avail + gap) / (178.0 + gap)).floor() as usize).clamp(2, 7).min(backups.len().max(2));
            let tile_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor();
            let img_h = (tile_w * 0.70).floor();
            let mut idx = 0usize;
            while idx < backups.len() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for j in 0..cols {
                        if idx + j < backups.len() {
                            let b = &backups[idx + j];
                            let tex = self.photo_thumbs.get(&b.saved_name).and_then(|o| o.as_ref());
                            photo_tile(ui, b, tex, tile_w, img_h);
                        }
                    }
                });
                ui.add_space(gap);
                idx += cols;
            }
        });
    }

    // ======================================================================
    // CLIPBOARD
    // ======================================================================
    fn page_clipboard(&mut self, ui: &mut Ui) {
        let mode = self.snap.active_mode;
        if mode == ActiveMode::None {
            widgets::empty_state(ui, "clipboard", "Tidak ada perangkat terhubung", "Sambungkan HP lewat USB atau Wi-Fi untuk memindahkan teks.");
            return;
        }
        let phone = self.snap.clipboard_phone.clone();
        let avail = ui.available_width();
        if avail >= 860.0 {
            let col_w = ((avail - 14.0) / 2.0).floor();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                ui.allocate_ui_with_layout(Vec2::new(col_w, 0.0), Layout::top_down(Align::LEFT), |ui| self.clip_phone_card(ui, phone.clone()));
                ui.allocate_ui_with_layout(Vec2::new(col_w, 0.0), Layout::top_down(Align::LEFT), |ui| self.clip_pc_card(ui));
            });
        } else {
            self.clip_phone_card(ui, phone.clone());
            ui.add_space(12.0);
            self.clip_pc_card(ui);
        }
        ui.add_space(14.0);
        self.clip_history_card(ui);
    }

    fn clip_phone_card(&mut self, ui: &mut Ui, phone: Option<ClipboardRead>) {
        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    widgets::eyebrow(ui, "Di HP sekarang", ACCENT);
                    ui.add_space(3.0);
                    ui.label(theme::rich("Clipboard HP", 700, 16.5, TEXT));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::button_small(ui, "Sinkronkan", Some("refresh"), BtnKind::Soft).clicked() {
                        self.send(Job::ClipboardPull);
                    }
                });
            });
            ui.add_space(10.0);
            let w = ui.available_width();
            let (text, placeholder, note) = match &phone {
                Some(p) if p.supported && !p.text.trim().is_empty() => (
                    p.text.clone(),
                    "Clipboard HP kosong.",
                    if p.source == "demo" {
                        "Contoh isi clipboard di perangkat demo. Klik \"Ambil dari HP\" untuk menyimpannya ke riwayat."
                    } else {
                        "Dibaca dari clipboard HP lewat adb. Klik \"Ambil dari HP\" untuk menyimpannya ke riwayat."
                    },
                ),
                Some(p) if p.supported => (
                    String::new(),
                    "Clipboard HP kosong.",
                    "Klik \"Ambil dari HP\" untuk memeriksa lagi isi clipboard HP.",
                ),
                Some(_) => (
                    String::new(),
                    "ROM ini tidak menyediakan clipboard lewat adb (perintah `cmd clipboard` tidak didukung).",
                    "Baca maupun kirim clipboard lewat adb tidak tersedia di HP ini — fitur lain tetap berjalan normal.",
                ),
                None => (String::new(), "Memuat clipboard HP…", "Menunggu data dari perangkat."),
            };
            widgets::read_only_area(ui, &text, placeholder, 4, w);
            ui.add_space(6.0);
            ui.add(egui::Label::new(theme::rich(note, 400, 11.3, FAINT)).wrap());
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if widgets::button(ui, "Ambil dari HP", Some("download"), BtnKind::Primary).clicked() {
                    self.send(Job::ClipboardPull);
                }
                ui.add_space(2.0);
                let can_copy = !text.is_empty();
                let clicked = ui
                    .add_enabled_ui(can_copy, |ui| widgets::button(ui, "Salin", Some("copy"), BtnKind::Soft))
                    .inner
                    .clicked();
                if clicked {
                    ui.ctx().copy_text(text.clone());
                    self.toast(ToastKind::Ok, "Teks disalin ke clipboard PC");
                }
            });
        });
    }

    fn clip_pc_card(&mut self, ui: &mut Ui) {
        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::eyebrow(ui, "Dari PC", ACCENT);
            ui.add_space(3.0);
            ui.label(theme::rich("Kirim ke HP", 700, 16.5, TEXT));
            ui.add_space(10.0);
            let w = ui.available_width();
            widgets::text_area(ui, &mut self.clip_input, "Tempel teks, link, atau kode lalu kirim ke clipboard HP…", 5, w);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let can = !self.clip_input.trim().is_empty();
                let clicked = ui
                    .add_enabled_ui(can, |ui| widgets::button(ui, "Kirim ke HP", Some("send"), BtnKind::Primary))
                    .inner
                    .clicked();
                if clicked {
                    let text = self.clip_input.clone();
                    self.pending_clip = Some(text.trim_end_matches(['\r', '\n']).to_string());
                    self.send(Job::ClipboardSend(text));
                }
                ui.add_space(2.0);
                ui.label(theme::rich(format!("{} karakter", self.clip_input.chars().count()), 400, 11.3, FAINT));
            });
        });
    }

    fn clip_history_card(&mut self, ui: &mut Ui) {
        let items: Vec<ClipItem> = self.snap.clipboard.clone();
        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    widgets::eyebrow(ui, "Riwayat", ACCENT);
                    ui.add_space(3.0);
                    ui.label(theme::rich("Clipboard tersimpan", 700, 16.5, TEXT));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let clicked = ui
                        .add_enabled_ui(!items.is_empty(), |ui| widgets::button_small(ui, "Bersihkan riwayat", Some("trash"), BtnKind::Danger))
                        .inner
                        .clicked();
                    if clicked {
                        self.ask_clear_clipboard();
                    }
                });
            });
            ui.add_space(10.0);
            if items.is_empty() {
                ui.label(theme::rich("Belum ada riwayat. Teks yang kamu kirim ke HP atau ambil dari HP akan tersimpan di sini (maksimal 100).", 400, 12.0, FAINT));
                return;
            }
            let mut action: Option<(u8, String)> = None; // 0 copy, 1 resend
            for it in &items {
                let from_phone = it.from_phone();
                Frame::new()
                    .fill(Color32::from_rgb(0x0c, 0x15, 0x27))
                    .stroke(Stroke::new(1.0, LINE_SOFT))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_top(|ui| {
                            let action_w = if from_phone { 70.0 } else { 36.0 };
                            let text_w = (ui.available_width() - action_w - 8.0).max(140.0);
                            ui.allocate_ui_with_layout(Vec2::new(text_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    if from_phone {
                                        widgets::pill(ui, "Dari HP", ACCENT, accent_a(26));
                                    } else {
                                        widgets::pill(ui, "Ke HP", BLUE, Color32::from_rgba_unmultiplied(0x60, 0xa5, 0xfa, 28));
                                    }
                                    ui.label(theme::rich(fmt_relative(it.created_at), 400, 11.0, FAINT));
                                    ui.label(theme::rich(format!("{} karakter", it.text.chars().count()), 400, 11.0, FAINT));
                                });
                                ui.add_space(2.0);
                                ui.add(egui::Label::new(theme::rich(&it.text, 400, 12.6, TEXT_SOFT)).wrap());
                            });
                            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                if from_phone && widgets::icon_button(ui, "send", false).on_hover_text("Kirim ke clipboard HP").clicked() {
                                    action = Some((1, it.text.clone()));
                                }
                                if widgets::icon_button(ui, "copy", false).on_hover_text("Salin ke clipboard PC").clicked() {
                                    action = Some((0, it.text.clone()));
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }
            if let Some((kind, text)) = action {
                if kind == 0 {
                    ui.ctx().copy_text(text);
                    self.toast(ToastKind::Ok, "Teks disalin ke clipboard PC");
                } else {
                    self.pending_clip = None;
                    self.send(Job::ClipboardSend(text));
                }
            }
        });
    }

    // ======================================================================
    // NOTES
    // ======================================================================
    fn page_notes(&mut self, ui: &mut Ui) {
        let notes: Vec<Note> = self.snap.notes.clone();
        let avail = ui.available_width();
        if avail >= 900.0 {
            let left_w = (avail * 0.40).clamp(320.0, 430.0);
            let right_w = avail - left_w - 14.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                ui.allocate_ui_with_layout(Vec2::new(left_w, 0.0), Layout::top_down(Align::LEFT), |ui| self.notes_left(ui, notes.len()));
                ui.allocate_ui_with_layout(Vec2::new(right_w, 0.0), Layout::top_down(Align::LEFT), |ui| self.notes_right(ui, &notes));
            });
        } else {
            self.notes_left(ui, notes.len());
            ui.add_space(14.0);
            self.notes_right(ui, &notes);
        }
    }

    fn notes_left(&mut self, ui: &mut Ui, count: usize) {
        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::eyebrow(ui, "Dari PC", ACCENT);
            ui.add_space(3.0);
            ui.label(theme::rich("Tulis catatan", 700, 16.5, TEXT));
            ui.add_space(10.0);
            let w = ui.available_width();
            widgets::text_area(ui, &mut self.note_input, "Ide, pengingat, atau potongan teks penting…", 7, w);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if widgets::button(ui, "Simpan catatan", Some("note"), BtnKind::Primary).clicked() {
                    let text = self.note_input.trim().to_string();
                    if text.is_empty() {
                        self.toast(ToastKind::Err, "Catatan masih kosong");
                    } else {
                        self.note_input.clear();
                        self.send(Job::SaveNote(text));
                    }
                }
                ui.add_space(2.0);
                ui.label(theme::rich(format!("{} karakter", self.note_input.chars().count()), 400, 11.3, FAINT));
            });
            ui.add_space(12.0);
            widgets::divider(ui);
            ui.add_space(4.0);
            ui.add(egui::Label::new(theme::rich(
                format!("{} catatan tersimpan di PC. Data tetap ada setelah aplikasi ditutup dan tidak dikirim ke internet.", count),
                400,
                11.5,
                FAINT,
            )).wrap());
        });
    }

    fn notes_right(&mut self, ui: &mut Ui, notes: &[Note]) {
        ui.horizontal(|ui| {
            ui.label(theme::rich("Catatan tersimpan", 700, 16.0, TEXT));
            if !notes.is_empty() {
                widgets::pill(ui, &notes.len().to_string(), TEXT_SOFT, white_a(16));
            }
        });
        ui.add_space(8.0);
        if notes.is_empty() {
            widgets::empty_state(ui, "note", "Belum ada catatan", "Tulis catatan dari PC di sebelah kiri, lalu tekan Simpan catatan.");
            return;
        }
        let mut pin_id: Option<u64> = None;
        let mut del: Option<(u64, String)> = None;
        for n in notes {
            Frame::new()
                .fill(SURFACE)
                .stroke(Stroke::new(1.0, if n.pinned { accent_a(80) } else { LINE }))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_top(|ui| {
                        let text_w = (ui.available_width() - 76.0).max(140.0);
                        ui.allocate_ui_with_layout(Vec2::new(text_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                            let shown: String = if n.text.chars().count() > 900 { format!("{}…", n.text.chars().take(900).collect::<String>()) } else { n.text.clone() };
                            ui.add(egui::Label::new(theme::rich(shown, 400, 12.9, TEXT)).wrap());
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if n.pinned {
                                    widgets::pill(ui, "DISEMATKAN", ACCENT, accent_a(26));
                                }
                                ui.label(theme::rich(format!("Dari PC · {}", fmt_relative(n.updated_at)), 400, 11.0, FAINT));
                            });
                        });
                        ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if widgets::icon_button(ui, "trash", true).on_hover_text("Hapus catatan").clicked() {
                                del = Some((n.id, n.text.clone()));
                            }
                            if widgets::icon_button(ui, "pin", !n.pinned).on_hover_text(if n.pinned { "Lepas sematan" } else { "Sematkan di atas" }).clicked() {
                                pin_id = Some(n.id);
                            }
                        });
                    });
                });
            ui.add_space(8.0);
        }
        if let Some(id) = pin_id {
            self.send(Job::TogglePin(id));
        }
        if let Some((id, text)) = del {
            self.ask_delete_note(id, &text);
        }
    }

    // ======================================================================
    // DEVICE
    // ======================================================================
    fn page_device(&mut self, ui: &mut Ui) {
        let avail = ui.available_width();
        if avail >= 980.0 {
            let right_w = 344.0_f32;
            let left_w = avail - right_w - 14.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                ui.allocate_ui_with_layout(Vec2::new(left_w, 0.0), Layout::top_down(Align::LEFT), |ui| self.device_left(ui));
                ui.allocate_ui_with_layout(Vec2::new(right_w, 0.0), Layout::top_down(Align::LEFT), |ui| self.device_right(ui));
            });
        } else {
            self.device_left(ui);
            ui.add_space(14.0);
            self.device_right(ui);
        }
    }

    fn device_left(&mut self, ui: &mut Ui) {
        let devices = self.snap.devices.clone();
        let mode = self.snap.active_mode;
        let active_serial = self.snap.active_serial.clone();

        // ADB devices card ---------------------------------------------------
        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    widgets::eyebrow(ui, "Terhubung lewat adb", ACCENT);
                    ui.add_space(3.0);
                    ui.label(theme::rich("Daftar perangkat", 700, 16.5, TEXT));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::button_small(ui, "Segarkan", Some("refresh"), BtnKind::Soft).clicked() {
                        self.send(Job::Refresh);
                    }
                });
            });
            ui.add_space(10.0);

            if mode == ActiveMode::Demo {
                device_row(
                    ui,
                    "phone",
                    "Xiaomi 15 · Perangkat demo",
                    "Simulasi tanpa HP — semua fitur bisa dicoba",
                    "AKTIF",
                    ACCENT,
                    accent_a(26),
                    false,
                );
                ui.add_space(6.0);
            }
            for d in &devices {
                let ic = if d.connection == "wifi" { "wifi" } else { "usb" };
                let title = d.model.clone().unwrap_or_else(|| d.serial.clone());
                let is_active = mode == ActiveMode::Real && active_serial.as_deref() == Some(d.serial.as_str());
                let (sub, pill_text, pill_fg, pill_bg): (String, String, Color32, Color32) = match d.state.as_str() {
                    "device" => (
                        format!("{} · {} · siap dipakai", d.serial, if d.connection == "wifi" { "Wi-Fi" } else { "USB" }),
                        if is_active { "AKTIF".into() } else { "SIAP".into() },
                        if is_active { ACCENT } else { MUTED },
                        if is_active { accent_a(26) } else { white_a(14) },
                    ),
                    "unauthorized" => (
                        format!("{} · izinkan debugging USB di layar HP", d.serial),
                        "IZINKAN DI HP".into(),
                        AMBER,
                        amber_a(28),
                    ),
                    "offline" => (format!("{} · perangkat tidak merespons", d.serial), "OFFLINE".into(), DANGER, danger_a(26)),
                    other => (format!("{} · {}", d.serial, other), other.to_uppercase(), MUTED, white_a(14)),
                };
                let can_disconnect = d.connection == "wifi" && d.state == "device";
                if device_row(ui, ic, &title, &sub, &pill_text, pill_fg, pill_bg, can_disconnect) {
                    self.send(Job::Disconnect(d.serial.clone()));
                }
                ui.add_space(6.0);
            }
            if devices.is_empty() && mode != ActiveMode::Demo {
                ui.label(theme::rich("Belum ada perangkat adb yang terdeteksi. Sambungkan HP lewat USB atau Wi-Fi, lalu tekan Segarkan.", 400, 12.0, FAINT));
            }
            if let Some(err) = &self.snap.adb_error {
                if !devices.is_empty() || mode != ActiveMode::Demo {
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(theme::rich(format!("adb: {}", err), 400, 11.3, AMBER)).wrap());
                }
            }
        });
        ui.add_space(12.0);

        // Wi-Fi connect card ---------------------------------------------------
        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::eyebrow(ui, "Tanpa kabel", ACCENT);
            ui.add_space(3.0);
            ui.label(theme::rich("Sambung lewat Wi-Fi", 700, 16.5, TEXT));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let avail = ui.available_width();
                let port_w = 76.0_f32;
                let btn_w = 118.0_f32;
                let ip_w = (avail - port_w - btn_w - 24.0).max(140.0);
                ui.vertical(|ui| {
                    ui.label(theme::rich("Alamat IP HP", 500, 11.0, FAINT));
                    ui.add_space(2.0);
                    widgets::text_input(ui, &mut self.adb_ip, "192.168.1.25", ip_w);
                });
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.label(theme::rich("Port", 500, 11.0, FAINT));
                    ui.add_space(2.0);
                    widgets::text_input(ui, &mut self.adb_port, "5555", port_w);
                });
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.add_space(16.0);
                    if widgets::button(ui, "Sambungkan", Some("wifi"), BtnKind::Primary).clicked() {
                        let ip = self.adb_ip.trim().to_string();
                        let port = self.adb_port.trim().to_string();
                        if ip.is_empty() {
                            self.toast(ToastKind::Err, "Isi alamat IP HP dulu");
                        } else {
                            let addr = if ip.contains(':') || port.is_empty() { ip } else { format!("{}:{}", ip, port) };
                            self.send(Job::Connect(addr));
                        }
                    }
                });
            });
            ui.add_space(8.0);
            ui.add(egui::Label::new(theme::rich(
                "Di HP: aktifkan Opsi Pengembang → Debugging nirkabel, atau jalankan adb tcpip 5555 saat tersambung USB. HP dan PC harus satu jaringan Wi-Fi.",
                400,
                11.5,
                FAINT,
            )).wrap());
            if let Some((out, ok)) = &self.adb_output {
                ui.add_space(8.0);
                Frame::new()
                    .fill(INPUT_BG)
                    .stroke(Stroke::new(1.0, if *ok { LINE } else { danger_a(80) }))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(egui::Label::new(egui::RichText::new(out.as_str()).font(theme::mono(11.0)).color(if *ok { TEXT_SOFT } else { DANGER })).wrap());
                    });
            }
        });
    }

    fn device_right(&mut self, ui: &mut Ui) {
        // Quick steps card -----------------------------------------------------
        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::eyebrow(ui, "Langkah cepat", ACCENT);
            ui.add_space(3.0);
            ui.label(theme::rich("Setup USB debugging", 700, 16.5, TEXT));
            ui.add_space(10.0);
            step_row(ui, 1, "Aktifkan Opsi Pengembang: ketuk 7x Nomor Bentukan di Tentang HP.");
            step_row(ui, 2, "Nyalakan Debugging USB, lalu sambungkan kabel data ke PC.");
            step_row(ui, 3, "Di layar HP, pilih Izinkan untuk sidik jari RSA komputer ini.");
            step_row(ui, 4, "Aplikasi mendeteksi perangkat otomatis dalam ±4 detik, atau tekan Segarkan.");
            ui.add_space(8.0);
            ui.add(egui::Label::new(theme::rich(
                "Belum ada HP? Mode demo memakai perangkat simulasi (Xiaomi 15) supaya semua fitur tetap bisa dicoba.",
                400,
                11.5,
                FAINT,
            )).wrap());
        });
        ui.add_space(12.0);

        // Demo mode card ---------------------------------------------------------
        let settings = self.snap.settings.clone();
        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::eyebrow(ui, "Simulasi", ACCENT);
            ui.add_space(3.0);
            ui.label(theme::rich("Mode demo", 700, 16.5, TEXT));
            ui.add_space(10.0);
            if widgets::toggle(ui, settings.force_demo, "Selalu pakai perangkat demo").clicked() {
                self.send(Job::SetForceDemo(!settings.force_demo));
            }
            ui.add_space(8.0);
            if widgets::toggle(ui, settings.keep_demo_when_disconnected, "Pakai demo saat tidak ada HP").clicked() {
                self.send(Job::SetKeepDemo(!settings.keep_demo_when_disconnected));
            }
            ui.add_space(8.0);
            ui.add(egui::Label::new(theme::rich(
                "Saat aktif, aplikasi memakai HP simulasi lengkap dengan notifikasi, layar, berkas, foto, dan clipboard contoh — cocok untuk mencoba semua fitur tanpa perangkat.",
                400,
                11.5,
                FAINT,
            )).wrap());
        });
        ui.add_space(12.0);

        // adb info -----------------------------------------------------------------
        widgets::card_tight().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                widgets::icon(ui.painter(), r, "info", FAINT);
                ui.vertical(|ui| {
                    ui.label(theme::rich("Mesin adb", 600, 12.0, TEXT_SOFT));
                    match &self.snap.adb_path {
                        Some(p) => ui.add(egui::Label::new(egui::RichText::new(p).font(theme::mono(10.5)).color(FAINT)).wrap()),
                        None => ui.add(egui::Label::new(theme::rich(
                            self.snap.adb_error.clone().unwrap_or_else(|| "adb.exe tidak ditemukan".into()),
                            400,
                            11.0,
                            AMBER,
                        )).wrap()),
                    };
                });
            });
        });
    }

    // ======================================================================
    // SETTINGS
    // ======================================================================
    fn page_settings(&mut self, ui: &mut Ui) {
        let snap = self.snap.clone();
        let backup_dir = snap.backup_dir.clone();
        let data_dir = snap.data_dir.clone();
        let total_bytes: u64 = snap.backups.iter().map(|b| b.size).sum();

        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::eyebrow(ui, "Penyimpanan", ACCENT);
            ui.add_space(3.0);
            ui.label(theme::rich("Folder cadangan foto", 700, 16.5, TEXT));
            ui.add_space(4.0);
            ui.add(egui::Label::new(theme::rich("Semua foto yang dicadangkan dari HP disimpan di folder ini.", 400, 12.0, MUTED)).wrap());
            ui.add_space(10.0);
            path_box(ui, &backup_dir);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if widgets::button(ui, "Ubah folder…", Some("folder"), BtnKind::Soft).clicked() {
                    let mut dlg = rfd::FileDialog::new().set_title("Pilih folder cadangan foto");
                    if !backup_dir.is_empty() && std::path::Path::new(&backup_dir).is_dir() {
                        dlg = dlg.set_directory(&backup_dir);
                    }
                    if let Some(dir) = dlg.pick_folder() {
                        self.send(Job::SetBackupDir(dir.to_string_lossy().to_string()));
                    }
                }
                ui.add_space(2.0);
                let custom = !snap.settings.backup_dir.trim().is_empty();
                let reset = ui
                    .add_enabled_ui(custom, |ui| widgets::button(ui, "Pakai bawaan", None, BtnKind::Ghost))
                    .inner
                    .clicked();
                if reset {
                    self.send(Job::SetBackupDir(String::new()));
                }
                ui.add_space(2.0);
                if widgets::button(ui, "Buka folder", Some("external"), BtnKind::Ghost).clicked() {
                    open_in_explorer(&backup_dir);
                }
            });
            ui.add_space(6.0);
            ui.label(theme::rich(format!("{} foto tercadang · {}", snap.backups.len(), fmt_bytes(total_bytes)), 400, 11.5, FAINT));
        });
        ui.add_space(12.0);

        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::eyebrow(ui, "Otomatis", ACCENT);
            ui.add_space(3.0);
            ui.label(theme::rich("Backup otomatis", 700, 16.5, TEXT));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if widgets::toggle(ui, snap.settings.auto_backup, "Jalankan backup berkala selama aplikasi terbuka").clicked() {
                    self.send(Job::SetAutoBackup(!snap.settings.auto_backup));
                }
                ui.add_space(10.0);
                let mins = snap.settings.auto_backup_minutes.max(1);
                egui::ComboBox::from_id_salt("hpb-settings-interval")
                    .width(100.0)
                    .selected_text(theme::rich(format!("{} menit", mins), 600, 12.0, TEXT))
                    .show_ui(ui, |ui| {
                        for opt in [5u32, 10, 15, 30, 60] {
                            if ui.selectable_label(mins == opt, format!("{} menit", opt)).clicked() {
                                self.send(Job::SetAutoBackupMinutes(opt));
                            }
                        }
                    });
            });
            ui.add_space(6.0);
            ui.add(egui::Label::new(theme::rich(
                "Hanya foto baru (berdasarkan nama dan ukuran berkas) yang disalin — foto yang sudah pernah dicadangkan tidak akan diduplikasi.",
                400,
                11.5,
                FAINT,
            )).wrap());
        });
        ui.add_space(12.0);

        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::eyebrow(ui, "Lokal", ACCENT);
            ui.add_space(3.0);
            ui.label(theme::rich("Data aplikasi", 700, 16.5, TEXT));
            ui.add_space(4.0);
            ui.add(egui::Label::new(theme::rich("Semua data tersimpan lokal di folder ini: store.json (notifikasi, clipboard, catatan, pengaturan), backups/, dan downloads/.", 400, 12.0, MUTED)).wrap());
            ui.add_space(10.0);
            path_box(ui, &data_dir);
            ui.add_space(10.0);
            if widgets::button(ui, "Buka folder data", Some("folder-open"), BtnKind::Soft).clicked() {
                open_in_explorer(&data_dir);
            }
        });
        ui.add_space(12.0);

        widgets::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::eyebrow(ui, "Tentang", ACCENT);
            ui.add_space(3.0);
            ui.label(theme::rich("HPBridge Desktop v1.0.0", 700, 16.5, TEXT));
            ui.add_space(4.0);
            ui.add(egui::Label::new(theme::rich(
                "Aplikasi desktop native (Rust + egui) untuk menyinkronkan notifikasi, layar, berkas, foto, dan clipboard antara HP Android dan PC lewat adb. Tanpa server, tanpa browser, dan tidak mengirim data ke internet.",
                400,
                12.0,
                MUTED,
            )).wrap());
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                widgets::pill(ui, "RUST", ACCENT, accent_a(26));
                widgets::pill(ui, "EGUI / GLOW", BLUE, Color32::from_rgba_unmultiplied(0x60, 0xa5, 0xfa, 26));
                widgets::pill(ui, "ADB", AMBER, amber_a(26));
                widgets::pill(ui, "OFFLINE", GREEN, Color32::from_rgba_unmultiplied(0x34, 0xd3, 0x99, 26));
            });
        });
    }
}

// ===========================================================================
// Free helpers
// ===========================================================================

fn conn_label(c: &str) -> &'static str {
    match c {
        "wifi" => "Wi-Fi",
        "usb" => "USB",
        "demo" => "Demo",
        _ => "—",
    }
}

fn open_in_explorer(path: &str) {
    let _ = std::fs::create_dir_all(path);
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

fn spec_tile(ui: &mut Ui, w: f32, label: &str, value: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 56.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(10), Color32::from_rgb(0x0c, 0x15, 0x27));
    p.rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, LINE_SOFT), StrokeKind::Inside);
    p.text(Pos2::new(rect.left() + 12.0, rect.top() + 15.0), Align2::LEFT_CENTER, label.to_uppercase(), theme::f(700, 9.3), FAINT);
    let font = theme::f(700, 13.3);
    let val = widgets::fit_text(p, value, &font, rect.width() - 22.0);
    p.text(Pos2::new(rect.left() + 12.0, rect.top() + 36.0), Align2::LEFT_CENTER, val, font, TEXT);
}

fn quick_tile(ui: &mut Ui, w: f32, icon_name: &str, title: &str, sub: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 62.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let hovered = resp.hovered();
        p.rect_filled(rect, CornerRadius::same(14), if hovered { SURFACE_3 } else { SURFACE });
        p.rect_stroke(rect, CornerRadius::same(14), Stroke::new(1.0, if hovered { Color32::from_rgb(0x2c, 0x40, 0x62) } else { LINE }), StrokeKind::Inside);
        let ib = Rect::from_center_size(Pos2::new(rect.left() + 12.0 + 17.0, rect.center().y), Vec2::splat(34.0));
        p.rect_filled(ib, CornerRadius::same(10), accent_a(26));
        widgets::icon(p, Rect::from_center_size(ib.center(), Vec2::splat(18.0)), icon_name, ACCENT);
        let tx = ib.right() + 10.0;
        let max_w = (rect.right() - tx - 8.0).max(30.0);
        let tf = theme::f(600, 12.3);
        p.text(Pos2::new(tx, rect.center().y - 9.0), Align2::LEFT_CENTER, widgets::fit_text(p, title, &tf, max_w), tf, if hovered { Color32::WHITE } else { TEXT });
        p.text(Pos2::new(tx, rect.center().y + 10.0), Align2::LEFT_CENTER, widgets::fit_text(p, sub, &theme::f(400, 10.6), max_w), theme::f(400, 10.6), FAINT);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn home_notif_row(ui: &mut Ui, n: &AppNotification, muted: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::hover());
    let p = ui.painter();
    let tile = Rect::from_min_size(Pos2::new(rect.left() + 2.0, rect.top() + 5.0), Vec2::splat(36.0));
    let dim = if muted || !n.active() { 0.55 } else { 1.0 };
    widgets::app_tile(p, tile, &n.app_short, n.app_color);
    let x = tile.right() + 10.0;
    let max_w = (rect.right() - x - 6.0).max(40.0);
    let title = if !n.title.is_empty() { n.title.clone() } else { n.body.clone() };
    let tf = theme::f(600, 12.5);
    p.text(
        Pos2::new(x, rect.top() + 13.0),
        Align2::LEFT_CENTER,
        widgets::fit_text(p, &title, &tf, max_w),
        tf,
        TEXT.gamma_multiply(dim),
    );
    let meta = format!("{} · {}", n.app_name, fmt_relative(n.received_at));
    let mf = theme::f(400, 11.0);
    p.text(Pos2::new(x, rect.top() + 32.0), Align2::LEFT_CENTER, widgets::fit_text(p, &meta, &mf, max_w), mf, if n.active() { FAINT } else { MUTED });
}

/// Pill-shaped segmented control button.
fn seg_button(ui: &mut Ui, label: &str, active: bool) -> bool {
    let font = theme::f(600, 12.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), TEXT);
    let w = galley.size().x + 26.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let bg = if active {
            accent_a(40)
        } else if resp.hovered() {
            white_a(12)
        } else {
            Color32::TRANSPARENT
        };
        p.rect_filled(rect, CornerRadius::same(9), bg);
        if active {
            p.rect_stroke(rect, CornerRadius::same(9), Stroke::new(1.0, accent_a(110)), StrokeKind::Inside);
        }
        p.text(rect.center(), Align2::CENTER_CENTER, label, font, if active { ACCENT } else if resp.hovered() { TEXT } else { MUTED });
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// App filter chip: `[dot] Name  count`.
fn app_chip(ui: &mut Ui, name: &str, color: Option<[u8; 3]>, count: usize, active: bool) -> bool {
    let font = theme::f(600, 11.5);
    let galley = ui.painter().layout_no_wrap(name.to_string(), font.clone(), TEXT);
    let dot_w = if color.is_some() { 12.0 } else { 0.0 };
    let count_txt = count.to_string();
    let cgalley = ui.painter().layout_no_wrap(count_txt.clone(), theme::f(700, 10.0), TEXT);
    let w = galley.size().x + dot_w + 26.0 + cgalley.size().x + 16.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter().clone();
        let bg = if active {
            accent_a(30)
        } else if resp.hovered() {
            SURFACE_3
        } else {
            Color32::from_rgb(0x0c, 0x15, 0x27)
        };
        let border = if active { accent_a(130) } else { LINE };
        p.rect_filled(rect, CornerRadius::same(15), bg);
        p.rect_stroke(rect, CornerRadius::same(15), Stroke::new(1.0, border), StrokeKind::Inside);
        let mut x = rect.left() + 11.0;
        if let Some(c) = color {
            p.circle_filled(Pos2::new(x + 4.0, rect.center().y), 4.0, Color32::from_rgb(c[0], c[1], c[2]));
            x += dot_w;
        }
        p.text(Pos2::new(x, rect.center().y), Align2::LEFT_CENTER, name, font.clone(), if active { Color32::WHITE } else { TEXT_SOFT });
        let cx = x + galley.size().x + 8.0;
        let pill = Rect::from_min_size(Pos2::new(cx, rect.center().y - 8.0), Vec2::new(cgalley.size().x + 12.0, 16.0));
        p.rect_filled(pill, CornerRadius::same(8), if active { accent_a(60) } else { white_a(14) });
        p.text(pill.center(), Align2::CENTER_CENTER, count_txt, theme::f(700, 10.0), if active { Color32::WHITE } else { MUTED });
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn crumb_button(ui: &mut Ui, label: &str, current: bool) -> bool {
    let font = theme::f(if current { 700 } else { 500 }, 12.3);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), TEXT);
    let w = galley.size().x + 18.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        if current {
            ui.painter().rect_filled(rect, CornerRadius::same(8), accent_a(24));
        } else if hovered {
            ui.painter().rect_filled(rect, CornerRadius::same(8), white_a(10));
        }
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            font,
            if current { ACCENT } else if hovered { Color32::WHITE } else { MUTED },
        );
    }
    if resp.hovered() && !current {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked() && !current
}

fn load_thumb(ctx: &egui::Context, path: &Path, name: &str) -> Option<TextureHandle> {
    let bytes = std::fs::read(path).ok()?;
    let (_, _, img) = decode_image(&bytes)?;
    Some(ctx.load_texture(format!("hpb-thumb-{}", name), img, TextureOptions::LINEAR))
}

fn photo_tile(ui: &mut Ui, b: &BackupEntry, tex: Option<&TextureHandle>, w: f32, img_h: f32) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, img_h + 46.0), Sense::hover());
    let p = ui.painter().clone();
    let hovered = resp.hovered();
    p.rect_filled(rect, CornerRadius::same(12), if hovered { SURFACE_2 } else { Color32::from_rgb(0x0c, 0x15, 0x27) });
    p.rect_stroke(rect, CornerRadius::same(12), Stroke::new(1.0, if hovered { Color32::from_rgb(0x2c, 0x40, 0x62) } else { LINE_SOFT }), StrokeKind::Inside);
    let img_rect = Rect::from_min_size(rect.min + Vec2::new(5.0, 5.0), Vec2::new(w - 10.0, img_h - 5.0));
    match tex {
        Some(t) => {
            ui.put(img_rect, egui::Image::new(egui::load::SizedTexture::new(t.id(), img_rect.size())).corner_radius(9));
        }
        None => {
            p.rect_filled(img_rect, CornerRadius::same(9), SURFACE_2);
            widgets::icon(&p, Rect::from_center_size(img_rect.center(), Vec2::splat(26.0)), "image", FAINT);
        }
    }
    let name_font = theme::f(600, 11.3);
    let name = widgets::fit_text(&p, &b.saved_name, &name_font, w - 16.0);
    p.text(Pos2::new(rect.left() + 9.0, img_rect.bottom() + 14.0), Align2::LEFT_CENTER, name, name_font, TEXT_SOFT);
    let meta_font = theme::f(400, 10.2);
    let meta = format!("{} · {}", fmt_bytes(b.size), fmt_relative(b.saved_at));
    p.text(
        Pos2::new(rect.left() + 9.0, img_rect.bottom() + 31.0),
        Align2::LEFT_CENTER,
        widgets::fit_text(&p, &meta, &meta_font, w - 16.0),
        meta_font,
        FAINT,
    );
    let _ = resp.on_hover_text(format!("{}\nDisimpan {}", b.phone_path, fmt_datetime(b.saved_at)));
}

/// Square-ish tile button with an icon on top and a caption below.
fn key_tile(ui: &mut Ui, w: f32, icon_name: &str, label: &str, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 62.0), Sense::click());
    let clickable = enabled && resp.hovered();
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let bg = if !enabled {
            Color32::from_rgb(0x0b, 0x12, 0x21)
        } else if clickable {
            SURFACE_3
        } else {
            Color32::from_rgb(0x0c, 0x15, 0x27)
        };
        let border = if clickable { Color32::from_rgb(0x2c, 0x40, 0x62) } else { LINE };
        p.rect_filled(rect, CornerRadius::same(12), bg);
        p.rect_stroke(rect, CornerRadius::same(12), Stroke::new(1.0, border), StrokeKind::Inside);
        let fg = if !enabled {
            FAINT
        } else if clickable {
            ACCENT
        } else {
            TEXT_SOFT
        };
        widgets::icon(
            p,
            Rect::from_center_size(Pos2::new(rect.center().x, rect.top() + 22.0), Vec2::splat(20.0)),
            icon_name,
            fg,
        );
        let lf = theme::f(500, 10.2);
        let lbl = widgets::fit_text(p, label, &lf, rect.width() - 8.0);
        p.text(Pos2::new(rect.center().x, rect.top() + 46.0), Align2::CENTER_CENTER, lbl, lf, if enabled { MUTED } else { FAINT });
    }
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    enabled && resp.clicked()
}

/// One row in the "Daftar perangkat" card. Returns true when the user asked to
/// disconnect a Wi-Fi device (`show_disconnect`).
fn device_row(
    ui: &mut Ui,
    icon_name: &str,
    title: &str,
    sub: &str,
    pill_text: &str,
    pill_fg: Color32,
    pill_bg: Color32,
    show_disconnect: bool,
) -> bool {
    let mut disconnect = false;
    Frame::new()
        .fill(Color32::from_rgb(0x0c, 0x15, 0x27))
        .stroke(Stroke::new(1.0, LINE_SOFT))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::same(9), accent_a(24));
                widgets::icon(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(17.0)), icon_name, ACCENT);
                ui.add_space(2.0);
                ui.vertical(|ui| {
                    ui.label(theme::rich(widgets::ellipsize(title, 34), 600, 12.5, TEXT));
                    ui.label(theme::rich(widgets::ellipsize(sub, 46), 400, 10.8, FAINT));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if show_disconnect
                        && widgets::icon_button(ui, "x", true)
                            .on_hover_text("Putuskan perangkat Wi-Fi ini")
                            .clicked()
                    {
                        disconnect = true;
                    }
                    widgets::pill(ui, pill_text, pill_fg, pill_bg);
                });
            });
        });
    disconnect
}

fn step_row(ui: &mut Ui, n: u32, text: &str) {
    ui.horizontal_top(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 10.0, accent_a(30));
        ui.painter().text(r.center(), Align2::CENTER_CENTER, n.to_string(), theme::f(700, 10.5), ACCENT);
        let w = ui.available_width();
        ui.allocate_ui_with_layout(Vec2::new(w, 0.0), Layout::top_down(Align::LEFT), |ui| {
            ui.add(egui::Label::new(theme::rich(text, 400, 12.0, TEXT_SOFT)).wrap());
        });
    });
    ui.add_space(6.0);
}

fn path_box(ui: &mut Ui, path: &str) {
    Frame::new()
        .fill(INPUT_BG)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(egui::RichText::new(path).font(theme::mono(11.5)).color(TEXT_SOFT)).wrap());
        });
}
