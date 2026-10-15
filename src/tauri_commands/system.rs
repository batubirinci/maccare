//! Read-only system commands: startup inventory, Trash size, Finder reveal,
//! battery health and machine description.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{scanner, startup, system_metrics};

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StartupItemDto {
    pub label: String,
    pub path: String,
    pub kind: String,
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StartupScanDto {
    pub items: Vec<StartupItemDto>,
    pub issues: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TrashSizeDto {
    pub bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FinderOpenDto {
    pub ok: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BatteryDto {
    pub level_percent: Option<u8>,
    pub cycle_count: Option<u32>,
    pub health_percent: Option<u8>,
    pub temperature_c: Option<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfoDto {
    pub model: Option<String>,
    pub processor: Option<String>,
    pub memory_bytes: Option<u64>,
}

pub(crate) fn scan_startup_at(home: &Path) -> StartupScanDto {
    let inventory = startup::scan_standard(home);
    StartupScanDto {
        items: inventory
            .entries
            .iter()
            .map(|entry| StartupItemDto {
                label: entry.label.clone(),
                path: entry.source.display().to_string(),
                kind: entry.category.clone(),
            })
            .collect(),
        issues: inventory.issues,
    }
}

pub(crate) fn trash_size_at(home: &Path) -> std::io::Result<TrashSizeDto> {
    scanner::trash_probe::trash_bytes(home).map(|bytes| TrashSizeDto { bytes })
}

pub(crate) fn open_in_finder_at(path: &str) -> FinderOpenDto {
    // `open`, kabuk üzerinden geçmediği için '~' önekini kendimiz genişletiyoruz.
    let expanded = if let Some(rest) = path.strip_prefix("~/") {
        std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .map(|home| home.join(rest).to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string())
    } else {
        path.to_string()
    };
    FinderOpenDto {
        ok: std::process::Command::new("open")
            .arg("-R")
            .arg(&expanded)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success()),
    }
}

pub(crate) fn battery_dto(info: Option<system_metrics::BatteryInfo>) -> BatteryDto {
    BatteryDto {
        level_percent: info.as_ref().and_then(|value| value.level_percent),
        cycle_count: info.as_ref().and_then(|value| value.cycle_count),
        health_percent: info.as_ref().and_then(|value| value.health_percent),
        temperature_c: info.as_ref().and_then(|value| value.temperature_c),
    }
}

pub(crate) fn system_info_dto(info: system_metrics::SystemInfo) -> SystemInfoDto {
    SystemInfoDto {
        model: info.model,
        processor: info.processor,
        memory_bytes: info.memory_bytes,
    }
}

#[tauri::command]
pub fn scan_startup() -> StartupScanDto {
    let home = super::get_verified_home().unwrap_or_default();
    scan_startup_at(&home)
}

#[tauri::command]
pub fn get_trash_size() -> Result<TrashSizeDto, String> {
    let home = super::get_verified_home()?;
    trash_size_at(&home).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn open_in_finder(path: String) -> FinderOpenDto {
    open_in_finder_at(&path)
}

#[tauri::command]
pub fn get_battery() -> BatteryDto {
    battery_dto(system_metrics::read_battery())
}

#[tauri::command]
pub fn get_system_info() -> SystemInfoDto {
    system_info_dto(system_metrics::read_system_info())
}
