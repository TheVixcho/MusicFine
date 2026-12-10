//! Tokens de diseño de MusicFine (misma escala que SourceOpenFilm: superficies planas, un solo acento).
use eframe::egui::{self, Color32, FontFamily, FontId, Rounding, Stroke, TextStyle};

pub const BG_DARK: Color32 = Color32::from_rgb(13, 13, 17);
pub const BG_PANEL: Color32 = Color32::from_rgb(22, 22, 28);
pub const BG_CARD: Color32 = Color32::from_rgb(30, 30, 38);
pub const BG_WIDGET: Color32 = Color32::from_rgb(40, 40, 50);
pub const BG_WIDGET_HOVER: Color32 = Color32::from_rgb(52, 52, 65);
pub const BORDER: Color32 = Color32::from_rgb(44, 44, 56);
pub const ACCENT: Color32 = Color32::from_rgb(64, 132, 255);
pub const ACCENT_SOFT: Color32 = Color32::from_rgba_premultiplied(13, 26, 51, 51);
pub const AMBER: Color32 = Color32::from_rgb(255, 168, 38);
pub const GREEN: Color32 = Color32::from_rgb(52, 199, 112);
pub const DANGER: Color32 = Color32::from_rgb(240, 82, 82);
pub const TEXT: Color32 = Color32::from_rgb(236, 236, 242);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(146, 146, 164);

pub mod space {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 24.0;
}
pub mod radius {
    pub const SM: f32 = 4.0;
    pub const MD: f32 = 7.0;
    pub const LG: f32 = 10.0;
    pub const XL: f32 = 14.0;
    pub const PILL: f32 = 999.0;
}
pub mod size {
    pub const CONTROL: f32 = 32.0;
    pub const CONTROL_SM: f32 = 26.0;
    pub const ROW: f32 = 40.0;
}

pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG_PANEL;
    v.window_fill = BG_CARD;
    v.extreme_bg_color = Color32::from_rgb(16, 16, 21);
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = ACCENT.linear_multiply(0.45);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    v.window_stroke = Stroke::new(1.0_f32, BORDER);
    let r = Rounding::same(radius::MD);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.rounding = r;
    }
    v.widgets.noninteractive.bg_fill = BG_CARD;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.inactive.bg_fill = BG_WIDGET;
    v.widgets.inactive.weak_bg_fill = BG_WIDGET;
    v.widgets.hovered.bg_fill = BG_WIDGET_HOVER;
    v.widgets.hovered.weak_bg_fill = BG_WIDGET_HOVER;
    v.widgets.active.bg_fill = ACCENT;
    ctx.set_visuals(v);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(space::SM, space::SM);
    style.spacing.button_padding = egui::vec2(space::MD, space::XS + 2.0);
    style.text_styles = [
        (TextStyle::Heading, FontId::new(20.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(13.5, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(11.5, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
    ]
    .into();
    ctx.set_style(style);
}
