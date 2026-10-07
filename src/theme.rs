use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};

pub const BACKGROUND: Color32 = Color32::from_rgb(245, 248, 252);
pub const SIDEBAR: Color32 = Color32::from_rgb(224, 239, 252);
pub const CARD: Color32 = Color32::WHITE;
pub const BLUE: Color32 = Color32::from_rgb(24, 91, 178);
pub const TEXT: Color32 = Color32::from_rgb(27, 46, 69);
pub const MUTED: Color32 = Color32::from_rgb(90, 107, 126);
pub const AMBER: Color32 = Color32::from_rgb(155, 99, 21);

/// Apply MacCare's light visual system to an egui context.
pub fn configure(ctx: &egui::Context) {
    let mut visuals = Visuals::light();
    visuals.panel_fill = BACKGROUND;
    visuals.override_text_color = Some(TEXT);
    visuals.widgets.active.bg_fill = BLUE;
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(216, 233, 250);
    ctx.set_visuals(visuals);
}

/// Create a consistent rounded surface for overview content.
pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, Color32::from_rgb(224, 232, 242)))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(egui::Margin::same(20))
}
