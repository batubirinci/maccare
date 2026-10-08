use std::{
    sync::mpsc::{self, Receiver},
    time::Duration,
};

use sysinfo::{Disks, MINIMUM_CPU_UPDATE_INTERVAL, System};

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

#[derive(Default)]
pub struct SystemMetricsProvider;

impl MetricsProvider for SystemMetricsProvider {
    fn refresh(&mut self) -> Metrics {
        let mut system = System::new();
        system.refresh_cpu_all();
        std::thread::sleep(MINIMUM_CPU_UPDATE_INTERVAL.max(Duration::from_millis(200)));
        system.refresh_cpu_all();
        system.refresh_memory();
        let disks = Disks::new_with_refreshed_list();
        let (disk_total, disk_available) =
            disks
                .list()
                .iter()
                .fold((0u64, 0u64), |(total, available), disk| {
                    (
                        total.saturating_add(disk.total_space()),
                        available.saturating_add(disk.available_space()),
                    )
                });
        Metrics {
            cpu_percent: Some(system.global_cpu_usage()),
            memory_total: Some(system.total_memory()),
            memory_available: Some(system.available_memory()),
            disk_total: (disk_total > 0).then_some(disk_total),
            disk_available: (disk_total > 0).then_some(disk_available),
        }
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
