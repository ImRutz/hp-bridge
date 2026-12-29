//! Hand-drawn widgets and line icons on top of egui so the app has its own
//! crisp visual identity without external icon/image dependencies.

use crate::theme::{self, *};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Margin, Painter, Pos2, Rect, Response, RichText,
    Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};

// ---------------------------------------------------------------------------
// Text helpers
// ---------------------------------------------------------------------------

pub fn ellipsize(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Cut `text` with an ellipsis so it fits into `max_w` pixels when drawn with `font`.
pub fn fit_text(painter: &Painter, text: &str, font: &FontId, max_w: f32) -> String {
    if max_w <= 0.0 {
        return String::new();
    }
    let galley = painter.layout_no_wrap(text.to_string(), font.clone(), TEXT);
    if galley.size().x <= max_w {
        return text.to_string();
    }
    let ell_w = painter.layout_no_wrap("…".to_string(), font.clone(), TEXT).size().x;
    let mut out = String::new();
    let mut width = 0.0;
    for ch in text.chars() {
        let cw = painter.layout_no_wrap(ch.to_string(), font.clone(), TEXT).size().x;
        if width + cw + ell_w > max_w {
            break;
        }
        out.push(ch);
        width += cw;
    }
    out.push('…');
    out
}

// ---------------------------------------------------------------------------
// Frames
// ---------------------------------------------------------------------------

pub fn card() -> Frame {
    Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(18))
}

pub fn card_tight() -> Frame {
    Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(12))
}

pub fn eyebrow(ui: &mut Ui, text: &str, color: Color32) {
    ui.label(RichText::new(text.to_uppercase()).font(theme::f(700, 10.5)).color(color));
}

// ---------------------------------------------------------------------------
// Text inputs
// ---------------------------------------------------------------------------

/// Single-line input with the app's custom chrome.
pub fn text_input(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    let frame = Frame::new()
        .fill(INPUT_BG)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 8));
    frame
        .show(ui, |ui| {
            ui.set_width(width - 26.0);
            ui.add(
                egui::TextEdit::singleline(value)
                    .frame(Frame::new())
                    .font(theme::f(400, 13.0))
                    .text_color(TEXT)
                    .hint_text(RichText::new(hint).font(theme::f(400, 13.0)).color(FAINT))
                    .desired_width(f32::INFINITY),
            )
        })
        .inner
}

/// Multi-line input with the app's custom chrome.
pub fn text_area(ui: &mut Ui, value: &mut String, hint: &str, rows: usize, width: f32) -> Response {
    let frame = Frame::new()
        .fill(INPUT_BG)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12));
    frame
        .show(ui, |ui| {
            ui.set_width(width - 26.0);
            ui.add(
                egui::TextEdit::multiline(value)
                    .frame(Frame::new())
                    .font(theme::f(400, 13.0))
                    .text_color(TEXT)
                    .hint_text(RichText::new(hint).font(theme::f(400, 13.0)).color(FAINT))
                    .desired_width(f32::INFINITY)
                    .desired_rows(rows),
            )
        })
        .inner
}

/// Read-only looking text area (used for the phone clipboard preview).
pub fn read_only_area(ui: &mut Ui, text: &str, placeholder: &str, rows: usize, width: f32) {
    let empty = text.trim().is_empty();
    let frame = Frame::new()
        .fill(INPUT_BG)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12));
    frame.show(ui, |ui| {
        ui.set_width(width - 26.0);
        ui.set_min_height(rows as f32 * 18.0);
        if empty {
            ui.label(RichText::new(placeholder).font(theme::f(400, 13.0)).color(FAINT));
        } else {
            ui.add(egui::Label::new(RichText::new(text).font(theme::f(400, 13.0)).color(TEXT)).wrap());
        }
    });
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BtnKind {
    Primary,
    Soft,
    Ghost,
    Danger,
}

pub fn button(ui: &mut Ui, label: &str, icon: Option<&str>, kind: BtnKind) -> Response {
    button_sized(ui, label, icon, kind, false)
}

pub fn button_small(ui: &mut Ui, label: &str, icon: Option<&str>, kind: BtnKind) -> Response {
    button_sized(ui, label, icon, kind, true)
}

fn button_sized(ui: &mut Ui, label: &str, icon_name: Option<&str>, kind: BtnKind, small: bool) -> Response {
    let font = theme::f(600, if small { 12.0 } else { 13.0 });
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), TEXT);
    let pad_x = if small { 10.0 } else { 14.0 };
    let h = if small { 28.0 } else { 36.0 };
    let icon_w = if icon_name.is_some() { 15.0 + 6.0 } else { 0.0 };
    let w = (galley.size().x + pad_x * 2.0 + icon_w).max(h);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    if ui.is_rect_visible(rect) {
        let enabled = ui.is_enabled();
        let hovered = resp.hovered() && enabled;
        let pressed = resp.is_pointer_button_down_on() && enabled;
        let (bg, fg, border) = match kind {
            BtnKind::Primary => (
                if pressed { ACCENT } else if hovered { ACCENT_HOVER } else { ACCENT },
                ACCENT_DARK,
                None,
            ),
            BtnKind::Soft => (
                if hovered { SURFACE_3 } else { SURFACE_2 },
                if hovered { Color32::WHITE } else { TEXT },
                Some(LINE),
            ),
            BtnKind::Ghost => (
                if hovered { white_a(12) } else { Color32::TRANSPARENT },
                if hovered { TEXT } else { MUTED },
                None,
            ),
            BtnKind::Danger => (
                if hovered { danger_a(46) } else { danger_a(24) },
                DANGER,
                Some(danger_a(90)),
            ),
        };
        let (bg, fg) = if enabled { (bg, fg) } else { (bg.gamma_multiply(0.55), fg.gamma_multiply(0.5)) };
        let painter = ui.painter();
        let cr = CornerRadius::same(if small { 8 } else { 10 });
        painter.rect_filled(rect, cr, bg);
        if let Some(b) = border {
            painter.rect_stroke(rect, cr, Stroke::new(1.0, b), StrokeKind::Inside);
        }
        let mut x = rect.left() + pad_x;
        if let Some(ic) = icon_name {
            let is = if small { 14.0 } else { 15.0 };
            let ir = Rect::from_min_size(Pos2::new(x, rect.center().y - is / 2.0), Vec2::splat(is));
            icon(painter, ir, ic, fg);
            x += is + 6.0;
        }
        painter.text(Pos2::new(x, rect.center().y), Align2::LEFT_CENTER, label, font, fg);
    }
    if resp.hovered() && ui.is_enabled() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Small square icon-only button.
pub fn icon_button(ui: &mut Ui, icon_name: &str, danger: bool) -> Response {
    icon_button_sized(ui, icon_name, danger, 30.0)
}

pub fn icon_button_sized(ui: &mut Ui, icon_name: &str, danger: bool, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered() && ui.is_enabled();
        let base = if danger { DANGER } else { MUTED };
        if hovered {
            ui.painter().rect_filled(rect, CornerRadius::same(8), if danger { danger_a(40) } else { white_a(14) });
        }
        let is = size * 0.56;
        let ir = Rect::from_center_size(rect.center(), Vec2::splat(is));
        icon(ui.painter(), ir, icon_name, if hovered { if danger { Color32::from_rgb(0xff, 0xa3, 0xaf) } else { Color32::WHITE } } else { base });
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Toggle switch with a label (whole row is clickable).
pub fn toggle(ui: &mut Ui, on: bool, label: &str) -> Response {
    let font = theme::f(500, 13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), TEXT);
    let w = 38.0 + 10.0 + galley.size().x;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let sw = Rect::from_min_size(Pos2::new(rect.left(), rect.center().y - 10.0), Vec2::new(38.0, 20.0));
        let bg = if on { ACCENT } else { Color32::from_rgb(0x2a, 0x38, 0x55) };
        p.rect_filled(sw, CornerRadius::same(10), bg);
        let cx = if on { sw.right() - 10.0 } else { sw.left() + 10.0 };
        p.circle_filled(Pos2::new(cx, sw.center().y), 7.0, if on { ACCENT_DARK } else { Color32::from_rgb(0xc3, 0xd2, 0xe8) });
        p.text(Pos2::new(rect.left() + 48.0, rect.center().y), Align2::LEFT_CENTER, label, font, TEXT);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

// ---------------------------------------------------------------------------
// Pills, bars, misc
// ---------------------------------------------------------------------------

/// Small rounded badge. Returns the response (for tooltips).
pub fn pill(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> Response {
    pill_with_dot(ui, text, fg, bg, false)
}

pub fn pill_with_dot(ui: &mut Ui, text: &str, fg: Color32, bg: Color32, dot: bool) -> Response {
    let font = theme::f(600, 11.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), fg);
    let dot_w = if dot { 12.0 } else { 0.0 };
    let w = galley.size().x + 18.0 + dot_w;
    let h = 22.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(11), bg);
    let mut x = rect.left() + 9.0;
    if dot {
        p.circle_filled(Pos2::new(x + 3.0, rect.center().y), 3.0, fg);
        x += dot_w;
    }
    p.text(Pos2::new(x, rect.center().y), Align2::LEFT_CENTER, text, font, fg);
    resp
}

/// Rounded progress bar. Returns the used rect.
pub fn bar(ui: &mut Ui, frac: f32, color: Color32, width: f32, height: f32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same((height / 2.0).ceil() as u8), white_a(18));
    let frac = frac.clamp(0.0, 1.0);
    if frac > 0.0 {
        let fill = Rect::from_min_size(rect.min, Vec2::new((rect.width() * frac).max(height.min(rect.width() * frac)), rect.height()));
        p.rect_filled(fill, CornerRadius::same((height / 2.0).ceil() as u8), color);
    }
    rect
}

/// App icon tile: rounded square with initials + colored background.
pub fn app_tile(painter: &Painter, rect: Rect, short: &str, color: [u8; 3]) {
    painter.rect_filled(rect, CornerRadius::same((rect.width() * 0.28) as u8), Color32::from_rgb(color[0], color[1], color[2]));
    let font = theme::f(800, rect.width() * 0.34);
    painter.text(rect.center(), Align2::CENTER_CENTER, short, font, Color32::WHITE);
}

/// Thin vertical divider with some breathing room.
pub fn divider(ui: &mut Ui) {
    ui.add_space(2.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, LINE_SOFT);
    ui.add_space(2.0);
}

/// Placeholder block shown when a list is empty or errored.
pub fn empty_state(ui: &mut Ui, icon_name: &str, title: &str, text: &str) {
    let avail = ui.available_width();
    let height = 168.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(avail, height), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(14), Color32::from_rgba_unmultiplied(9, 13, 25, 120));
    p.rect_stroke(rect, CornerRadius::same(14), Stroke::new(1.0, LINE), StrokeKind::Inside);
    let ic = Rect::from_center_size(Pos2::new(rect.center().x, rect.top() + 46.0), Vec2::splat(30.0));
    icon(p, ic, icon_name, FAINT);
    p.text(Pos2::new(rect.center().x, rect.top() + 82.0), Align2::CENTER_CENTER, title, theme::f(700, 13.5), TEXT_SOFT);
    let max_w = (rect.width() - 60.0).max(80.0);
    let mut job = egui::text::LayoutJob::simple(text.to_string(), theme::f(400, 12.0), FAINT, max_w);
    job.wrap.max_width = max_w;
    job.halign = Align::LEFT;
    let galley = p.layout_job(job);
    let pos = Pos2::new(rect.center().x - galley.size().x / 2.0, rect.top() + 98.0);
    p.galley(pos, galley, FAINT);
}

// ---------------------------------------------------------------------------
// Line icons (24x24 grid drawn with strokes)
// ---------------------------------------------------------------------------

fn arc_points(cx: f32, cy: f32, r: f32, a0: f32, a1: f32, n: usize) -> Vec<(f32, f32)> {
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let a = (a0 + (a1 - a0) * t).to_radians();
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

pub fn icon(painter: &Painter, rect: Rect, name: &str, color: Color32) {
    let s = rect.width().min(rect.height()) / 24.0;
    let o = Rect::from_center_size(rect.center(), Vec2::splat(24.0 * s)).min;
    let p = |x: f32, y: f32| Pos2::new(o.x + x * s, o.y + y * s);
    let stroke = Stroke::new((1.9 * s).max(1.25), color);
    let thin = Stroke::new((1.6 * s).max(1.1), color);
    let line = |a: (f32, f32), b: (f32, f32)| {
        painter.line_segment([p(a.0, a.1), p(b.0, b.1)], stroke);
    };
    let poly = |pts: &[(f32, f32)], st: Stroke| {
        let v: Vec<Pos2> = pts.iter().map(|(x, y)| p(*x, *y)).collect();
        painter.add(Shape::line(v, st));
    };
    let circle = |cx: f32, cy: f32, r: f32, st: Stroke| {
        painter.circle_stroke(p(cx, cy), r * s, st);
    };
    let rect_s = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32, st: Stroke| {
        painter.rect_stroke(Rect::from_min_max(p(x0, y0), p(x1, y1)), CornerRadius::same((r * s) as u8), st, StrokeKind::Middle);
    };

    match name {
        "home" => {
            poly(&[(3.0, 11.0), (12.0, 3.6), (21.0, 11.0)], stroke);
            poly(&[(5.6, 10.0), (5.6, 20.0), (18.4, 20.0), (18.4, 10.0)], stroke);
            poly(&[(10.0, 20.0), (10.0, 14.2), (14.0, 14.2), (14.0, 20.0)], thin);
        }
        "bell" | "bell-ring" => {
            let pts: Vec<(f32, f32)> = arc_points(12.0, 11.2, 5.6, 180.0, 360.0, 10)
                .into_iter()
                .map(|(x, y)| (x, y + 0.8))
                .chain([(17.6, 16.8), (6.4, 16.8), (6.4, 12.0)])
                .collect();
            poly(&pts, stroke);
            line((4.0, 16.8), (20.0, 16.8));
            painter.circle_filled(p(12.0, 19.6), 1.35 * s, color);
            if name == "bell-ring" {
                poly(&[(3.2, 6.0), (4.6, 9.0)], thin);
                poly(&[(20.8, 6.0), (19.4, 9.0)], thin);
            }
        }
        "mute" => {
            poly(&[(6.4, 16.8), (6.4, 12.0), (7.0, 9.8), (9.0, 7.8), (12.0, 6.8), (15.0, 7.8), (16.4, 9.2)], stroke);
            poly(&[(17.6, 12.0), (17.6, 16.8), (19.4, 16.8)], stroke);
            line((4.2, 16.8), (14.0, 16.8));
            painter.circle_filled(p(12.0, 19.6), 1.35 * s, color);
            line((4.0, 4.0), (20.0, 20.0));
        }
        "phone" => {
            rect_s(7.0, 2.6, 17.0, 21.4, 2.4, stroke);
            line((10.6, 18.3), (13.4, 18.3));
            line((10.6, 5.6), (13.4, 5.6));
        }
        "folder" => {
            poly(&[(3.0, 19.5), (3.0, 6.0), (9.6, 6.0), (11.8, 8.6), (21.0, 8.6), (21.0, 19.5), (3.0, 19.5)], stroke);
        }
        "image" => {
            rect_s(3.4, 4.4, 20.6, 19.6, 2.4, stroke);
            painter.circle_filled(p(8.6, 9.6), 1.55 * s, color);
            poly(&[(4.6, 17.4), (9.6, 12.4), (13.0, 15.6), (15.4, 13.0), (19.6, 17.4)], stroke);
        }
        "clipboard" => {
            rect_s(5.2, 4.4, 18.8, 21.2, 2.2, stroke);
            rect_s(8.8, 2.6, 15.2, 6.2, 1.2, stroke);
            poly(&[(9.0, 11.2), (15.0, 11.2)], thin);
            poly(&[(9.0, 14.6), (15.0, 14.6)], thin);
            poly(&[(9.0, 18.0), (13.0, 18.0)], thin);
        }
        "note" => {
            poly(&[(5.4, 3.4), (15.0, 3.4), (19.0, 7.4), (19.0, 20.6), (5.4, 20.6), (5.4, 3.4)], stroke);
            poly(&[(15.0, 3.4), (15.0, 7.4), (19.0, 7.4)], thin);
            poly(&[(8.6, 12.0), (15.4, 12.0)], thin);
            poly(&[(8.6, 15.6), (15.4, 15.6)], thin);
        }
        "plug" => {
            line((12.0, 21.0), (12.0, 13.4));
            poly(&[(7.6, 8.8), (7.6, 12.2), (12.0, 15.6), (16.4, 12.2), (16.4, 8.8)], stroke);
            line((10.0, 8.8), (10.0, 4.4));
            line((14.0, 8.8), (14.0, 4.4));
        }
        "settings" => {
            circle(12.0, 12.0, 3.2, stroke);
            for i in 0..8 {
                let a = (i as f32 * 45.0).to_radians();
                line((12.0 + 6.0 * a.cos(), 12.0 + 6.0 * a.sin()), (12.0 + 8.6 * a.cos(), 12.0 + 8.6 * a.sin()));
            }
            circle(12.0, 12.0, 0.0, stroke);
        }
        "refresh" | "sync" => {
            poly(&arc_points(12.0, 12.0, 7.0, 30.0, 310.0, 18), stroke);
            let end = 310.0_f32.to_radians();
            let tip = (12.0 + 7.0 * end.cos(), 12.0 + 7.0 * end.sin());
            poly(&[(tip.0 - 3.4, tip.1 - 0.4), (tip.0, tip.1), (tip.0 - 0.6, tip.1 - 3.4)], stroke);
        }
        "download" => {
            line((12.0, 3.6), (12.0, 14.6));
            poly(&[(8.2, 11.0), (12.0, 14.8), (15.8, 11.0)], stroke);
            line((4.8, 19.6), (19.2, 19.6));
        }
        "upload" => {
            line((12.0, 15.0), (12.0, 4.0));
            poly(&[(8.2, 7.8), (12.0, 4.0), (15.8, 7.8)], stroke);
            line((4.8, 19.6), (19.2, 19.6));
        }
        "trash" => {
            line((4.4, 6.8), (19.6, 6.8));
            poly(&[(9.4, 6.8), (9.4, 4.2), (14.6, 4.2), (14.6, 6.8)], stroke);
            poly(&[(6.6, 6.8), (7.6, 20.2), (16.4, 20.2), (17.4, 6.8)], stroke);
            line((10.4, 10.4), (10.8, 16.6));
            line((13.6, 10.4), (13.2, 16.6));
        }
        "x" => {
            line((6.0, 6.0), (18.0, 18.0));
            line((18.0, 6.0), (6.0, 18.0));
        }
        "check" => {
            poly(&[(4.8, 12.6), (9.8, 17.6), (19.2, 6.8)], stroke);
        }
        "wifi" => {
            for (r, st) in [(4.8, stroke), (8.6, stroke), (12.4, thin)] {
                let pts: Vec<Pos2> = arc_points(12.0, 19.0, r, 222.0, 318.0, 14).into_iter().map(|(x, y)| p(x, y)).collect();
                painter.add(Shape::line(pts, st));
            }
            painter.circle_filled(p(12.0, 19.0), 1.6 * s, color);
        }
        "usb" => {
            line((12.0, 21.0), (12.0, 4.0));
            poly(&[(9.6, 6.6), (12.0, 3.6), (14.4, 6.6)], stroke);
            painter.circle_filled(p(12.0, 20.0), 1.7 * s, color);
            poly(&[(12.0, 15.6), (8.0, 13.0), (8.0, 10.4)], thin);
            painter.rect_filled(Rect::from_center_size(p(8.0, 10.0), Vec2::splat(2.8 * s)), CornerRadius::same(1), color);
            poly(&[(12.0, 12.6), (16.0, 10.4), (16.0, 8.4)], thin);
            painter.circle_filled(p(16.0, 8.0), 1.5 * s, color);
        }
        "search" => {
            circle(10.8, 10.8, 6.2, stroke);
            line((15.6, 15.6), (20.2, 20.2));
        }
        "copy" => {
            rect_s(8.6, 8.6, 20.2, 20.2, 2.2, stroke);
            poly(&[(15.6, 5.2), (4.0, 5.2), (4.0, 16.2)], stroke);
        }
        "send" => {
            poly(&[(3.4, 11.4), (20.6, 3.8), (14.0, 20.4), (10.8, 13.6), (3.4, 11.4)], stroke);
            line((10.8, 13.6), (20.4, 4.0));
        }
        "pin" => {
            circle(12.0, 9.0, 3.4, stroke);
            poly(&[(9.4, 11.6), (12.0, 20.6), (14.6, 11.6)], stroke);
        }
        "plus" => {
            line((12.0, 5.0), (12.0, 19.0));
            line((5.0, 12.0), (19.0, 12.0));
        }
        "external" => {
            poly(&[(13.4, 5.2), (19.0, 5.2), (19.0, 10.8)], stroke);
            line((19.0, 5.2), (11.0, 13.2));
            poly(&[(16.0, 13.6), (16.0, 19.0), (5.0, 19.0), (5.0, 8.0), (10.4, 8.0)], stroke);
        }
        "chevron-right" => poly(&[(9.4, 5.6), (15.8, 12.0), (9.4, 18.4)], stroke),
        "chevron-left" => poly(&[(14.6, 5.6), (8.2, 12.0), (14.6, 18.4)], stroke),
        "chevron-down" => poly(&[(5.6, 9.4), (12.0, 15.8), (18.4, 9.4)], stroke),
        "clock" => {
            circle(12.0, 12.0, 8.4, stroke);
            poly(&[(12.0, 7.2), (12.0, 12.2), (15.6, 14.2)], stroke);
        }
        "monitor" => {
            rect_s(3.0, 4.4, 21.0, 16.6, 2.2, stroke);
            line((12.0, 16.6), (12.0, 20.0));
            line((8.2, 20.4), (15.8, 20.4));
        }
        "info" => {
            circle(12.0, 12.0, 8.6, stroke);
            line((12.0, 11.0), (12.0, 16.8));
            painter.circle_filled(p(12.0, 7.8), 1.2 * s, color);
        }
        "bolt" => {
            poly(&[(13.2, 2.6), (5.4, 13.4), (11.2, 13.4), (10.0, 21.4), (18.6, 10.2), (12.8, 10.2), (13.2, 2.6)], stroke);
        }
        "folder-open" => {
            poly(&[(3.0, 19.5), (3.0, 6.0), (9.6, 6.0), (11.8, 8.6), (19.6, 8.6), (19.6, 11.0)], stroke);
            poly(&[(3.0, 19.5), (6.4, 11.4), (21.6, 11.4), (18.4, 19.5), (3.0, 19.5)], thin);
        }
        "back" => {
            poly(&[(14.6, 5.2), (7.8, 12.0), (14.6, 18.8)], stroke);
            line((7.8, 12.0), (20.2, 12.0));
        }
        "recents" => {
            rect_s(4.2, 6.8, 15.8, 17.8, 2.2, stroke);
            rect_s(8.6, 4.4, 19.8, 15.4, 2.2, thin);
        }
        "power" => {
            let pts: Vec<Pos2> = arc_points(12.0, 12.8, 6.8, -52.0, 232.0, 20)
                .into_iter()
                .map(|(x, y)| p(x, y))
                .collect();
            painter.add(Shape::line(pts, stroke));
            line((12.0, 3.6), (12.0, 11.8));
        }
        "vol-up" => {
            poly(&[(3.6, 9.4), (7.4, 9.4), (11.6, 5.6), (11.6, 18.4), (7.4, 14.6), (3.6, 14.6), (3.6, 9.4)], stroke);
            for r in [4.6_f32, 7.0] {
                let pts: Vec<Pos2> = arc_points(11.2, 12.0, r, -46.0, 46.0, 8)
                    .into_iter()
                    .map(|(x, y)| p(x, y))
                    .collect();
                painter.add(Shape::line(pts, thin));
            }
        }
        "vol-down" => {
            poly(&[(3.6, 9.4), (7.4, 9.4), (11.6, 5.6), (11.6, 18.4), (7.4, 14.6), (3.6, 14.6), (3.6, 9.4)], stroke);
            line((15.0, 12.0), (20.0, 12.0));
        }
        "remote" => {
            rect_s(6.4, 2.6, 16.2, 21.4, 2.4, stroke);
            poly(
                &[
                    (10.2, 8.0),
                    (10.2, 13.6),
                    (11.8, 12.2),
                    (12.9, 14.8),
                    (13.9, 14.3),
                    (12.9, 11.8),
                    (14.7, 11.6),
                    (10.2, 8.0),
                ],
                thin,
            );
        }
        _ => {
            circle(12.0, 12.0, 8.0, stroke);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ellipsize_text() {
        assert_eq!(ellipsize("halo", 10), "halo");
        assert_eq!(ellipsize("halo dunia", 6), "halo …");
        assert_eq!(ellipsize("abcdef", 6), "abcdef");
    }
}
