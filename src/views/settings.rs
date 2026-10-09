use std::ops::RangeInclusive;

use eframe::egui;

use crate::icons;
use crate::persistence::{LocalStore, Preferences};
use crate::theme::{self, Appearance};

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
        let enabled = store.is_some();
        appearance_row(ui, icons, &mut self.preferences.appearance);
        ui.add_space(8.0);
        numeric_row(
            ui,
            enabled,
            "Hızlı Temizlik yaşı (gün)",
            &mut self.preferences.quick_clean_age_days,
            1..=3650,
        );
        numeric_row(
            ui,
            enabled,
            "Büyük dosya eşiği (bayt)",
            &mut self.preferences.clutter_minimum_bytes,
            1..=10 * 1024 * 1024 * 1024,
        );
        numeric_row(
            ui,
            enabled,
            "Eski dosya eşiği (gün)",
            &mut self.preferences.clutter_minimum_age_days,
            1..=3650,
        );
        ui.add_enabled(
            enabled,
            egui::Checkbox::new(
                &mut self.preferences.keep_local_statistics,
                "Yerel istatistikleri sakla",
            ),
        );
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
        if ui
            .add_enabled(enabled, egui::Button::new("Ayarları kaydet"))
            .clicked()
            && let Some(store) = store
        {
            self.issue = store
                .save_preferences(&self.preferences)
                .err()
                .map(|error| error.to_string());
        }
        if let Some(issue) = &self.issue {
            ui.label(issue);
        }
    }
}

/// Draw the appearance selector: vector icon plus an accessible label per option.
fn appearance_row(ui: &mut egui::Ui, icons: &icons::IconSet, appearance: &mut Appearance) {
    ui.label("Görünüm");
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
