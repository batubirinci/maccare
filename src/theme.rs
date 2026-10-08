use eframe::egui::{self, Color32, CornerRadius, Stroke, Theme, Visuals};

pub const BACKGROUND: Color32 = Color32::from_rgb(245, 248, 252);
pub const SIDEBAR: Color32 = Color32::from_rgb(224, 239, 252);
pub const CARD: Color32 = Color32::WHITE;
pub const BLUE: Color32 = Color32::from_rgb(24, 91, 178);
pub const TEXT: Color32 = Color32::from_rgb(27, 46, 69);
pub const MUTED: Color32 = Color32::from_rgb(90, 107, 126);
pub const AMBER: Color32 = Color32::from_rgb(155, 99, 21);
/// Text/icon color used on the selected blue navigation chip.
pub const WHITE_ON_BLUE: Color32 = Color32::WHITE;
/// Hover highlight for the navigation icon rail chips.
pub const CHIP_HOVER: Color32 = Color32::from_rgb(198, 222, 247);
const BORDER: Color32 = Color32::from_rgb(224, 232, 242);
const HOVER: Color32 = Color32::from_rgb(216, 233, 250);

/// Apply MacCare's light visual system to an egui context.
///
/// MacCare is light-only in v1, so both egui theme slots receive the same
/// light surface. This keeps the content readable even when macOS reports a
/// dark system theme after startup (egui otherwise switches to its default
/// dark style, which darkened the content area while our text stayed dark).
pub fn configure(ctx: &egui::Context) {
    let mut visuals = Visuals::light();
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = CARD;
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.extreme_bg_color = CARD;
    visuals.faint_bg_color = Color32::from_rgb(238, 243, 250);
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = BLUE;
    visuals.selection.bg_fill = Color32::from_rgb(151, 197, 244);
    visuals.selection.stroke = Stroke::new(1.0, TEXT);
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.bg_stroke = Stroke::new(1.0, BORDER);
        widget.fg_stroke = Stroke::new(1.0, TEXT);
    }
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(238, 243, 250);
    visuals.widgets.hovered.weak_bg_fill = HOVER;
    visuals.widgets.hovered.bg_fill = HOVER;
    visuals.widgets.open.weak_bg_fill = HOVER;
    // `active.bg_fill` also drives checked checkboxes; keep it light so the
    // dark active text stroke (used for `strong()` text) stays readable.
    visuals.widgets.active.bg_fill = Color32::from_rgb(198, 222, 247);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(198, 222, 247);
    ctx.set_theme(Theme::Light);
    ctx.set_visuals_of(Theme::Light, visuals.clone());
    ctx.set_visuals_of(Theme::Dark, visuals);
}

/// Native window backdrop so pre-paint frames never show eframe's dark default.
pub fn clear_color() -> [f32; 4] {
    BACKGROUND.to_normalized_gamma_f32()
}

/// Create a consistent rounded surface for overview content.
pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(egui::Margin::same(20))
}
