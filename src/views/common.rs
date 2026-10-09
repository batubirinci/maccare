//! Shared warm flat UI components for view redesign.
//!
//! Provides reusable headers, metric cards, quick folder chips, info banners,
//! and status badges across all 10 application views.

#![allow(dead_code)]

use eframe::egui::{self, Color32, CornerRadius, Margin, Response, RichText, Stroke, Vec2};

use crate::{illustration, model::Destination, theme};

/// Prominent warm flat header with tool character illustration and descriptive text.
pub fn hero_header(
    ui: &mut egui::Ui,
    destination: Destination,
    title: &str,
    subtitle: &str,
    is_dark: bool,
) {
    let card_response = theme::card().show(ui, |ui| {
        ui.horizontal(|ui| {
            let (icon_rect, icon_resp) =
                ui.allocate_exact_size(Vec2::splat(44.0), egui::Sense::hover());
            illustration::draw_character(ui, icon_rect, destination, is_dark);
            icon_resp.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Other,
                    ui.is_enabled(),
                    format!("{} ikonu", title),
                )
            });

            ui.add_space(14.0);

            ui.vertical(|ui| {
                let title_resp = ui.label(RichText::new(title).size(20.0).strong());
                title_resp.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Label,
                        ui.is_enabled(),
                        title.to_string(),
                    )
                });
                ui.add_space(2.0);
                let sub_resp = ui.label(RichText::new(subtitle).size(13.0).color(theme::muted()));
                sub_resp.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Label,
                        ui.is_enabled(),
                        subtitle.to_string(),
                    )
                });
            });
        });
    });

    card_response.response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Other,
            ui.is_enabled(),
            format!("{} başlık kartı", title),
        )
    });
}

/// Key performance indicator (KPI) card displaying a category, prominent value, and subtitle.
pub fn kpi_card(
    ui: &mut egui::Ui,
    width: f32,
    title: &str,
    value: &str,
    subtitle: &str,
    accent_color: Color32,
) {
    ui.allocate_ui_with_layout(
        egui::vec2(width.max(0.0), 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            if width > 0.0 {
                ui.set_min_width(width);
            }
            let card_resp = theme::card().show(ui, |ui| {
                if width > 0.0 {
                    ui.set_min_width((width - 40.0).max(0.0));
                }
                let title_resp = ui.label(
                    RichText::new(title)
                        .size(13.0)
                        .strong()
                        .color(theme::muted()),
                );
                title_resp.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Label,
                        ui.is_enabled(),
                        title.to_string(),
                    )
                });

                ui.add_space(4.0);
                let value_resp =
                    ui.label(RichText::new(value).size(26.0).strong().color(accent_color));
                value_resp.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Label,
                        ui.is_enabled(),
                        value.to_string(),
                    )
                });

                ui.add_space(4.0);
                let sub_resp = ui.label(RichText::new(subtitle).size(12.0).color(theme::muted()));
                sub_resp.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Label,
                        ui.is_enabled(),
                        subtitle.to_string(),
                    )
                });
            });

            card_resp.response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Other,
                    ui.is_enabled(),
                    format!("{}: {} ({})", title, value, subtitle),
                )
            });
        },
    );
}

/// Pill-shaped button for quick presets (e.g. `~/Downloads`, `/Applications`).
pub fn quick_chip(ui: &mut egui::Ui, icon_str: &str, label: &str) -> Response {
    let text = if icon_str.is_empty() {
        label.to_string()
    } else {
        format!("{icon_str}  {label}")
    };
    let button = egui::Button::new(
        RichText::new(&text)
            .size(13.0)
            .strong()
            .color(theme::text()),
    )
    .corner_radius(CornerRadius::same(16))
    .fill(theme::palette().card)
    .stroke(Stroke::new(1.0, theme::palette().border))
    .min_size(egui::vec2(0.0, 30.0));

    let response = ui.add(button);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label.to_string())
    });
    response
}

/// Prominent primary action button with warm flat styling (accent fill, ink outline, bold text).
pub fn primary_button(ui: &mut egui::Ui, text: &str) -> Response {
    let button = egui::Button::new(
        RichText::new(text)
            .size(13.0)
            .strong()
            .color(Color32::WHITE),
    )
    .corner_radius(CornerRadius::same(16))
    .fill(theme::accent())
    .stroke(Stroke::new(1.5, theme::palette().border))
    .min_size(egui::vec2(0.0, 34.0));

    let response = ui.add(button);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), text.to_string())
    });
    response
}

/// Secondary action button with card fill and ink outline.
pub fn secondary_button(ui: &mut egui::Ui, text: &str) -> Response {
    let button = egui::Button::new(RichText::new(text).size(13.0).strong().color(theme::text()))
        .corner_radius(CornerRadius::same(16))
        .fill(theme::palette().card)
        .stroke(Stroke::new(1.5, theme::palette().border))
        .min_size(egui::vec2(0.0, 34.0));

    let response = ui.add(button);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), text.to_string())
    });
    response
}

/// Warm flat notification or guidance card.
pub fn info_box(ui: &mut egui::Ui, title: &str, message: &str, is_warn: bool) {
    let title_color = if is_warn {
        theme::warn()
    } else {
        theme::accent()
    };
    let card_resp = theme::card().show(ui, |ui| {
        let title_resp = ui.label(RichText::new(title).strong().color(title_color));
        title_resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), title.to_string())
        });
        ui.add_space(6.0);
        let msg_resp = ui.label(message);
        msg_resp.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Label,
                ui.is_enabled(),
                message.to_string(),
            )
        });
    });
    card_resp.response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Other,
            ui.is_enabled(),
            format!("{}: {}", title, message),
        )
    });
}

/// Small rounded status badge (e.g. `[RunAtLoad]`, `[KeepAlive]`) with custom styling.
pub fn status_pill(ui: &mut egui::Ui, label: &str, bg_color: Color32, text_color: Color32) {
    egui::Frame::new()
        .fill(bg_color)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            let label_resp = ui.label(RichText::new(label).size(11.0).strong().color(text_color));
            label_resp.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Label,
                    ui.is_enabled(),
                    label.to_string(),
                )
            });
        });
}
