//! Preference read/write commands shared with the Settings screen.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{
    model::DisposalMode,
    persistence::{LocalStore, Preferences},
};

/// camelCase mirror of `Preferences` for the JS frontend.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferencesDto {
    pub quick_clean_age_days: u32,
    pub clutter_minimum_bytes: u64,
    pub clutter_minimum_age_days: u32,
    pub keep_local_statistics: bool,
    pub reduce_motion: bool,
    #[serde(default)]
    pub tray_enabled: bool,
    pub duplicate_minimum_bytes: u64,
    pub large_app_bytes: u64,
    pub disk_warning_percent: u8,
    /// Eski arayüz alanı göndermezse %100.
    #[serde(default = "default_ui_scale")]
    pub ui_scale_percent: u16,
    pub ignore_hidden_files: bool,
    pub protected_cookie_domains: Vec<String>,
    /// Kalıcı hariç tutulan yollar (eski arayüz göndermezse boş).
    #[serde(default)]
    pub excluded_paths: Vec<String>,
    pub appearance: String,
    /// Eski arayüz alanı göndermezse `Trash`.
    #[serde(default)]
    pub default_disposal: DisposalMode,
    /// Kayıtlı dosya bozuk ya da aralık dışıysa nedeni (yalnız okuma; kaydederken yok sayılır).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<String>,
}

fn default_ui_scale() -> u16 {
    100
}

impl From<&Preferences> for PreferencesDto {
    fn from(value: &Preferences) -> Self {
        Self {
            quick_clean_age_days: value.quick_clean_age_days,
            clutter_minimum_bytes: value.clutter_minimum_bytes,
            clutter_minimum_age_days: value.clutter_minimum_age_days,
            keep_local_statistics: value.keep_local_statistics,
            reduce_motion: value.reduce_motion,
            tray_enabled: value.tray_enabled,
            duplicate_minimum_bytes: value.duplicate_minimum_bytes,
            large_app_bytes: value.large_app_bytes,
            disk_warning_percent: value.disk_warning_percent,
            ui_scale_percent: value.ui_scale_percent,
            ignore_hidden_files: value.ignore_hidden_files,
            protected_cookie_domains: value.protected_cookie_domains.clone(),
            excluded_paths: value.excluded_paths.clone(),
            appearance: value.appearance.title().to_string(),
            default_disposal: value.default_disposal,
            issue: None,
        }
    }
}

fn appearance_from(text: &str) -> crate::theme::Appearance {
    match text {
        "Dark" | "Koyu" => crate::theme::Appearance::Dark,
        "System" | "Sistem" => crate::theme::Appearance::System,
        _ => crate::theme::Appearance::Light,
    }
}

fn to_preferences(dto: &PreferencesDto) -> Preferences {
    Preferences {
        quick_clean_age_days: dto.quick_clean_age_days,
        clutter_minimum_bytes: dto.clutter_minimum_bytes,
        clutter_minimum_age_days: dto.clutter_minimum_age_days,
        keep_local_statistics: dto.keep_local_statistics,
        duplicate_minimum_bytes: dto.duplicate_minimum_bytes,
        large_app_bytes: dto.large_app_bytes,
        disk_warning_percent: dto.disk_warning_percent,
        ui_scale_percent: dto.ui_scale_percent,
        ignore_hidden_files: dto.ignore_hidden_files,
        protected_cookie_domains: dto
            .protected_cookie_domains
            .iter()
            .map(|domain| domain.trim().to_string())
            .filter(|domain| !domain.is_empty())
            .collect(),
        excluded_paths: dto.excluded_paths.clone(),
        appearance: appearance_from(&dto.appearance),
        reduce_motion: dto.reduce_motion,
        tray_enabled: dto.tray_enabled,
        default_disposal: dto.default_disposal,
    }
}

pub(crate) fn get_preferences_at(home: &Path) -> std::io::Result<PreferencesDto> {
    let store = LocalStore::for_home(home)?;
    let loaded = store.load_preferences();
    let mut dto = PreferencesDto::from(&loaded.value);
    dto.issue = loaded.issue;
    Ok(dto)
}

pub(crate) fn save_preferences_at(home: &Path, dto: &PreferencesDto) -> std::io::Result<()> {
    let preferences = to_preferences(dto);
    preferences.validate()?;
    let store = LocalStore::for_home(home)?;
    store.save_preferences(&preferences)
}

pub(crate) fn add_excluded_path_at(home: &Path, raw: &str) -> std::io::Result<PreferencesDto> {
    let normalized = crate::persistence::validate_excluded_path(raw)
        .map_err(|msg| std::io::Error::new(std::io::ErrorKind::InvalidInput, msg))?;
    let store = LocalStore::for_home(home)?;
    let prefs = store.edit_exclusions(|paths| {
        if !paths
            .iter()
            .any(|entry| entry.eq_ignore_ascii_case(&normalized))
        {
            paths.push(normalized);
        }
    })?;
    Ok(PreferencesDto::from(&prefs))
}

pub(crate) fn remove_excluded_path_at(home: &Path, raw: &str) -> std::io::Result<PreferencesDto> {
    let needle = crate::persistence::validate_excluded_path(raw)
        .map_err(|msg| std::io::Error::new(std::io::ErrorKind::InvalidInput, msg))?;
    let store = LocalStore::for_home(home)?;
    let prefs = store.edit_exclusions(|paths| {
        paths.retain(|entry| {
            !crate::persistence::validate_excluded_path(entry)
                .is_ok_and(|p| p.eq_ignore_ascii_case(&needle))
        });
    })?;
    Ok(PreferencesDto::from(&prefs))
}

#[tauri::command(async)]
pub fn get_preferences() -> Result<PreferencesDto, String> {
    let home = super::get_verified_home()?;
    get_preferences_at(&home).map_err(|error| super::describe_error(&error))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveResultDto {
    pub ok: bool,
}

#[tauri::command(async)]
pub fn save_preferences(preferences: PreferencesDto) -> Result<SaveResultDto, String> {
    let home = super::get_verified_home()?;
    save_preferences_at(&home, &preferences)
        .map(|_| SaveResultDto { ok: true })
        .map_err(|error| super::describe_error(&error))
}

#[tauri::command(async)]
pub fn add_excluded_path(path: String) -> Result<PreferencesDto, String> {
    let home = super::get_verified_home()?;
    add_excluded_path_at(&home, &path).map_err(|error| super::describe_error(&error))
}

#[tauri::command(async)]
pub fn remove_excluded_path(path: String) -> Result<PreferencesDto, String> {
    let home = super::get_verified_home()?;
    remove_excluded_path_at(&home, &path).map_err(|error| super::describe_error(&error))
}
