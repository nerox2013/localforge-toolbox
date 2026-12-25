use egui::{Color32, Context, Frame, Margin, Rounding, Stroke, Style, Visuals};
use localforge_core::ThemeMode;
use std::time::Instant;

pub const ACCENT: Color32 = Color32::from_rgb(99, 102, 241); // Indigo 500
pub const SUCCESS: Color32 = Color32::from_rgb(16, 185, 129); // Emerald 500
pub const WARNING: Color32 = Color32::from_rgb(245, 158, 11); // Amber 500
pub const DANGER: Color32 = Color32::from_rgb(239, 68, 68); // Red 500
pub const MUTED_DARK: Color32 = Color32::from_rgb(148, 163, 184); // Slate 400
pub const MUTED_LIGHT: Color32 = Color32::from_rgb(100, 116, 139); // Slate 500

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Error,
    Info,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub message: String,
    pub kind: ToastKind,
    pub created_at: Instant,
}

pub fn apply_theme(ctx: &Context, mode: ThemeMode) {
    let mut style: Style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.window_margin = Margin::same(12.0);

    let mut visuals = match mode {
        ThemeMode::Dark => {
            let mut v = Visuals::dark();
            v.panel_fill = Color32::from_rgb(15, 23, 42); // Slate 900
            v.window_fill = Color32::from_rgb(30, 41, 59); // Slate 800
            v.extreme_bg_color = Color32::from_rgb(11, 17, 32);
            v.faint_bg_color = Color32::from_rgb(24, 34, 53);
            v.widgets.noninteractive.bg_fill = Color32::from_rgb(30, 41, 59);
            v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(226, 232, 240));
            v.widgets.inactive.bg_fill = Color32::from_rgb(38, 50, 72);
            v.widgets.hovered.bg_fill = Color32::from_rgb(51, 65, 85);
            v.widgets.active.bg_fill = ACCENT;
            v.selection.bg_fill = Color32::from_rgba_unmultiplied(99, 102, 241, 90);
            v
        }
        ThemeMode::Light => {
            let mut v = Visuals::light();
            v.panel_fill = Color32::from_rgb(248, 250, 252); // Slate 50
            v.window_fill = Color32::WHITE;
            v.extreme_bg_color = Color32::from_rgb(241, 245, 249);
            v.widgets.inactive.bg_fill = Color32::from_rgb(226, 232, 240);
            v.widgets.hovered.bg_fill = Color32::from_rgb(203, 213, 225);
            v.widgets.active.bg_fill = ACCENT;
            v.selection.bg_fill = Color32::from_rgba_unmultiplied(99, 102, 241, 60);
            v
        }
    };

    visuals.window_rounding = Rounding::same(10.0);
    visuals.widgets.noninteractive.rounding = Rounding::same(8.0);
    visuals.widgets.inactive.rounding = Rounding::same(6.0);
    visuals.widgets.hovered.rounding = Rounding::same(6.0);
    visuals.widgets.active.rounding = Rounding::same(6.0);

    style.visuals = visuals;
    ctx.set_style(style);
}

pub fn card_frame(mode: ThemeMode) -> Frame {
    let (fill, stroke_col) = match mode {
        ThemeMode::Dark => (Color32::from_rgb(23, 33, 52), Color32::from_rgb(51, 65, 85)),
        ThemeMode::Light => (Color32::WHITE, Color32::from_rgb(203, 213, 225)),
    };
    Frame::none()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, stroke_col))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::same(14.0))
}

pub fn muted_color(mode: ThemeMode) -> Color32 {
    match mode {
        ThemeMode::Dark => MUTED_DARK,
        ThemeMode::Light => MUTED_LIGHT,
    }
}
