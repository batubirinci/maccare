//! Shared warm flat UI components for view redesign.
//!
//! Provides reusable headers, metric cards, quick folder chips, info banners,
//! and status badges across all 10 application views.

#![allow(dead_code)]

use eframe::egui::{self, Color32, CornerRadius, Margin, Response, RichText, Stroke, Vec2};

use crate::{
    icons::{self, Glyph},
    illustration,
    model::Destination,
    theme,
};

/// Prominent warm flat header with tool character illustration and descriptive text.
pub fn hero_header(
    ui: &mut egui::Ui,
    destination: Destination,
    title: &str,
    subtitle: &str,
    is_dark: bool,
) {
    let card_response = theme::card_show(ui, |ui| {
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
///
/// The card spans the width of its parent, so place it inside `ui.columns` to
/// get an even, top-aligned row.
pub fn kpi_card(
    ui: &mut egui::Ui,
    title: &str,
    value: &str,
    subtitle: &str,
    accent_color: Color32,
) {
    let card_resp = theme::card_show(ui, |ui| {
        let title_resp = ui.label(
            RichText::new(title)
                .size(13.0)
                .strong()
                .color(theme::muted()),
        );
        title_resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), title.to_string())
        });

        ui.add_space(4.0);
        let value_resp = ui.label(RichText::new(value).size(26.0).strong().color(accent_color));
        value_resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), value.to_string())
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
    .corner_radius(CornerRadius::same(10))
    .fill(theme::accent())
    .stroke(Stroke::new(2.0, theme::palette().border))
    .min_size(egui::vec2(0.0, 36.0));

    let response = ui.add(button);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), text.to_string())
    });
    response
}

/// Secondary action button with card fill and ink outline.
pub fn secondary_button(ui: &mut egui::Ui, text: &str) -> Response {
    let button = egui::Button::new(RichText::new(text).size(13.0).strong().color(theme::text()))
        .corner_radius(CornerRadius::same(10))
        .fill(theme::palette().card)
        .stroke(Stroke::new(2.0, theme::palette().border))
        .min_size(egui::vec2(0.0, 36.0));

    let response = ui.add(button);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), text.to_string())
    });
    response
}

/// Row-selection presets shared by result lists (CCleaner-style).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SelectionPreset {
    Recommended,
    All,
    None,
}

impl SelectionPreset {
    pub const fn title(self) -> &'static str {
        match self {
            Self::Recommended => "Önerilen",
            Self::All => "Tümü",
            Self::None => "Hiçbiri",
        }
    }
}

/// What a row represents for the "Recommended" preset: disposable cache-like
/// data is preselected, personal documents are not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PresetKind {
    CacheLike,
    DocumentLike,
}

/// Apply a preset to a row selection vector in place.
pub fn preset_applies(preset: SelectionPreset, kind_hint: PresetKind, selected: &mut [bool]) {
    let target = match preset {
        SelectionPreset::All => true,
        SelectionPreset::None => false,
        SelectionPreset::Recommended => matches!(kind_hint, PresetKind::CacheLike),
    };
    selected.fill(target);
}

/// Chip row switching between selection presets. Returns the newly selected
/// preset when the user clicked one of the chips.
pub fn selection_preset_buttons(ui: &mut egui::Ui, current: &mut SelectionPreset) {
    ui.horizontal(|ui| {
        for preset in [
            SelectionPreset::Recommended,
            SelectionPreset::All,
            SelectionPreset::None,
        ] {
            let active = *current == preset;
            let label = format!("Ön seçim: {}", preset.title());
            let fill = if active {
                theme::accent()
            } else {
                theme::palette().card
            };
            let text_color = if active {
                Color32::WHITE
            } else {
                theme::text()
            };
            let button = egui::Button::new(
                RichText::new(preset.title())
                    .size(12.0)
                    .strong()
                    .color(text_color),
            )
            .corner_radius(CornerRadius::same(8))
            .fill(fill)
            .stroke(Stroke::new(1.5, theme::palette().border))
            .min_size(egui::vec2(0.0, 28.0));
            let response = ui.add(button);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label.clone())
            });
            if response.clicked() {
                *current = preset;
            }
        }
    });
}

/// Sort keys shared by result lists.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SortKey {
    #[default]
    Name,
    Size,
    Modified,
}

impl SortKey {
    pub const fn title(self) -> &'static str {
        match self {
            Self::Name => "Ad",
            Self::Size => "Boyut",
            Self::Modified => "Tarih",
        }
    }
}

/// Chip row switching between sort keys.
pub fn sort_selector(ui: &mut egui::Ui, current: &mut SortKey) {
    ui.horizontal(|ui| {
        for key in [SortKey::Name, SortKey::Size, SortKey::Modified] {
            let active = *current == key;
            let label = format!("Sıralama: {}", key.title());
            let fill = if active {
                theme::accent()
            } else {
                theme::palette().card
            };
            let text_color = if active {
                Color32::WHITE
            } else {
                theme::text()
            };
            let button = egui::Button::new(
                RichText::new(key.title())
                    .size(12.0)
                    .strong()
                    .color(text_color),
            )
            .corner_radius(CornerRadius::same(8))
            .fill(fill)
            .stroke(Stroke::new(1.5, theme::palette().border))
            .min_size(egui::vec2(0.0, 28.0));
            let response = ui.add(button);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label.clone())
            });
            if response.clicked() {
                *current = key;
            }
        }
    });
}

/// Reveal a concrete file or folder in Finder. Read-only `open -R`; returns
/// false when the system call fails (missing path, no Finder session).
pub fn reveal_in_finder(path: &std::path::Path) -> bool {
    std::process::Command::new("open")
        .arg("-R")
        .arg(path)
        .stderr(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Warm flat notification or guidance card.
pub fn info_box(ui: &mut egui::Ui, title: &str, message: &str, is_warn: bool) {
    let title_color = if is_warn {
        theme::warn()
    } else {
        theme::accent()
    };
    let card_resp = theme::card_show(ui, |ui| {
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
///
/// The badge is wrapped in its own row so it keeps the width of its label even
/// inside justified layouts such as `ui.columns`, where bare widgets would be
/// stretched across the whole card and look like buttons.
pub fn status_pill(ui: &mut egui::Ui, label: &str, bg_color: Color32, text_color: Color32) {
    ui.horizontal(|ui| {
        egui::Frame::new()
            .fill(bg_color)
            .stroke(Stroke::new(1.5, theme::palette().border))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(8, 3))
            .show(ui, |ui| {
                let label_resp =
                    ui.label(RichText::new(label).size(11.0).strong().color(text_color));
                label_resp.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Label,
                        ui.is_enabled(),
                        label.to_string(),
                    )
                });
            });
    });
}

/// Rounded tile that frames one vector [`Glyph`], replacing emoji icons.
pub fn glyph_tile(ui: &mut egui::Ui, glyph: Glyph, tint: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(10),
        tint,
        Stroke::new(2.0, theme::palette().border),
        egui::StrokeKind::Inside,
    );
    icons::set()
        .glyph(glyph)
        .paint(painter, rect.shrink(9.0), theme::palette().border);
}

/// Card for one quick scan location. Returns `true` when its chip was clicked.
pub fn location_card(
    ui: &mut egui::Ui,
    glyph: Glyph,
    tint: Color32,
    title: &str,
    description: &str,
    chip_label: &str,
) -> bool {
    theme::card_show(ui, |ui| {
        glyph_tile(ui, glyph, tint);
        ui.add_space(6.0);
        ui.label(RichText::new(title).strong().size(14.0));
        ui.label(RichText::new(description).size(11.0).color(theme::muted()));
        ui.add_space(8.0);
        ui.horizontal(|ui| quick_chip(ui, "", chip_label).clicked())
            .inner
    })
    .inner
}

/// Full-width row offering the native folder picker. Returns `true` when the
/// picker button was clicked; `enabled` is false while a scan is running.
pub fn custom_folder_card(
    ui: &mut egui::Ui,
    title: &str,
    description: &str,
    button_label: &str,
    enabled: bool,
) -> bool {
    theme::card_show(ui, |ui| {
        ui.horizontal(|ui| {
            glyph_tile(ui, Glyph::Search, theme::sunflower());
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(title).strong().size(14.0));
                ui.label(RichText::new(description).size(12.0).color(theme::muted()));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(enabled, |ui| secondary_button(ui, button_label))
                    .inner
                    .clicked()
            })
            .inner
        })
        .inner
    })
    .inner
}
