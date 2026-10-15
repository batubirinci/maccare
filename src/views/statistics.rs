use eframe::egui::{self, RichText};

use crate::model::Destination;
use crate::persistence::{HistoryEntry, LocalStore, Statistics, StatsCategory};
use crate::theme;
use crate::views::common;

/// Fixed equivalence ratios for the "what does this space mean" card.
pub const PHOTO_EQUIVALENCE_BYTES: u64 = 3_500_000;
pub const VIDEO_MINUTE_EQUIVALENCE_BYTES: u64 = 100_000_000;

/// Convert reclaimed bytes into (photos, video minutes) equivalents.
pub fn equivalence(bytes: u64) -> (u64, u64) {
    (
        bytes / PHOTO_EQUIVALENCE_BYTES,
        bytes / VIDEO_MINUTE_EQUIVALENCE_BYTES,
    )
}

/// Aggregate history into (category, total bytes, operation count), largest first.
pub fn category_breakdown(history: &[HistoryEntry]) -> Vec<(StatsCategory, u64, usize)> {
    let mut totals: Vec<(StatsCategory, u64, usize)> = Vec::new();
    for entry in history {
        if let Some(slot) = totals
            .iter_mut()
            .find(|(category, _, _)| *category == entry.category)
        {
            slot.1 = slot.1.saturating_add(entry.logical_bytes);
            slot.2 += 1;
        } else {
            totals.push((entry.category, entry.logical_bytes, 1));
        }
    }
    totals.sort_by_key(|b| std::cmp::Reverse(b.1));
    totals
}

/// True when the entry timestamp falls inside the trailing window of days.
pub fn within_last_days(now_unix: u64, days: u64, entry_unix: u64) -> bool {
    now_unix >= entry_unix && now_unix - entry_unix <= days.saturating_mul(86_400)
}

#[derive(Default)]
pub struct StatisticsView {
    pub statistics: Statistics,
    pub issue: Option<String>,
    /// Whether the KPI cards and breakdown only cover the last 30 days.
    pub last_30_days_only: bool,
}

impl StatisticsView {
    pub fn show(&mut self, ui: &mut egui::Ui, store: Option<&LocalStore>) {
        let is_dark = ui.visuals().dark_mode;
        common::hero_header(
            ui,
            Destination::Statistics,
            Destination::Statistics.title(),
            Destination::Statistics.introduction(),
            is_dark,
        );
        ui.add_space(14.0);

        theme::card_show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Yerel Bakım Geçmişi & Veriler")
                            .strong()
                            .size(15.0),
                    );
                    ui.label(
                        RichText::new("Cihazınızda onayınızla tamamlanan bakım döngüleri.")
                            .size(12.0)
                            .color(theme::muted()),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let refresh_btn = egui::Button::new(
                        RichText::new("Yerel istatistikleri yenile")
                            .size(13.0)
                            .strong()
                            .color(egui::Color32::WHITE),
                    )
                    .corner_radius(egui::CornerRadius::same(16))
                    .fill(theme::accent())
                    .stroke(egui::Stroke::new(1.5, theme::palette().border))
                    .min_size(egui::vec2(0.0, 34.0));
                    let resp = ui.add_enabled(store.is_some(), refresh_btn);
                    resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            ui.is_enabled() && store.is_some(),
                            "Yerel istatistikleri yenile".to_string(),
                        )
                    });
                    if resp.clicked()
                        && let Some(store) = store
                    {
                        let loaded = store.load_statistics();
                        self.statistics = loaded.value;
                        self.issue = loaded.issue;
                    }
                });
            });
        });

        if store.is_none() {
            ui.add_space(12.0);
            common::info_box(
                ui,
                "Yerel Kayıt Devre Dışı",
                "Yerel kayıt kapalı; istatistikler kullanılamıyor.",
                false,
            );
        }

        ui.add_space(14.0);
        // Time filter chips (CCleaner: ALL TIME / last 30 days).
        ui.horizontal(|ui| {
            for (label, active) in [
                ("Tüm Zamanlar", !self.last_30_days_only),
                ("Son 30 Gün", self.last_30_days_only),
            ] {
                let button =
                    egui::Button::new(RichText::new(label).size(12.0).strong().color(if active {
                        egui::Color32::WHITE
                    } else {
                        theme::text()
                    }))
                    .fill(if active {
                        theme::accent()
                    } else {
                        theme::palette().card
                    })
                    .stroke(egui::Stroke::new(1.5, theme::palette().border))
                    .min_size(egui::vec2(0.0, 28.0));
                let response = ui.add(button);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        ui.is_enabled(),
                        format!("İstatistik aralığı: {label}"),
                    )
                });
                if response.clicked() {
                    self.last_30_days_only = label == "Son 30 Gün";
                }
            }
        });
        ui.add_space(8.0);

        let now_unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_secs())
            .unwrap_or(0);
        let filtered: Vec<&HistoryEntry> = self
            .statistics
            .history
            .iter()
            .filter(|entry| {
                !self.last_30_days_only || within_last_days(now_unix, 30, entry.at_unix_seconds)
            })
            .collect();
        let filtered_bytes: u64 = filtered.iter().map(|entry| entry.logical_bytes).sum();
        let filtered_operations: u64 = filtered.len() as u64;

        let is_compact = ui.available_width() < 560.0;
        let cols = if is_compact { 1 } else { 3 };
        ui.columns(cols, |col_uis| {
            common::kpi_card(
                &mut col_uis[0],
                "KAZANILAN ALAN",
                &crate::charts::format_bytes(filtered_bytes),
                "Geri kazanılan disk alanı",
                egui::Color32::from_rgb(255, 107, 107),
            );
            let col1 = if cols > 1 {
                &mut col_uis[1]
            } else {
                &mut col_uis[0]
            };
            if cols == 1 {
                col1.add_space(8.0);
            }
            common::kpi_card(
                col1,
                "BAŞARILI İŞLEM",
                &format!("{filtered_operations}"),
                "Tamamlanan bakım işlemi",
                egui::Color32::from_rgb(255, 195, 56),
            );
            let col2 = if cols > 1 {
                &mut col_uis[2]
            } else {
                &mut col_uis[0]
            };
            if cols == 1 {
                col2.add_space(8.0);
            }
            common::kpi_card(
                col2,
                "GİZLİLİK DURUMU",
                if store.is_some() {
                    "%100 YEREL"
                } else {
                    "KAPALI"
                },
                "Cihaz dışına veri aktarılmaz",
                egui::Color32::from_rgb(78, 205, 196),
            );
        });

        // Category breakdown card (CCleaner: cleaned clutter/browsers breakdown).
        let breakdown =
            category_breakdown(&filtered.into_iter().cloned().collect::<Vec<HistoryEntry>>());
        if !breakdown.is_empty() {
            ui.add_space(12.0);
            theme::card_show(ui, |ui| {
                ui.label(RichText::new("Kategori Kırılımı").strong().size(15.0));
                ui.add_space(6.0);
                for (category, bytes, count) in breakdown {
                    let response = ui.label(format!(
                        "{} · {} · {} işlem",
                        category.title(),
                        crate::charts::format_bytes(bytes),
                        count
                    ));
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Label,
                            ui.is_enabled(),
                            format!("Kategori: {}", category.title()),
                        )
                    });
                }
            });
        }

        // Equivalence card: what the reclaimed space is worth.
        if filtered_bytes > 0 {
            ui.add_space(12.0);
            let (photos, minutes) = equivalence(filtered_bytes);
            theme::card_show(ui, |ui| {
                ui.label(RichText::new("Bu Alan Ne Demek?").strong().size(15.0));
                ui.add_space(6.0);
                let text = if minutes > 0 {
                    format!(
                        "Kazanılan alan, yaklaşık {photos} fotoğrafa veya {minutes} dakikalık videoya denk."
                    )
                } else {
                    format!("Kazanılan alan, yaklaşık {photos} fotoğrafa denk.")
                };
                let response = ui.label(text);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Label,
                        ui.is_enabled(),
                        "Eşdeğerlik kartı".to_string(),
                    )
                });
            });
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("Başarılı işlem: {}", self.statistics.operations))
                    .size(11.0)
                    .color(theme::muted()),
            );
            ui.add_space(12.0);
            ui.label(
                RichText::new(format!(
                    "Yaklaşık taşınan veri: {} bayt",
                    self.statistics.logical_bytes
                ))
                .size(11.0)
                .color(theme::muted()),
            );
        });

        if let Some(issue) = &self.issue {
            ui.add_space(8.0);
            ui.label(RichText::new(issue).color(theme::warn()));
        }

        ui.add_space(16.0);
        ui.label(RichText::new("Son Temizlik İşlemleri").strong().size(16.0));
        ui.add_space(8.0);
        if self.statistics.history.is_empty() {
            theme::card_show(ui, |ui| {
                ui.label(
                    RichText::new("Henüz bu cihazda kayıtlı bir temizlik işlemi bulunmuyor.")
                        .color(theme::muted()),
                );
            });
        } else {
            egui::ScrollArea::vertical()
                .max_height(280.0)
                .show(ui, |ui| {
                    theme::card_show(ui, |ui| {
                        for entry in self.statistics.history.iter().rev().take(20) {
                            ui.label(format!(
                                "{} · {} bayt · {}",
                                entry.kind.title(),
                                entry.logical_bytes,
                                format_local_timestamp(entry.at_unix_seconds)
                            ));
                            ui.add_space(4.0);
                        }
                    });
                });
        }
    }
}

/// Render one Unix timestamp as a readable local date and time.
pub fn format_local_timestamp(unix_seconds: u64) -> String {
    let seconds = i64::try_from(unix_seconds).unwrap_or(i64::MAX);
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: `tm` is writable storage with the documented layout; `localtime_r`
    // fills it from the seconds value and does not retain the pointer.
    let result = unsafe { libc::localtime_r(&seconds, &mut tm) };
    if result.is_null() {
        return format!("{unix_seconds} sn (yerel saat çözülemedi)");
    }
    format_calendar_fields(
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
    )
}

fn format_calendar_fields(year: i32, month: i32, day: i32, hour: i32, minute: i32) -> String {
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}")
}

#[cfg(test)]
mod tests {
    use super::{format_calendar_fields, format_local_timestamp};

    #[test]
    fn calendar_fields_render_as_a_readable_local_time() {
        assert_eq!(format_calendar_fields(2026, 3, 7, 5, 4), "2026-03-07 05:04");
        assert_eq!(
            format_calendar_fields(999, 12, 31, 23, 59),
            "0999-12-31 23:59"
        );
    }

    #[test]
    fn local_timestamp_keeps_a_stable_readable_shape() {
        let rendered = format_local_timestamp(0);
        assert_eq!(rendered.chars().count(), 16, "rendered: {rendered}");
        let characters = rendered.chars().collect::<Vec<_>>();
        assert_eq!(characters[4], '-');
        assert_eq!(characters[7], '-');
        assert_eq!(characters[10], ' ');
        assert_eq!(characters[13], ':');
        assert!(characters.iter().enumerate().all(|(index, character)| {
            matches!(index, 4 | 7 | 10 | 13) || character.is_ascii_digit()
        }));
    }
}
