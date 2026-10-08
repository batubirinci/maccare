use std::{
    sync::mpsc::{self, Receiver},
    time::Duration,
};

use eframe::egui;

use crate::system_metrics::{self, Metrics, MetricsProvider, SystemMetricsProvider};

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
            ui.label("İkinci CPU örneği alınıyor…");
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if let Some(metrics) = &self.metrics {
            ui.label(format!(
                "CPU: {}",
                metrics
                    .cpu_percent
                    .map_or("Desteklenmiyor".to_owned(), |value| format!("{value:.1}%"))
            ));
            ui.label(format!(
                "Bellek: {}",
                format_space(metrics.memory_available, metrics.memory_total)
            ));
            ui.label(format!(
                "Disk: {}",
                format_space(metrics.disk_available, metrics.disk_total)
            ));
        }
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
