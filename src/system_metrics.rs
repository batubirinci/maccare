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

/// Battery health summary; missing fields render as "Desteklenmiyor".
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BatteryInfo {
    pub level_percent: Option<u8>,
    pub cycle_count: Option<u32>,
    pub health_percent: Option<u8>,
    pub temperature_c: Option<f32>,
}

/// Parse the XML plist emitted by `ioreg -r -c AppleSmartBattery -a`.
/// Returns `None` when the document is unreadable or carries no battery keys.
pub fn parse_battery_plist(xml: &str) -> Option<BatteryInfo> {
    let value = plist::Value::from_reader_xml(xml.as_bytes()).ok()?;
    // `ioreg -a` bazen kökü <array> olarak döndürür; ilk sözlüğü al.
    let dict = match value.as_dictionary() {
        Some(dict) => dict,
        None => value.as_array()?.first()?.as_dictionary()?,
    };
    let integer =
        |key: &str| -> Option<i64> { dict.get(key).and_then(plist::Value::as_signed_integer) };
    let cycle_count = integer("CycleCount").and_then(|v| u32::try_from(v).ok());
    // Bazı donanımlarda MaxCapacity yüzde (100) gelir; mutlak değer AppleRaw'da.
    // Sağlık önce AppleRawMax/Design ile; o yoksa MaxCapacity yalnız mutlak
    // ölçekte (>200 mAh) anlamlı olduğunda kullanılır.
    let health_percent = match integer("DesignCapacity").filter(|design| *design > 0) {
        Some(design) => integer("AppleRawMaxCapacity")
            .or_else(|| integer("MaxCapacity").filter(|max| *max > 200))
            .and_then(|max| u8::try_from(max * 100 / design).ok()),
        None => None,
    };
    let level_percent = match (
        integer("AppleRawCurrentCapacity"),
        integer("AppleRawMaxCapacity"),
    ) {
        (Some(current), Some(max)) if max > 0 => u8::try_from(current * 100 / max).ok(),
        _ => None,
    };
    // AppleSmartBattery reports tenths of Kelvin (e.g. 3030 ≈ 29.85 °C).
    let temperature_c =
        integer("Temperature").map(|kelvin_tenths| kelvin_tenths as f32 / 10.0 - 273.15);
    let battery = BatteryInfo {
        level_percent,
        cycle_count,
        health_percent,
        temperature_c,
    };
    (battery != BatteryInfo::default()).then_some(battery)
}

/// Read the live battery via `ioreg`; `None` when unsupported or unavailable.
pub fn read_battery() -> Option<BatteryInfo> {
    let output = std::process::Command::new("ioreg")
        .args(["-r", "-c", "AppleSmartBattery", "-a"])
        .output()
        .ok()?;
    parse_battery_plist(String::from_utf8_lossy(&output.stdout).as_ref())
}

/// Static machine description from sysctl.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SystemInfo {
    pub model: Option<String>,
    pub processor: Option<String>,
    pub memory_bytes: Option<u64>,
}

pub fn read_system_info() -> SystemInfo {
    SystemInfo {
        model: sysctl_string("hw.model"),
        processor: sysctl_string("machdep.cpu.brand_string")
            .or_else(|| sysctl_string("hw.perflevel0.description")),
        memory_bytes: sysctl_integer("hw.memsize"),
    }
}

fn sysctl_string(name: &str) -> Option<String> {
    let name = std::ffi::CString::new(name).ok()?;
    unsafe {
        let mut size: libc::size_t = 0;
        if libc::sysctlbyname(
            name.as_ptr(),
            std::ptr::null_mut(),
            &mut size,
            std::ptr::null_mut(),
            0,
        ) != 0
            || size == 0
        {
            return None;
        }
        let mut buffer = vec![0_u8; size];
        if libc::sysctlbyname(
            name.as_ptr(),
            buffer.as_mut_ptr().cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        ) != 0
        {
            return None;
        }
        std::ffi::CStr::from_bytes_until_nul(&buffer)
            .ok()
            .map(|value| value.to_string_lossy().into_owned())
    }
}

fn sysctl_integer(name: &str) -> Option<u64> {
    let name = std::ffi::CString::new(name).ok()?;
    unsafe {
        let mut value: u64 = 0;
        let mut size = std::mem::size_of::<u64>();
        if libc::sysctlbyname(
            name.as_ptr(),
            (&mut value as *mut u64).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        ) != 0
        {
            return None;
        }
        Some(value)
    }
}

/// Passive, scan-free maintenance recommendations (CCleaner-style cards).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Recommendation {
    CleanClutter,
}

/// Returns a recommendation when disk usage crosses the fixed 85% threshold.
pub fn recommendation_for_disk(used_percent: u8) -> Option<Recommendation> {
    (used_percent >= 85).then_some(Recommendation::CleanClutter)
}

/// Percentage of disk space used; `None` when totals are unknown.
pub fn disk_used_percent(total: Option<u64>, available: Option<u64>) -> Option<u8> {
    match (total, available) {
        (Some(total), Some(available)) if total > 0 && available <= total => {
            Some(((total - available) * 100 / total) as u8)
        }
        _ => None,
    }
}
