//! Browser discovery and confirmed Trash-move commands.

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

use serde::{Deserialize, Serialize};

use crate::{
    cleanup::SystemTrash,
    model::DisposalMode,
    persistence::{OperationKind, StatsCategory},
    scanner::browser::{self, BrowserCategory, BrowserEntry, BrowserKind},
};

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BrowserEntryDto {
    pub browser: String,
    pub profile: String,
    pub category: String,
    pub path: String,
    pub size_bytes: u64,
    pub locked_hint: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BrowserScanDto {
    pub entries: Vec<BrowserEntryDto>,
    pub issues: Vec<String>,
    pub inspected: usize,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserSelectionDto {
    pub browser: String,
    pub profile: String,
    pub category: String,
    pub path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CleanReportDto {
    pub moved_count: usize,
    pub failed_count: usize,
    pub freed_bytes: u64,
    pub issues: Vec<String>,
    /// Dosya hatası olmayan bildirimler (ör. istatistik kaydedilemedi). `issues` yalnız dosya
    /// hatalarıdır: arayüz bunları "N öğe taşınamadı" diye sayar.
    #[serde(default)]
    pub notes: Vec<String>,
}

/// Parola, otomatik doldurma ve kredi kartı kayıtları hiçbir koşulda temizlenmez.
const AUTOFILL_PROTECTED: &str =
    "parola, otomatik doldurma ve kredi kartı kayıtları MacCare tarafından silinmez";

pub(crate) fn browser_kind_title(kind: BrowserKind) -> String {
    match kind {
        BrowserKind::Safari => "Safari",
        BrowserKind::Chrome => "Chrome",
        BrowserKind::Firefox => "Firefox",
        BrowserKind::Arc => "Arc",
        BrowserKind::Brave => "Brave",
        BrowserKind::Edge => "Edge",
        BrowserKind::Vivaldi => "Vivaldi",
    }
    .to_string()
}

pub(crate) fn category_title(category: BrowserCategory) -> String {
    match category {
        BrowserCategory::Cache => "Cache",
        BrowserCategory::History => "History",
        BrowserCategory::Cookies => "Cookies",
        BrowserCategory::Autofill => "Autofill",
    }
    .to_string()
}

fn relative_display(entry: &BrowserEntry) -> String {
    Path::new(entry.root.label())
        .join(&entry.relative_path)
        .to_string_lossy()
        .into_owned()
}

fn absolute_entry(home: &Path, entry: &BrowserEntry) -> PathBuf {
    entry
        .root
        .components()
        .iter()
        .fold(home.to_path_buf(), |path, part| path.join(part))
        .join(&entry.relative_path)
}

/// Inventory browser data files (read-only) and cache them for the clean step.
// Mevcut testlerin çağırdığı iptalsiz yol; uygulama `scan_browser_with` kullanır.
#[allow(dead_code)]
pub(crate) fn scan_browser_at(home: &Path) -> std::io::Result<BrowserScanDto> {
    scan_browser_with(home, &std::sync::atomic::AtomicBool::new(false), |_| {})
}

/// `scan_browser_at` with the cancel flag and the real progress counter. A cancelled scan returns
/// before storing any state, so the earlier results stay usable.
pub(crate) fn scan_browser_with(
    home: &Path,
    cancelled: &std::sync::atomic::AtomicBool,
    progress: impl FnMut(usize),
) -> std::io::Result<BrowserScanDto> {
    let mut result = browser::scan_cancellable(home, SystemTime::now(), cancelled, progress);
    if result.cancelled {
        return Err(super::scan_control::cancelled_error());
    }
    // Parola ve otomatik doldurma dosyaları (Login Data, key4.db, logins.json, Form Values …)
    // ne listelenir, ne toplama katılır, ne de seçilebilir: MacCare bunları silmez.
    let excluded = crate::persistence::LocalStore::exclusion_rules(home);
    if let Some(issue) = excluded.integrity_issue() {
        return Err(std::io::Error::other(issue));
    }
    result.entries.retain(|entry| {
        entry.category != BrowserCategory::Autofill
            && (excluded.is_empty() || !excluded.protects_selection(&absolute_entry(home, entry)))
    });
    let entries = result
        .entries
        .iter()
        .map(|entry| BrowserEntryDto {
            browser: browser_kind_title(entry.browser),
            profile: entry.profile.clone(),
            category: category_title(entry.category),
            path: relative_display(entry),
            size_bytes: entry.size,
            locked_hint: entry.locked_hint,
        })
        .collect();
    store_state(home.to_path_buf(), result.entries);
    Ok(BrowserScanDto {
        entries,
        // Çekirdek ham işletim sistemi hatası taşır: kullanıcıya Türkçe cümleyle gider.
        issues: result
            .issues
            .iter()
            .map(|issue| super::describe_text(issue))
            .collect(),
        inspected: result.inspected,
    })
}

/// Move the explicitly selected browser files to Trash after revalidation.
// Mevcut testlerin çağırdığı Çöp Sepeti yolu; uygulama `_with_mode` kullanır.
#[allow(dead_code)]
pub(crate) fn clean_browser_at(
    home: &Path,
    selection: &[BrowserSelectionDto],
) -> std::io::Result<CleanReportDto> {
    clean_browser_with_mode(home, selection, DisposalMode::Trash)
}

/// Seçili tarayıcı dosyalarını doğrulayıp seçilen biçimle temizler.
pub(crate) fn clean_browser_with_mode(
    home: &Path,
    selection: &[BrowserSelectionDto],
    mode: DisposalMode,
) -> std::io::Result<CleanReportDto> {
    let cached = cached_entries().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "Önce tarayıcı taraması gerekli",
        )
    })?;
    let home_dir = crate::scanner::open_verified_home(home)?;
    if mode == DisposalMode::Trash {
        crate::scanner::trash_probe::check_trash(&home_dir)?;
    }
    let mut trash = SystemTrash::with_mode(mode);
    let mut report = CleanReportDto::default();
    let mut recorded: std::collections::BTreeMap<StatsCategory, Vec<u64>> = Default::default();

    let excluded = crate::persistence::LocalStore::exclusion_rules(home);
    for chosen in selection {
        if chosen.category == category_title(BrowserCategory::Autofill) {
            report.failed_count += 1;
            report
                .issues
                .push(format!("{}: {AUTOFILL_PROTECTED}", chosen.path));
            continue;
        }
        let Some(entry) = cached.iter().find(|entry| {
            browser_kind_title(entry.browser) == chosen.browser
                && entry.profile == chosen.profile
                && category_title(entry.category) == chosen.category
                && relative_display(entry) == chosen.path
        }) else {
            report.failed_count += 1;
            report
                .issues
                .push(format!("Seçim eşleşmedi: {}", chosen.path));
            continue;
        };
        let display = relative_display(entry);
        if !excluded.is_empty() && excluded.protects_selection(&absolute_entry(home, entry)) {
            report.failed_count += 1;
            report.issues.push(super::issue_line(
                Path::new(&display),
                excluded
                    .integrity_issue()
                    .unwrap_or("hariç tutma listesinde, temizlenmedi"),
            ));
            continue;
        }
        match browser::revalidate(home, entry)
            .and_then(|()| trash.move_to_trash_with_hook(&home_dir, &entry.to_candidate(), || {}))
        {
            Ok(()) => {
                report.moved_count += 1;
                report.freed_bytes += entry.size;
                recorded
                    .entry(StatsCategory::Browser)
                    .or_default()
                    .push(entry.size);
            }
            Err(error) => {
                report.failed_count += 1;
                report.issues.push(super::issue_line(
                    Path::new(&display),
                    &super::describe_error(&error),
                ));
            }
        }
    }

    for (category, sizes) in recorded {
        super::record_stats_or_issue(
            home,
            OperationKind::Browser,
            category,
            mode,
            &sizes,
            &mut report.notes,
        );
    }
    Ok(report)
}

static CACHE: Mutex<Option<(PathBuf, Vec<BrowserEntry>)>> = Mutex::new(None);

fn store_state(home: PathBuf, entries: Vec<BrowserEntry>) {
    if let Ok(mut cache) = CACHE.lock() {
        *cache = Some((home, entries));
    }
}

fn cached_entries() -> Option<Vec<BrowserEntry>> {
    CACHE
        .lock()
        .ok()
        .and_then(|cache| cache.clone().map(|(_, entries)| entries))
}

/// FE entry point: scan browsers under the current HOME.
#[tauri::command(async)]
pub fn scan_browser(guide_id: Option<u64>) -> Result<BrowserScanDto, String> {
    let home = super::get_verified_home()?;
    super::scan_control::run_scoped(guide_id, |cancelled, progress| {
        scan_browser_with(&home, cancelled, progress)
    })
}

/// FE entry point: move the confirmed browser selection to Trash.
#[tauri::command(async)]
pub fn clean_browser(
    selection: Vec<BrowserSelectionDto>,
    mode: Option<DisposalMode>,
) -> Result<CleanReportDto, String> {
    let home = super::get_verified_home()?;
    let mode = super::resolve_mode(&home, mode);
    clean_browser_with_mode(&home, &selection, mode).map_err(|error| super::describe_error(&error))
}
