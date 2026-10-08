use eframe::egui;

use crate::persistence::{LocalStore, Statistics};

#[derive(Default)]
pub struct StatisticsView {
    pub statistics: Statistics,
    pub issue: Option<String>,
}

impl StatisticsView {
    pub fn show(&mut self, ui: &mut egui::Ui, store: Option<&LocalStore>) {
        if ui
            .add_enabled(
                store.is_some(),
                egui::Button::new("Yerel istatistikleri yenile"),
            )
            .clicked()
            && let Some(store) = store
        {
            let loaded = store.load_statistics();
            self.statistics = loaded.value;
            self.issue = loaded.issue;
        }
        if store.is_none() {
            ui.label("Yerel kayıt kapalı; istatistikler kullanılamıyor.");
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
                "{} · {} bayt · {}",
                entry.kind.title(),
                entry.logical_bytes,
                format_local_timestamp(entry.at_unix_seconds)
            ));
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
