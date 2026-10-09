use std::{
    sync::mpsc::{self, Receiver},
    time::Duration,
};

use eframe::egui;

use crate::system_metrics::{self, Metrics, MetricsProvider, SystemMetricsProvider};
use crate::{charts, motion, theme};

#[derive(Default)]
pub struct SystemMonitorView {
    pub metrics: Option<Metrics>,
    receiver: Option<Receiver<Metrics>>,
}

impl SystemMonitorView {
    /// Begin a deterministic injected refresh on a worker.
    pub fn refresh_with(&mut self, provider: impl MetricsProvider) {
        if self.receiver.is_none() {
            self.metrics = None;
            self.receiver = Some(system_metrics::spawn_refresh(provider));
        }
    }

    pub fn poll(&mut self) {
        if let Some(receiver) = &self.receiver {
            match receiver.try_recv() {
                Ok(metrics) => {
                    self.metrics = Some(metrics);
                    self.receiver = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.receiver = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.poll();
        if ui.button("Sistem bilgilerini yenile").clicked() {
            self.refresh_with(SystemMetricsProvider::default());
        }
        if self.receiver.is_some() {
            ui.horizontal(|ui| {
                motion::spinner(ui, 16.0, theme::accent());
                ui.label("İkinci CPU örneği alınıyor…");
            });
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if let Some(metrics) = &self.metrics {
            let memory_fraction = fraction(metrics.memory_available, metrics.memory_total);
            let disk_fraction = fraction(metrics.disk_available, metrics.disk_total);

            let cpu_val = metrics.cpu_percent.unwrap_or(f32::NAN);
            let memory_val = memory_fraction.map_or(f32::NAN, |f| f * 100.0);
            let disk_val = disk_fraction.map_or(f32::NAN, |f| f * 100.0);

            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(80.0, 60.0), egui::Sense::hover());
                charts::metric_gauge(ui, rect, "CPU", cpu_val, theme::accent());
                ui.label(format!(
                    "CPU: {}",
                    metrics
                        .cpu_percent
                        .map_or("Desteklenmiyor".to_owned(), |value| format!("{value:.1}%"))
                ));
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(80.0, 60.0), egui::Sense::hover());
                charts::metric_gauge(ui, rect, "Bellek", memory_val, theme::accent());
                ui.label(format!(
                    "Bellek: {}",
                    format_space(metrics.memory_available, metrics.memory_total)
                ));
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(80.0, 60.0), egui::Sense::hover());
                charts::metric_gauge(ui, rect, "Disk", disk_val, theme::accent());
                ui.label(format!(
                    "Disk: {}",
                    format_space(metrics.disk_available, metrics.disk_total)
                ));
            });

            if let (Some(available), Some(total)) = (metrics.disk_available, metrics.disk_total)
                && total > 0
            {
                ui.add_space(16.0);
                let used = total.saturating_sub(available);
                let ring_size = if ui.available_width() < 560.0 {
                    120.0
                } else {
                    150.0
                };
                let (ring_rect, ring_resp) =
                    ui.allocate_exact_size(egui::vec2(ring_size, ring_size), egui::Sense::hover());
                ring_resp.on_hover_text(format!(
                    "Kullanılan disk alanı: {} / {}",
                    crate::charts::format_bytes(used),
                    crate::charts::format_bytes(total)
                ));
                charts::storage_ring(ui, ring_rect, used, total, 0);
            }
        }
    }
}

/// Used fraction of a total, or `None` when the machine does not report values.
fn fraction(available: Option<u64>, total: Option<u64>) -> Option<f32> {
    match (available, total) {
        (Some(available), Some(total)) if total > 0 => {
            Some(1.0 - (available as f64 / total as f64) as f32)
        }
        _ => None,
    }
}

fn format_space(available: Option<u64>, total: Option<u64>) -> String {
    match (available, total) {
        (Some(available), Some(total)) => format!("{} / {} bayt kullanılabilir", available, total),
        _ => "Desteklenmiyor".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::SystemMonitorView;
    use crate::system_metrics::{Metrics, MetricsProvider};

    struct SlowFake;

    impl MetricsProvider for SlowFake {
        fn refresh(&mut self) -> Metrics {
            std::thread::sleep(std::time::Duration::from_millis(20));
            Metrics {
                cpu_percent: Some(21.5),
                ..Metrics::default()
            }
        }
    }

    #[test]
    fn metrics_result_reaches_the_view_without_user_input() {
        let mut view = SystemMonitorView::default();
        view.refresh_with(SlowFake);
        assert!(view.metrics.is_none());
        for _ in 0..400 {
            view.poll();
            if view.metrics.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(
            view.metrics
                .as_ref()
                .and_then(|metrics| metrics.cpu_percent),
            Some(21.5)
        );
    }
}
