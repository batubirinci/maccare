use std::ops::RangeInclusive;

use eframe::egui::{self, RichText};

use crate::icons;
use crate::model::Destination;
use crate::persistence::{LocalStore, Preferences};
use crate::theme::{self, Appearance};
use crate::views::common;

#[derive(Default)]
pub struct SettingsView {
    pub preferences: Preferences,
    pub issue: Option<String>,
}

impl SettingsView {
    pub fn load(&mut self, store: &LocalStore) {
        let loaded = store.load_preferences();
        self.preferences = loaded.value;
        self.issue = loaded.issue;
    }

    pub fn show(&mut self, ui: &mut egui::Ui, store: Option<&LocalStore>, icons: &icons::IconSet) {
        let is_dark = ui.visuals().dark_mode;
        common::hero_header(
            ui,
            Destination::Settings,
            Destination::Settings.title(),
            Destination::Settings.introduction(),
            is_dark,
        );
        ui.add_space(14.0);

        let enabled = store.is_some();
        let is_compact = ui.available_width() < 560.0;
        let cols = if is_compact { 1 } else { 2 };

        ui.columns(cols, |col_uis| {
            // Col 1: Görünüm & Tema + Hareket & Görseller
            theme::card_show(&mut col_uis[0], |ui| {
                ui.label(RichText::new("Görünüm & Tema").strong().size(15.0));
                ui.add_space(8.0);
                appearance_row(ui, icons, &mut self.preferences.appearance);
            });
            col_uis[0].add_space(10.0);
            theme::card_show(&mut col_uis[0], |ui| {
                ui.label(RichText::new("Hareket & Görseller").strong().size(15.0));
                ui.add_space(8.0);
                let motion_toggle = ui.add_enabled(
                    enabled,
                    egui::Checkbox::new(&mut self.preferences.reduce_motion, "Hareketi azalt"),
                );
                motion_toggle.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::Checkbox,
                        ui.is_enabled() && enabled,
                        self.preferences.reduce_motion,
                        "Hareketi azalt".to_owned(),
                    )
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Vektör animasyonlarını ve geçiş hareketlerini sınırlandırır.")
                        .size(12.0)
                        .color(theme::muted()),
                );
            });

            // Col 2: Temizlik Eşikleri + Gizlilik & Depolama
            let target_col = if cols > 1 { &mut col_uis[1] } else { &mut col_uis[0] };
            theme::card_show(target_col, |ui| {
                ui.label(RichText::new("Temizlik Eşikleri").strong().size(15.0));
                ui.add_space(8.0);
                numeric_row(
                    ui,
                    enabled,
                    "Hızlı Temizlik yaşı (gün)",
                    &mut self.preferences.quick_clean_age_days,
                    1..=3650,
                );
                ui.add_space(6.0);
                numeric_row(
                    ui,
                    enabled,
                    "Büyük dosya eşiği (bayt)",
                    &mut self.preferences.clutter_minimum_bytes,
                    1..=10 * 1024 * 1024 * 1024,
                );
                ui.add_space(6.0);
                numeric_row(
                    ui,
                    enabled,
                    "Eski dosya eşiği (gün)",
                    &mut self.preferences.clutter_minimum_age_days,
                    1..=3650,
                );
            });
            target_col.add_space(10.0);
            theme::card_show(target_col, |ui| {
                ui.label(RichText::new("Gizlilik & Depolama").strong().size(15.0));
                ui.add_space(8.0);
                ui.add_enabled(
                    enabled,
                    egui::Checkbox::new(
                        &mut self.preferences.keep_local_statistics,
                        "Yerel istatistikleri sakla",
                    ),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "İstatistikler ve tercihler yalnızca ~/Library/Application Support/MacCare altında saklanır. Cihaz dışına veri aktarılmaz.",
                    )
                    .size(12.0)
                    .color(theme::muted()),
                );
            });
        });

        // Action row
        ui.add_space(14.0);
        theme::card_show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Tercihleri Uygula").strong().size(14.0));
                    ui.label(
                        RichText::new(
                            "Değişiklikler 'Ayarları kaydet' ile yerel tercihlere kaydedilir.",
                        )
                        .size(12.0)
                        .color(theme::muted()),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let save_btn = egui::Button::new(
                        RichText::new("Ayarları kaydet")
                            .size(13.0)
                            .strong()
                            .color(egui::Color32::WHITE),
                    )
                    .corner_radius(egui::CornerRadius::same(16))
                    .fill(theme::accent())
                    .stroke(egui::Stroke::new(1.5, theme::palette().border))
                    .min_size(egui::vec2(130.0, 36.0));
                    let resp = ui.add_enabled(enabled, save_btn);
                    resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            ui.is_enabled() && enabled,
                            "Ayarları kaydet".to_string(),
                        )
                    });
                    if resp.clicked()
                        && let Some(store) = store
                    {
                        self.issue = store
                            .save_preferences(&self.preferences)
                            .err()
                            .map(|error| error.to_string());
                    }
                });
            });
            if let Some(issue) = &self.issue {
                ui.add_space(8.0);
                ui.label(RichText::new(issue).color(theme::warn()));
            }
        });
    }
}

/// Draw the appearance selector: vector icon plus an accessible label per option.
fn appearance_row(ui: &mut egui::Ui, icons: &icons::IconSet, appearance: &mut Appearance) {
    ui.horizontal(|ui| {
        for option in Appearance::ALL {
            let selected = *appearance == option;
            let tint = if selected {
                theme::accent()
            } else {
                theme::muted()
            };
            let label = ui
                .horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::Vec2::splat(16.0), egui::Sense::hover());
                    icons
                        .appearance_icon(option)
                        .paint(ui.painter(), rect, tint);
                    ui.selectable_label(selected, option.title())
                })
                .inner;
            let name = format!("Görünüm: {}", option.title());
            label.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Button,
                    ui.is_enabled(),
                    selected,
                    name.clone(),
                )
            });
            if label.clicked() {
                *appearance = option;
            }
        }
    });
}

/// Draw one accessible numeric setting row with a visible label and range.
fn numeric_row<Num: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    enabled: bool,
    name: &str,
    value: &mut Num,
    range: RangeInclusive<i64>,
) {
    ui.label(name);
    let response = ui.add_enabled(enabled, egui::DragValue::new(value).range(range));
    let name = name.to_owned();
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(name));
}
