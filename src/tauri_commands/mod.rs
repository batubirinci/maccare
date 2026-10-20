//! Tauri IPC command layer. Every command is a thin wrapper over the same
//! engines the egui views used; the `_at` internals take an explicit home
//! path so tests can run against temporary directories. Destructive commands
//! always revalidate through the existing verified Trash-move pipeline.

pub mod apps;
pub mod browser;
pub mod disk_map;
pub mod folders;
pub mod helper;
pub mod prefs;
pub mod quick;
pub mod system;

use std::path::{Path, PathBuf};

use crate::model::DisposalMode;

pub(crate) fn get_verified_home() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| "HOME çevresel değişkeni bulunamadı veya mutlak bir yol değil".to_string())
}

/// Record successful sizes locally; a recording failure must stay visible in
/// the report instead of being swallowed. The cleaning itself already
/// happened, so the error is surfaced as a report issue, not an Err.
pub(crate) fn record_stats_or_issue(
    home: &Path,
    kind: crate::persistence::OperationKind,
    category: crate::persistence::StatsCategory,
    disposal: DisposalMode,
    sizes: &[u64],
    issues: &mut Vec<String>,
) {
    if sizes.is_empty() {
        return;
    }
    let record = crate::persistence::LocalStore::for_home(home)
        .and_then(|store| store.record_disposed_batch(kind, category, disposal, sizes));
    if let Err(error) = record {
        issues.push(format!("İstatistik kaydı yapılamadı: {error}"));
    }
}

/// Komut biçim göndermezse Ayarlar'daki varsayılan; okunamazsa `Trash`.
/// `LocalStore::for_home` tercih klasörünü (`~/Library/Application
/// Support/MacCare`) yoksa oluşturabilir; biçim açıkça gelirse diske bakılmaz.
pub(crate) fn resolve_mode(home: &Path, mode: Option<DisposalMode>) -> DisposalMode {
    mode.unwrap_or_else(|| {
        crate::persistence::LocalStore::for_home(home)
            .map(|store| store.load_preferences().value.default_disposal)
            .unwrap_or_default()
    })
}

/// Fresh state handle for scan → review → clean flows.
pub(crate) fn next_state_id() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
