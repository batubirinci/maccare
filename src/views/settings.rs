use eframe::egui;

use crate::persistence::{LocalStore, Preferences};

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

    pub fn show(&mut self, ui: &mut egui::Ui, store: &LocalStore) {
        ui.horizontal(|ui| {
            ui.label("Hızlı Temizlik yaşı (gün)");
            ui.add(
                egui::DragValue::new(&mut self.preferences.quick_clean_age_days).range(1..=3650),
            );
        });
        ui.horizontal(|ui| {
            ui.label("Büyük dosya eşiği (bayt)");
            ui.add(
                egui::DragValue::new(&mut self.preferences.clutter_minimum_bytes)
                    .range(1..=10 * 1024 * 1024 * 1024u64),
            );
        });
        ui.horizontal(|ui| {
            ui.label("Eski dosya eşiği (gün)");
            ui.add(
                egui::DragValue::new(&mut self.preferences.clutter_minimum_age_days)
                    .range(1..=3650),
            );
        });
        ui.checkbox(
            &mut self.preferences.keep_local_statistics,
            "Yerel istatistikleri sakla",
        );
        if ui.button("Ayarları kaydet").clicked() {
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
