//! Read-only system commands: startup inventory, Trash size, Finder reveal,
//! battery health and machine description.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::startup::Launchctl;
use crate::{scanner, startup, system_metrics};

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StartupItemDto {
    pub label: String,
    pub path: String,
    pub kind: String,
    pub run_at_load: bool,
    pub keep_alive: bool,
    pub toggleable: bool,
    pub enabled: bool,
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

// Geçersiz kılma bilgisi olmadan (yalnız plist anahtarı); testler çağırır, uygulama `_with` kullanır.
#[allow(dead_code)]
pub(crate) fn scan_startup_at(
    home: &Path,
    disabled: &std::collections::HashSet<String>,
) -> StartupScanDto {
    scan_startup_with(home, disabled, &Default::default())
}

/// `disabled` / `enabled_overrides`: the `launchctl print-disabled` labels marked `disabled` and
/// `enabled`. A label with no override follows its plist's `Disabled` key.
pub(crate) fn scan_startup_with(
    home: &Path,
    disabled: &std::collections::HashSet<String>,
    enabled_overrides: &std::collections::HashSet<String>,
) -> StartupScanDto {
    let inventory = startup::scan_standard(home);
    StartupScanDto {
        items: inventory
            .entries
            .iter()
            .map(|entry| StartupItemDto {
                label: entry.label.clone(),
                path: entry.source.display().to_string(),
                kind: entry.category.clone(),
                run_at_load: entry.run_at_load,
                keep_alive: entry.keep_alive,
                toggleable: startup::can_toggle(&inventory, entry),
                enabled: entry.effective_enabled(disabled, enabled_overrides),
            })
            .collect(),
        issues: inventory.issues,
    }
}

pub(crate) fn trash_size_at(home: &Path) -> std::io::Result<TrashSizeDto> {
    scanner::trash_probe::trash_bytes(home).map(|bytes| TrashSizeDto { bytes })
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct EmptyTrashDto {
    pub removed_count: usize,
    pub freed_bytes: u64,
    pub issues: Vec<String>,
    /// Dosya hatası olmayan bildirimler (ör. istatistik kaydedilemedi). `issues` yalnız dosya
    /// hatalarıdır: arayüz bunları "N öğe taşınamadı" diye sayar.
    #[serde(default)]
    pub notes: Vec<String>,
}

/// `~/.Trash` içindeki her girdiyi siler; klasörün kendisi kalır. İçeriği
/// okumak Tam Disk Erişimi ister: kapı boyut ölçümüyle aynı `open_trash`.
/// Sembolik bağlantı izlenmez (yalnız bağlantı silinir). Bir girdi
/// başarısız olursa diğerleri sürer. İstatistiğe yazılmaz (öğeler Çöp'e
/// taşınırken zaten sayıldı).
pub(crate) fn empty_trash_at(home: &Path, secure: bool) -> std::io::Result<EmptyTrashDto> {
    let home_dir = scanner::open_verified_home(home)?;
    let (trash, before) = match scanner::trash_probe::open_trash(&home_dir) {
        Ok(opened) => opened,
        // Boşaltılacak bir şey yok.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(EmptyTrashDto::default());
        }
        Err(error) => return Err(error),
    };
    let device = cap_std::fs::MetadataExt::dev(&before);
    let names = trash
        .entries()?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<std::io::Result<Vec<_>>>()?;
    let mut dto = EmptyTrashDto::default();
    for name in names {
        // Çöp içeriği kullanıcı seçimi değil, "hepsini boşalt": doğrulama
        // silmeden hemen önceki taze lstat'tır; ön tarama yapılır ve sahibi olduğumuz salt
        // okunur alt klasörlerin yazma biti açılır (Go modül önbelleği).
        match crate::eraser::erase_repairing(&trash, &name, device, secure, |parent, name| {
            parent.symlink_metadata(name)
        }) {
            Ok(bytes) => {
                dto.removed_count += 1;
                dto.freed_bytes = dto.freed_bytes.saturating_add(bytes);
            }
            Err(error) => dto.issues.push(format!(
                "{}: {}",
                name.to_string_lossy(),
                super::describe_error(&error)
            )),
        }
    }
    // Çöp'ün boşaltılması yer açar: geri açılan alan olarak kaydedilir. Çöp'e taşınan bayt
    // taşınırken ayrıca sayıldığından toplamlar ayrı tutulur (çift sayım yok).
    if dto.freed_bytes > 0 {
        let mode = if secure {
            crate::model::DisposalMode::SecureDelete
        } else {
            crate::model::DisposalMode::Delete
        };
        super::record_stats_or_issue(
            home,
            crate::persistence::OperationKind::TrashEmptied,
            crate::persistence::StatsCategory::Other,
            mode,
            &[dto.freed_bytes],
            &mut dto.notes,
        );
    }
    Ok(dto)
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

fn current_uid() -> u32 {
    // SAFETY: getuid has no preconditions and cannot fail.
    unsafe { libc::getuid() }
}

/// `(disabled, enabled overrides)` from `launchctl print-disabled gui/<uid>`.
fn launchctl_overrides(
    issues: &mut Vec<String>,
) -> (
    std::collections::HashSet<String>,
    std::collections::HashSet<String>,
) {
    let target = format!("gui/{}", current_uid());
    match startup::SystemLaunchctl.run(&["print-disabled", &target]) {
        Ok(output) => (
            startup::parse_disabled(&output),
            startup::parse_enabled_overrides(&output),
        ),
        Err(error) => {
            issues.push(format!(
                "Açık/kapalı durumu okunamadı: {}",
                super::describe_error(&error)
            ));
            Default::default()
        }
    }
}

#[tauri::command(async)]
pub fn scan_startup() -> StartupScanDto {
    let home = super::get_verified_home().unwrap_or_default();
    let mut issues = Vec::new();
    let (disabled, enabled_overrides) = launchctl_overrides(&mut issues);
    let mut result = scan_startup_with(&home, &disabled, &enabled_overrides);
    result.issues.extend(issues);
    result
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StartupToggleDto {
    pub label: String,
    pub enabled: bool,
}

#[tauri::command(async)]
pub fn set_startup_item_enabled(label: String, enabled: bool) -> Result<StartupToggleDto, String> {
    let home = super::get_verified_home()?;
    let inventory = startup::scan_standard(&home);
    startup::set_agent_enabled(
        &inventory,
        current_uid(),
        &label,
        enabled,
        &mut startup::SystemLaunchctl,
    )
    .map_err(|error| super::describe_error(&error))?;
    Ok(StartupToggleDto { label, enabled })
}

#[tauri::command]
pub fn get_trash_size() -> Result<TrashSizeDto, String> {
    let home = super::get_verified_home()?;
    trash_size_at(&home).map_err(|error| super::describe_error(&error))
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessDto {
    pub granted: bool,
}

/// İzin penceresinin (spec K9) yoklaması: `~/.Trash` açılabiliyor mu?
/// Salt okunur: içerik listelenmez, hiçbir şey taşınmaz ya da silinmez.
/// Çöp yoksa ya da sorun izinle ilgili değilse kapı yok sayılır (`true`).
pub(crate) fn full_disk_access_at(home: &Path) -> std::io::Result<bool> {
    let home_dir = scanner::open_verified_home(home)?;
    Ok(match scanner::trash_probe::open_trash(&home_dir) {
        Ok(_) => true,
        Err(error) => error.kind() != std::io::ErrorKind::PermissionDenied,
    })
}

#[tauri::command(async)]
pub fn check_full_disk_access() -> Result<AccessDto, String> {
    let home = super::get_verified_home()?;
    full_disk_access_at(&home)
        .map(|granted| AccessDto { granted })
        .map_err(|error| super::describe_error(&error))
}

/// Çöp'ü boşalt: `secure` yalnız güvenli silme seçildiğinde true.
#[tauri::command(async)]
pub fn empty_trash(secure: bool) -> Result<EmptyTrashDto, String> {
    let home = super::get_verified_home()?;
    empty_trash_at(&home, secure).map_err(|error| super::describe_error(&error))
}

/// Open a fixed System Settings privacy pane. Only whitelisted panes; the
/// argument never reaches the shell.
#[tauri::command]
pub fn open_system_settings(pane: String) -> Result<FinderOpenDto, String> {
    let url = match pane.as_str() {
        "fullDiskAccess" => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"
        }
        "loginItems" => "x-apple.systempreferences:com.apple.LoginItems-Settings.extension",
        _ => return Err("bilinmeyen ayar bölmesi".to_string()),
    };
    let ok = std::process::Command::new("/usr/bin/open")
        .arg(url)
        .status()
        .is_ok_and(|status| status.success());
    Ok(FinderOpenDto { ok })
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
