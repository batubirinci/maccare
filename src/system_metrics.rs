use std::{
    sync::mpsc::{self, Receiver},
    time::Duration,
};

use sysinfo::{Disks, IS_SUPPORTED_SYSTEM, MINIMUM_CPU_UPDATE_INTERVAL, System};

/// A point-in-time summary; missing metrics are shown as unsupported.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Metrics {
    pub cpu_percent: Option<f32>,
    pub memory_total: Option<u64>,
    pub memory_available: Option<u64>,
    pub disk_total: Option<u64>,
    pub disk_available: Option<u64>,
}

/// Injectable refresh source for deterministic UI tests.
pub trait MetricsProvider: Send + 'static {
    fn refresh(&mut self) -> Metrics;
}

pub struct SystemMetricsProvider {
    system: System,
    disks: Disks,
}

impl Default for SystemMetricsProvider {
    fn default() -> Self {
        Self {
            system: System::new(),
            disks: Disks::new_with_refreshed_list(),
        }
    }
}

impl MetricsProvider for SystemMetricsProvider {
    fn refresh(&mut self) -> Metrics {
        self.system.refresh_cpu_all();
        std::thread::sleep(MINIMUM_CPU_UPDATE_INTERVAL.max(Duration::from_millis(200)));
        self.system.refresh_cpu_all();
        self.system.refresh_memory();
        self.disks.refresh(true);
        let disks = self
            .disks
            .list()
            .iter()
            .map(|disk| (disk.total_space(), disk.available_space()))
            .collect::<Vec<_>>();
        metrics_from_samples(
            IS_SUPPORTED_SYSTEM && !self.system.cpus().is_empty(),
            self.system.global_cpu_usage(),
            self.system.total_memory(),
            self.system.available_memory(),
            &disks,
        )
    }
}

/// Translate raw provider values into available metrics without inventing zeros.
pub fn metrics_from_samples(
    cpu_available: bool,
    cpu: f32,
    memory_total: u64,
    memory_available: u64,
    disks: &[(u64, u64)],
) -> Metrics {
    let memory_valid = memory_total > 0 && memory_available <= memory_total;
    let (disk_total, disk_available) = disks
        .iter()
        .filter(|(total, available)| *total > 0 && *available <= *total)
        .fold(
            (0u64, 0u64),
            |(total, available), (disk_total, disk_available)| {
                (
                    total.saturating_add(*disk_total),
                    available.saturating_add(*disk_available),
                )
            },
        );
    Metrics {
        cpu_percent: (cpu_available && cpu.is_finite() && (0.0..=100.0).contains(&cpu))
            .then_some(cpu),
        memory_total: memory_valid.then_some(memory_total),
        memory_available: memory_valid.then_some(memory_available),
        disk_total: (disk_total > 0).then_some(disk_total),
        disk_available: (disk_total > 0).then_some(disk_available),
    }
}

/// Start a refresh on a worker so the CPU sample never stalls egui.
pub fn spawn_refresh(mut provider: impl MetricsProvider) -> Receiver<Metrics> {
    let (sender, receiver) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = sender.send(provider.refresh());
    });
    receiver
}
