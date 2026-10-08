use eframe::egui;

use crate::persistence::{LocalStore, Statistics};

#[derive(Default)]
pub struct StatisticsView {
    pub statistics: Statistics,
    pub issue: Option<String>,
}

impl StatisticsView {
    pub fn show(&mut self, ui: &mut egui::Ui, store: &LocalStore) {
        if ui.button("Yerel istatistikleri yenile").clicked() {
            let loaded = store.load_statistics();
            self.statistics = loaded.value;
            self.issue = loaded.issue;
        }
        ui.label(format!("Başarılı işlem: {}", self.statistics.operations));
        ui.label(format!(
            "Yaklaşık taşınan veri: {} bayt",
            self.statistics.logical_bytes
        ));
        if let Some(issue) = &self.issue {
            ui.label(issue);
        }
        for entry in self.statistics.history.iter().rev().take(20) {
            ui.label(format!(
                "{:?} · {} bayt · {}",
                entry.kind, entry.logical_bytes, entry.at_unix_seconds
            ));
        }
    }
}
