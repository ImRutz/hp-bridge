//! Visual language for HPBridge Desktop: deep navy surfaces, teal accent,
//! Plus Jakarta Sans for UI text and JetBrains Mono for code/paths.

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, Visuals};
use std::sync::Arc;

pub const BG: Color32 = Color32::from_rgb(0x09, 0x0d, 0x19);
pub const SIDEBAR: Color32 = Color32::from_rgb(0x0b, 0x11, 0x20);
pub const SURFACE: Color32 = Color32::from_rgb(0x0f, 0x17, 0x29);
pub const SURFACE_2: Color32 = Color32::from_rgb(0x14, 0x1f, 0x36);
pub const SURFACE_3: Color32 = Color32::from_rgb(0x1a, 0x28, 0x44);
pub const INPUT_BG: Color32 = Color32::from_rgb(0x08, 0x10, 0x1e);
pub const LINE: Color32 = Color32::from_rgb(0x1c, 0x29, 0x40);
pub const LINE_SOFT: Color32 = Color32::from_rgb(0x16, 0x21, 0x35);
pub const TEXT: Color32 = Color32::from_rgb(0xe6, 0xee, 0xfc);
pub const TEXT_SOFT: Color32 = Color32::from_rgb(0xc3, 0xd2, 0xe8);
pub const MUTED: Color32 = Color32::from_rgb(0x8f, 0xa3, 0xc0);
pub const FAINT: Color32 = Color32::from_rgb(0x5f, 0x71, 0x8f);
pub const ACCENT: Color32 = Color32::from_rgb(0x2d, 0xd4, 0xbf);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x5e, 0xea, 0xd4);
pub const ACCENT_DARK: Color32 = Color32::from_rgb(0x04, 0x1a, 0x20);
pub const DANGER: Color32 = Color32::from_rgb(0xfb, 0x71, 0x85);
pub const AMBER: Color32 = Color32::from_rgb(0xfb, 0xbf, 0x24);
pub const GREEN: Color32 = Color32::from_rgb(0x34, 0xd3, 0x99);
pub const BLUE: Color32 = Color32::from_rgb(0x60, 0xa5, 0xfa);

pub fn accent_a(a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(0x2d, 0xd4, 0xbf, a)
}
pub fn amber_a(a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(0xfb, 0xbf, 0x24, a)
}
pub fn danger_a(a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(0xfb, 0x71, 0x85, a)
}
pub fn white_a(a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, a)
}

/// Font family for a weight: 400/500/600/700/800 (Jakarta) or 1000+ for mono.
pub fn family(weight: u16) -> FontFamily {
    match weight {
        0..=449 => FontFamily::Proportional,
        450..=549 => FontFamily::Name("jakarta-500".into()),
        550..=649 => FontFamily::Name("jakarta-600".into()),
        650..=749 => FontFamily::Name("jakarta-700".into()),
        _ => FontFamily::Name("jakarta-800".into()),
    }
}

/// UI font id at a given weight and size (px).
pub fn f(weight: u16, size: f32) -> FontId {
    FontId::new(size, family(weight))
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Shorthand for styled text.
pub fn rich(text: impl Into<String>, weight: u16, size: f32, color: Color32) -> egui::RichText {
    egui::RichText::new(text).font(f(weight, size)).color(color)
}

pub fn setup(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_string(), Arc::new(FontData::from_static(bytes)));
    };
    add("jakarta-400", include_bytes!("../assets/fonts/jakarta-400.ttf"));
    add("jakarta-500", include_bytes!("../assets/fonts/jakarta-500.ttf"));
    add("jakarta-600", include_bytes!("../assets/fonts/jakarta-600.ttf"));
    add("jakarta-700", include_bytes!("../assets/fonts/jakarta-700.ttf"));
    add("jakarta-800", include_bytes!("../assets/fonts/jakarta-800.ttf"));
    add("mono-400", include_bytes!("../assets/fonts/jetbrains-400.ttf"));
    add("mono-500", include_bytes!("../assets/fonts/jetbrains-500.ttf"));
    add("mono-600", include_bytes!("../assets/fonts/jetbrains-700.ttf"));

    use FontFamily as Fam;
    for (fam, name) in [
        ("jakarta-500", "jakarta-500"),
        ("jakarta-600", "jakarta-600"),
        ("jakarta-700", "jakarta-700"),
        ("jakarta-800", "jakarta-800"),
        ("mono-600", "mono-600"),
    ] {
        fonts.families.insert(Fam::Name(fam.into()), vec![name.into()]);
    }

    let prop = fonts.families.entry(Fam::Proportional).or_default();
    prop.insert(0, "jakarta-400".into());
    let mono_f = fonts.families.entry(Fam::Monospace).or_default();
    mono_f.insert(0, "mono-400".into());

    ctx.set_fonts(fonts);
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_visuals(visuals());
    ctx.all_styles_mut(|style| {
        use egui::TextStyle;
        style.text_styles.insert(TextStyle::Body, f(400, 13.5));
        style.text_styles.insert(TextStyle::Button, f(600, 13.0));
        style.text_styles.insert(TextStyle::Small, f(400, 11.5));
        style.text_styles.insert(TextStyle::Heading, f(700, 20.0));
        style.text_styles.insert(TextStyle::Monospace, mono(12.0));
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
        style.spacing.interact_size = egui::vec2(36.0, 30.0);
        style.spacing.scroll.bar_width = 6.0;
        style.spacing.scroll.floating = true;
        style.interaction.selectable_labels = false;
    });
}

pub fn visuals() -> Visuals {
    let mut v = Visuals::dark();
    v.dark_mode = true;
    v.panel_fill = BG;
    v.window_fill = SURFACE;
    v.window_stroke = Stroke::new(1.0, LINE);
    v.window_corner_radius = egui::CornerRadius::same(16);
    v.menu_corner_radius = egui::CornerRadius::same(10);
    v.extreme_bg_color = INPUT_BG;
    v.faint_bg_color = SURFACE_2;
    v.hyperlink_color = ACCENT;
    v.warn_fg_color = AMBER;
    v.error_fg_color = DANGER;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = accent_a(70);
    v.selection.stroke = Stroke::new(1.0, ACCENT);

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = SURFACE;
    w.noninteractive.weak_bg_fill = SURFACE;
    w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    w.noninteractive.corner_radius = egui::CornerRadius::same(12);

    w.inactive.bg_fill = SURFACE_2;
    w.inactive.weak_bg_fill = SURFACE_2;
    w.inactive.bg_stroke = Stroke::new(1.0, LINE);
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    w.inactive.corner_radius = egui::CornerRadius::same(10);

    w.hovered.bg_fill = SURFACE_3;
    w.hovered.weak_bg_fill = SURFACE_3;
    w.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x2c, 0x40, 0x62));
    w.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    w.hovered.corner_radius = egui::CornerRadius::same(10);
    w.hovered.expansion = 0.0;

    w.active.bg_fill = Color32::from_rgb(0x22, 0x33, 0x52);
    w.active.weak_bg_fill = Color32::from_rgb(0x22, 0x33, 0x52);
    w.active.bg_stroke = Stroke::new(1.0, ACCENT);
    w.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    w.active.corner_radius = egui::CornerRadius::same(10);

    w.open.bg_fill = SURFACE_2;
    w.open.weak_bg_fill = SURFACE_2;
    w.open.bg_stroke = Stroke::new(1.0, LINE);
    w.open.fg_stroke = Stroke::new(1.0, TEXT);
    w.open.corner_radius = egui::CornerRadius::same(10);
    v
}
