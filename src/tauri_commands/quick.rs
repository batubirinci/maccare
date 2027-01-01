//! Quick Clean + metrics + statistics commands carried over from the first
//! Tauri cut.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, atomic::AtomicBool},
    time::{Duration, SystemTime},
};

use serde::{Deserialize, Serialize};
use sysinfo::Disks;

use crate::{
    cleanup::SystemTrash,
    model::{CleanCategory, DisposalMode},
    persistence::{OperationKind, StatsCategory},
    scanner::{
        self, FileCandidate, ScanConfig, ScanEvent,
        cache_folders::{self, InstalledApps, LOOSE, Owner, WholeFolder, row_of},
        roots::RootKind,
        selected::SelectedRoot,
    },
};

/// Başka bir ekran (Genel Bakış / Hızlı Temizlik) yeniden taradığında temizlik bununla
/// reddedilir; `ui/app.js` aynı önekle tanır (`tests/ui_contract.rs` karşılaştırır).
pub const STALE_SCAN: &str =
    "Tarama sonuçları güncel değil: başka bir ekranda yeniden tarandı. Bu ekranda yeniden tarayın.";

/// Global or shared state for storing scanned candidates between scan and clean steps.
static LAST_SCAN: Mutex<Option<ScanState>> = Mutex::new(None);

struct ScanState {
    /// Bu taramanın kimliği: arayüz temizlikte gönderir, başka bir ekranda yeni tarama
    /// durumu değiştirdiyse temizlik reddedilir (sessiz sıfır olmaz).
    id: u64,
    candidates: Vec<FileCandidate>,
    /// Bütün olarak temizlenen önbellek klasörleri; içlerindeki dosyalar `candidates`te yoktur.
    cache_folders: Vec<WholeFolder>,
    home_path: PathBuf,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemMetricsDto {
    pub cpu_percent: f32,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub disk_used_gb: f64,
    pub disk_total_gb: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryScanDto {
    pub category: String,
    pub item_count: usize,
    pub total_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DevRootSummaryDto {
    pub key: String,
    pub label: String,
    pub path: String,
    pub safety_tier: String,
    pub safety_label: String,
    pub description: String,
    pub item_count: usize,
    pub total_bytes: u64,
}

/// `~/Library/Caches` altında bir klasör; klasör dışındaki dosyalar tek satırdır (`key` = ".").
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheFolderDto {
    /// `perform_quick_clean` ile geri gönderilir.
    pub key: String,
    pub path: String,
    /// Klasörün sahibi olan uygulama ya da araç. Yoksa satır işaretsiz gelir: içinde kullanıcının
    /// kendi dosyaları olabilir.
    pub owner: Option<String>,
    /// Klasör bütün olarak gider; değilse yalnız eski dosyaları.
    pub whole: bool,
    pub file_count: u64,
    pub total_bytes: u64,
    /// Bütün klasörde en yeni dosyanın yaşı.
    pub unchanged_days: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickScanResultDto {
    pub total_items: usize,
    pub total_bytes: u64,
    pub categories: Vec<CategoryScanDto>,
    pub issues: Vec<String>,
    /// Every opt-in (Downloads / LargeFiles) candidate, largest first: the user
    /// sees each personal file before it can be moved.
    pub items: Vec<ReviewItemDto>,
    /// Geliştirici ve paket önbelleği kaynak kırılımı (en büyükten küçüğe).
    #[serde(default)]
    pub dev_roots: Vec<DevRootSummaryDto>,
    /// "Caches" kategorisinin satırları, en büyükten küçüğe.
    #[serde(default)]
    pub cache_folders: Vec<CacheFolderDto>,
    /// Yakınlarda değiştiği için listelenmeyen klasörlerin sayısı; yalnız bütün olarak gidenler.
    #[serde(default)]
    pub recent_cache_folders: usize,
    /// Ayarlar'daki "Hızlı Temizlik" yaşı: bu kadar gündür değişmeyenler listelenir.
    #[serde(default)]
    pub minimum_age_days: u64,
    /// Taramanın kimliği; `perform_quick_clean` ile geri gönderilir.
    pub state_id: u64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeepScanOptions {
    pub downloads: bool,
    pub large_files: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ReviewItemDto {
    pub category: String,
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanReportDto {
    pub moved_count: usize,
    pub failed_count: usize,
    pub cancelled_count: usize,
    pub freed_bytes: u64,
    pub issues: Vec<String>,
    /// Dosya hatası olmayan bildirimler (ör. istatistik kaydedilemedi). `issues` yalnız dosya
    /// hatalarıdır: arayüz bunları "N öğe taşınamadı" diye sayar.
    #[serde(default)]
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItemDto {
    pub operation: String,
    pub category: String,
    pub bytes: u64,
    pub timestamp: u64,
    /// `Trash` | `Delete` | `SecureDelete`: how the items left the folder.
    pub disposal: String,
    /// `OperationKind` key; `TrashEmptied` rows free the space of earlier Trash moves.
    pub kind: String,
    /// Rows of one user action share this number (0 on old rows, each counted alone).
    pub operation_id: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsDto {
    pub cleaned_gigabytes: f64,
    pub task_count: u64,
    pub history: Vec<HistoryItemDto>,
    /// Space that really came back: permanent and secure deletes plus emptied Trash.
    pub freed_bytes: u64,
    /// Space moved to the Trash; it comes back only when the Trash is emptied.
    pub trashed_bytes: u64,
}

fn stats_category(category: CleanCategory) -> StatsCategory {
    match category {
        CleanCategory::Caches => StatsCategory::Cache,
        CleanCategory::Logs => StatsCategory::Log,
        CleanCategory::Development => StatsCategory::Development,
        CleanCategory::BrowserCookies | CleanCategory::BrowserHistory => StatsCategory::Browser,
        CleanCategory::Downloads | CleanCategory::LargeFiles => StatsCategory::Other,
    }
}

fn category_key(category: CleanCategory) -> &'static str {
    match category {
        CleanCategory::Caches => "Caches",
        CleanCategory::Logs => "Logs",
        CleanCategory::Development => "Development",
        CleanCategory::BrowserCookies => "BrowserCookies",
        CleanCategory::BrowserHistory => "BrowserHistory",
        CleanCategory::Downloads => "Downloads",
        CleanCategory::LargeFiles => "LargeFiles",
    }
}

fn display_path(candidate: &FileCandidate) -> String {
    let mut path = PathBuf::from("~");
    for component in candidate.root.components() {
        path.push(component);
    }
    path.push(&candidate.relative_path);
    path.display().to_string()
}

/// Returns real CPU %, RAM used/total (GiB, as macOS shows memory) and Disk used/total (decimal GB, as Finder shows disks) using `sysinfo`.
#[tauri::command]
pub async fn get_system_metrics() -> Result<SystemMetricsDto, String> {
    let mut sys = sysinfo::System::new();
    sys.refresh_cpu_all();
    std::thread::sleep(Duration::from_millis(200));
    sys.refresh_cpu_all();
    sys.refresh_memory();

    let cpu_percent = sys.global_cpu_usage();
    let total_mem = sys.total_memory();
    let avail_mem = sys.available_memory();
    let used_mem = total_mem.saturating_sub(avail_mem);

    // Bellek macOS'ta 1024 tabanlı (16 GB = 16 GiB) gösterilir; disk Finder gibi 1000 tabanlı (P14-E8).
    let bytes_to_gib = 1024.0 * 1024.0 * 1024.0;
    let ram_total_gb = (total_mem as f64) / bytes_to_gib;
    let ram_used_gb = (used_mem as f64) / bytes_to_gib;

    let disks = Disks::new_with_refreshed_list();
    // Sadece kök birimi raporla: APFS kapsayıcısını paylaşan birimler
    // (/ ile /System/Volumes/Data) toplandığında disk iki katına çıkıyordu.
    let root_disk = disks
        .list()
        .iter()
        .find(|disk| disk.mount_point() == std::path::Path::new("/"));
    let (disk_total_bytes, disk_avail_bytes) = match root_disk {
        Some(disk) => (disk.total_space(), disk.available_space()),
        None => (0, 0),
    };
    let disk_used_bytes = disk_total_bytes.saturating_sub(disk_avail_bytes);
    let bytes_to_disk_gb = 1_000_000_000.0;
    let disk_total_gb = (disk_total_bytes as f64) / bytes_to_disk_gb;
    let disk_used_gb = (disk_used_bytes as f64) / bytes_to_disk_gb;

    Ok(SystemMetricsDto {
        cpu_percent,
        ram_used_gb,
        ram_total_gb,
        disk_used_gb,
        disk_total_gb,
    })
}

/// Kayıtlı tercihten hızlı temizlik yaş eşiğini oku; tercih yoksa veya depo
/// açılamıyorsa güvenli varsayılan (7 gün). Taramalar salt okunurdur: tercih klasörü
/// yoksa oluşturulmaz (`LocalStore::read_preferences`).
fn quick_clean_age(home: &Path) -> Duration {
    let days = crate::persistence::LocalStore::read_preferences(home)
        .value
        .quick_clean_age_days;
    Duration::from_secs(u64::from(days) * 24 * 60 * 60)
}

/// Derin Analiz "eski indirilenler" yaşı: Ayarlar'daki kayıtlı gün; tercih yoksa 30 gün.
fn old_download_age(home: &Path) -> Duration {
    let days = crate::persistence::LocalStore::read_preferences(home)
        .value
        .clutter_minimum_age_days;
    Duration::from_secs(u64::from(days) * 24 * 60 * 60)
}

/// Derin Analiz "büyük dosya" eşiği: Ayarlar'daki kayıtlı değer; tercih yoksa 500 MB.
fn large_file_threshold(home: &Path) -> u64 {
    crate::persistence::LocalStore::read_preferences(home)
        .value
        .clutter_minimum_bytes
}

/// Önbellek klasörlerinin sahiplerinin arandığı yerler.
pub(crate) fn app_folders(home: &Path) -> Vec<PathBuf> {
    super::apps::app_roots(home)
        .into_iter()
        .map(|root| root.path)
        .collect()
}

/// Testlerin uygulama klasörü: gerçek `/Applications` okunmaz.
#[allow(dead_code)]
fn own_app_folder(home: &Path) -> [PathBuf; 1] {
    [home.join("Applications")]
}

/// Scans caches & logs using existing `scanner::scan` safely, returns category totals and item counts.
// İptalsiz sarmalayıcı: testler çağırır; uygulama `_with` kullanır.
#[allow(dead_code)]
pub(crate) fn start_quick_scan_at(home: &Path) -> std::io::Result<QuickScanResultDto> {
    start_quick_scan_with(
        home,
        &own_app_folder(home),
        SystemTime::now(),
        &AtomicBool::new(false),
        |_| {},
    )
}

/// `start_quick_scan_at` with a clock, a cancel flag and a counter of inspected entries.
pub(crate) fn start_quick_scan_with(
    home: &Path,
    app_folders: &[PathBuf],
    now: SystemTime,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(usize),
) -> std::io::Result<QuickScanResultDto> {
    let found = scan_quick_roots(home, app_folders, now, cancelled, &mut progress)?;
    Ok(summarize_and_store(home, found))
}

/// Bir taramanın bulduğu her şey, özetlenmeden önce.
struct Found {
    candidates: Vec<FileCandidate>,
    /// Dosya dosya temizlenen önbellek klasörlerinin sahipleri, satır anahtarıyla.
    cache_owners: HashMap<String, Owner>,
    cache_folders: Vec<WholeFolder>,
    recent_caches: Vec<String>,
    minimum_age: Duration,
    issues: Vec<String>,
    inspected: usize,
}

/// Hızlı taramanın kökleri; Derin Analiz kendi köklerini bunun üstüne ekler.
fn scan_quick_roots(
    home: &Path,
    app_folders: &[PathBuf],
    now: SystemTime,
    cancelled: &AtomicBool,
    progress: &mut impl FnMut(usize),
) -> std::io::Result<Found> {
    let minimum_age = quick_clean_age(home);
    let apps = InstalledApps::read(app_folders);
    let caches = cache_folders::scan(home, &apps, minimum_age, now, cancelled, &mut *progress);
    let mut config = ScanConfig::for_home(home.to_path_buf(), minimum_age, now);
    config.whole_caches = caches.not_by_file;
    let mut files = scanner::scan(&config, cancelled, forward(progress, caches.inspected));
    // İptal: sonuç yok, `LAST_SCAN` önceki taramada kalır.
    if files.cancelled {
        return Err(super::scan_control::cancelled_error());
    }
    // Yalnız sahibi bilinen klasörün dosyası alınır; iki okuma arasında beliren klasörünki alınmaz.
    files.candidates.retain(|candidate| {
        candidate.root != RootKind::Caches
            || match row_of(&candidate.relative_path) {
                // Finder'ın görünüm dosyası önbellek değildir.
                row if row == LOOSE => !candidate.relative_path.ends_with(".DS_Store"),
                row => caches.by_file.contains_key(&row),
            }
    });
    files.issues.extend(caches.issues);
    Ok(Found {
        candidates: files.candidates,
        cache_owners: caches.by_file,
        cache_folders: caches.whole,
        recent_caches: caches.recent,
        minimum_age,
        issues: files.issues,
        inspected: caches.inspected + files.inspected,
    })
}

/// Opt-in deep analysis: Quick Clean roots plus old downloads and large
/// personal files. Packages inside personal roots are never descended.
// İptalsiz sarmalayıcı: testler çağırır; uygulama `_with` kullanır.
#[allow(dead_code)]
pub(crate) fn start_deep_scan_at(
    home: &Path,
    options: &DeepScanOptions,
) -> std::io::Result<QuickScanResultDto> {
    start_deep_scan_with(
        home,
        &own_app_folder(home),
        options,
        SystemTime::now(),
        &AtomicBool::new(false),
        |_| {},
    )
}

/// `start_deep_scan_at` with a clock, a cancel flag and a counter of inspected entries.
pub(crate) fn start_deep_scan_with(
    home: &Path,
    app_folders: &[PathBuf],
    options: &DeepScanOptions,
    now: SystemTime,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(usize),
) -> std::io::Result<QuickScanResultDto> {
    let mut result = scan_quick_roots(home, app_folders, now, cancelled, &mut progress)?;
    // Aşamalar tek sayaçta toplanır: her aşamanın sayacı öncekilerin üstüne biner.
    let mut inspected = result.inspected;
    if options.downloads {
        let config = ScanConfig::for_home(home.to_path_buf(), old_download_age(home), now);
        let extra = scanner::scan_roots(
            &config,
            &[RootKind::Downloads],
            cancelled,
            forward(&mut progress, inspected),
        );
        if extra.cancelled {
            return Err(super::scan_control::cancelled_error());
        }
        inspected += extra.inspected;
        result.candidates.extend(extra.candidates);
        result.issues.extend(extra.issues);
    }
    if options.large_files {
        let mut config = ScanConfig::for_home(home.to_path_buf(), Duration::ZERO, now);
        config.minimum_size = large_file_threshold(home);
        let kinds = [
            RootKind::LargeDesktop,
            RootKind::LargeDocuments,
            RootKind::LargeMovies,
        ];
        let extra = scanner::scan_roots(
            &config,
            &kinds,
            cancelled,
            forward(&mut progress, inspected),
        );
        if extra.cancelled {
            return Err(super::scan_control::cancelled_error());
        }
        result.candidates.extend(extra.candidates);
        result.issues.extend(extra.issues);
    }
    Ok(summarize_and_store(home, result))
}

/// Tarayıcının öğe sayacını (`base` kadar kaydırarak) `progress`e iletir.
fn forward(progress: &mut impl FnMut(usize), base: usize) -> impl FnMut(ScanEvent) + '_ {
    move |event| {
        if let ScanEvent::Progress { inspected } = event {
            progress(base + inspected);
        }
    }
}

#[tauri::command]
pub async fn start_deep_scan(options: DeepScanOptions) -> Result<QuickScanResultDto, String> {
    let home = super::get_verified_home()?;
    super::scan_control::run(|cancelled, progress| {
        let now = SystemTime::now();
        start_deep_scan_with(
            &home,
            &app_folders(&home),
            &options,
            now,
            cancelled,
            progress,
        )
    })
}

/// Category totals + review items; caches candidates for `perform_quick_clean`.
fn candidate_absolute_path(home: &Path, candidate: &FileCandidate) -> PathBuf {
    let mut path = home.to_path_buf();
    for component in candidate.root.components() {
        path.push(component);
    }
    path.push(&candidate.relative_path);
    path
}

/// Önbellek satırının klasörü; `LOOSE` önbellek klasörünün kendisidir.
fn cache_path(base: &Path, key: &str) -> PathBuf {
    let mut path = base.to_path_buf();
    path.extend(RootKind::Caches.components());
    if key != LOOSE {
        path.push(key);
    }
    path
}

fn summarize_and_store(home: &Path, found: Found) -> QuickScanResultDto {
    let Found {
        mut candidates,
        cache_owners,
        cache_folders: mut whole_caches,
        mut recent_caches,
        minimum_age,
        mut issues,
        inspected: _,
    } = found;
    let excluded = crate::persistence::LocalStore::exclusion_rules(home);
    if let Some(issue) = excluded.integrity_issue() {
        issues.push(issue.to_owned());
    }
    if !excluded.is_empty() {
        candidates.retain(|candidate| {
            !excluded.protects_selection(&candidate_absolute_path(home, candidate))
        });
        whole_caches.retain(|folder| !excluded.protects_selection(&cache_path(home, &folder.key)));
        recent_caches.retain(|key| !excluded.protects_selection(&cache_path(home, key)));
    }
    let mut category_map = std::collections::BTreeMap::<String, (usize, u64)>::new();
    let mut dev_root_map = HashMap::<RootKind, (usize, u64)>::new();
    let mut cache_map = HashMap::<String, (u64, u64)>::new();
    let mut total_bytes = 0u64;
    // Sabit bağlantılı iki yol iki aday ama tek veridir: boyut ilk görüldüğü yerde bir kez sayılır.
    let mut counted = std::collections::HashSet::<(u64, u64)>::new();

    for candidate in &candidates {
        let size = if counted.insert((candidate.identity.device, candidate.identity.inode)) {
            candidate.identity.size
        } else {
            0
        };
        let entry = category_map
            .entry(category_key(candidate.category).to_string())
            .or_insert((0, 0));
        entry.0 += 1;
        entry.1 = entry.1.saturating_add(size);
        total_bytes = total_bytes.saturating_add(size);

        if candidate.category == CleanCategory::Development {
            let root_entry = dev_root_map.entry(candidate.root).or_insert((0, 0));
            root_entry.0 += 1;
            root_entry.1 = root_entry.1.saturating_add(size);
        }
        if candidate.root == RootKind::Caches {
            let row = cache_map
                .entry(row_of(&candidate.relative_path))
                .or_insert((0, 0));
            row.0 += 1;
            row.1 = row.1.saturating_add(size);
        }
    }
    // Bütün klasör bir öğedir: temizlik de onu bir kez taşır ve bir kez sayar.
    for folder in &whole_caches {
        let entry = category_map
            .entry(category_key(CleanCategory::Caches).to_owned())
            .or_insert((0, 0));
        entry.0 += 1;
        entry.1 = entry.1.saturating_add(folder.size_bytes);
        total_bytes = total_bytes.saturating_add(folder.size_bytes);
    }

    let shown = |key: &str| cache_path(Path::new("~"), key).display().to_string();
    let mut cache_folders: Vec<CacheFolderDto> = cache_map
        .into_iter()
        .map(|(key, (file_count, total_bytes))| CacheFolderDto {
            path: shown(&key),
            owner: cache_owners
                .get(&key)
                .and_then(|owner| owner.name().map(str::to_owned)),
            whole: false,
            file_count,
            total_bytes,
            unchanged_days: None,
            key,
        })
        .chain(whole_caches.iter().map(|folder| CacheFolderDto {
            key: folder.key.clone(),
            path: shown(&folder.key),
            owner: folder.owner.name().map(str::to_owned),
            whole: true,
            file_count: folder.file_count,
            total_bytes: folder.size_bytes,
            unchanged_days: Some(folder.unchanged_days),
        }))
        .collect();
    cache_folders.sort_by(|a, b| {
        b.total_bytes
            .cmp(&a.total_bytes)
            .then_with(|| a.key.cmp(&b.key))
    });

    let mut dev_roots: Vec<DevRootSummaryDto> = dev_root_map
        .into_iter()
        .map(|(root, (item_count, total_bytes))| {
            let tier = root.safety_tier();
            DevRootSummaryDto {
                key: root.key().to_owned(),
                label: root.label().to_owned(),
                path: format!("~/{}", root.components().join("/")),
                safety_tier: tier.key().to_owned(),
                safety_label: tier.label().to_owned(),
                description: root.description().to_owned(),
                item_count,
                total_bytes,
            }
        })
        .collect();
    dev_roots.sort_by(|a, b| {
        b.total_bytes
            .cmp(&a.total_bytes)
            .then_with(|| a.label.cmp(&b.label))
    });

    let categories = category_map
        .into_iter()
        .map(|(category, (item_count, total_bytes))| CategoryScanDto {
            category,
            item_count,
            total_bytes,
        })
        .collect();

    let total_items = candidates.len() + whole_caches.len();

    let mut review: Vec<&FileCandidate> = candidates
        .iter()
        .filter(|c| {
            matches!(
                c.category,
                CleanCategory::Downloads | CleanCategory::LargeFiles
            )
        })
        .collect();
    review.sort_by_key(|c| std::cmp::Reverse(c.identity.size));
    let items = review
        .into_iter()
        .map(|c| ReviewItemDto {
            category: category_key(c.category).to_string(),
            path: display_path(c),
            size_bytes: c.identity.size,
        })
        .collect();

    // Cache candidates for subsequent perform_quick_clean
    let state_id = super::next_state_id();
    if let Ok(mut lock) = LAST_SCAN.lock() {
        *lock = Some(ScanState {
            id: state_id,
            candidates,
            cache_folders: whole_caches,
            home_path: home.to_path_buf(),
        });
    }

    QuickScanResultDto {
        total_items,
        total_bytes,
        categories,
        // Çekirdek ham işletim sistemi hatası taşır: kullanıcıya Türkçe cümleyle gider.
        issues: issues
            .iter()
            .map(|issue| super::describe_text(issue))
            .collect(),
        items,
        dev_roots,
        cache_folders,
        recent_cache_folders: recent_caches.len(),
        minimum_age_days: minimum_age.as_secs() / (24 * 60 * 60),
        state_id,
    }
}

#[tauri::command]
pub async fn start_quick_scan(guide_id: Option<u64>) -> Result<QuickScanResultDto, String> {
    let home = super::get_verified_home()?;
    super::scan_control::run_scoped(guide_id, |cancelled, progress| {
        let now = SystemTime::now();
        start_quick_scan_with(&home, &app_folders(&home), now, cancelled, progress)
    })
}

/// Fetch an explicitly opened category, not the user's whole cache inventory in the initial IPC.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickFilesPageDto {
    pub items: Vec<ReviewItemDto>,
    pub next_cursor: Option<usize>,
}

/// `cache_folder`: önbellek kategorisinde yalnız bu satırın dosyaları.
#[tauri::command(async)]
pub fn quick_files_page(
    state_id: u64,
    category: String,
    cursor: usize,
    cache_folder: Option<String>,
) -> Result<QuickFilesPageDto, String> {
    const PAGE: usize = 100;
    let guard = LAST_SCAN.lock().map_err(|_| STALE_SCAN.to_owned())?;
    let state = guard
        .as_ref()
        .filter(|s| s.id == state_id)
        .ok_or_else(|| STALE_SCAN.to_owned())?;
    let excluded = crate::persistence::LocalStore::exclusion_rules(&state.home_path);
    if let Some(issue) = excluded.integrity_issue() {
        return Err(issue.to_owned());
    }
    let mut items = Vec::new();
    let mut next_cursor = None;
    for (index, candidate) in state.candidates.iter().enumerate().skip(cursor) {
        if category_key(candidate.category) != category
            || cache_folder
                .as_ref()
                .is_some_and(|folder| row_of(&candidate.relative_path) != *folder)
            || (!excluded.is_empty()
                && excluded
                    .protects_selection(&candidate_absolute_path(&state.home_path, candidate)))
        {
            continue;
        }
        if items.len() == PAGE {
            next_cursor = Some(index);
            break;
        }
        items.push(ReviewItemDto {
            category: category.clone(),
            path: display_path(candidate),
            size_bytes: candidate.identity.size,
        });
    }
    Ok(QuickFilesPageDto { items, next_cursor })
}

/// Moves selected candidates to macOS Trash using existing `cleanup::move_to_trash_with_hook`.
/// Seçilen kategorilerin aday durumunu tüketir; seçilmeyenler sonraki temizlik için korunur.
/// Önbellekte seçim satır satırdır (`cache_folders`).
#[tauri::command]
pub async fn perform_quick_clean(
    categories: Vec<String>,
    cache_folders: Option<Vec<String>>,
    mode: Option<DisposalMode>,
    state_id: Option<u64>,
) -> Result<CleanReportDto, String> {
    perform_quick_clean_for(state_id, &categories, cache_folders.as_deref(), mode)
}

/// `perform_quick_clean` gövdesi. Biçim gelmezse varsayılan, taramanın
/// kendi ev klasörünün tercihlerinden okunur (HOME çevresine bakılmaz).
// Testlerin çağırdığı kimliksiz biçim; uygulama `perform_quick_clean_for` kullanır.
#[allow(dead_code)]
pub(crate) fn perform_quick_clean_at(
    categories: &[String],
    mode: Option<DisposalMode>,
) -> Result<CleanReportDto, String> {
    perform_quick_clean_for(None, categories, None, mode)
}

/// `state_id` verilirse temizlik yalnız o taramanın durumuna uygulanır; durum başka bir
/// ekranın taramasıyla değiştiyse reddedilir. `None`: eski davranış (güncel durum).
/// `cache_folders` verilmezse yalnız sahibi bilinen önbellek klasörleri temizlenir: tanınmayan
/// klasör ve klasör dışındaki dosyalar ancak kullanıcı o satırı seçtiyse gider.
pub(crate) fn perform_quick_clean_for(
    state_id: Option<u64>,
    categories: &[String],
    cache_folders: Option<&[String]>,
    mode: Option<DisposalMode>,
) -> Result<CleanReportDto, String> {
    let allowed_categories: Vec<CleanCategory> = categories
        .iter()
        .filter_map(|c| match c.to_lowercase().as_str() {
            "caches" | "önbellekler" => Some(CleanCategory::Caches),
            "logs" | "günlükler" => Some(CleanCategory::Logs),
            "development" | "geliştirme" => Some(CleanCategory::Development),
            "browsercookies" => Some(CleanCategory::BrowserCookies),
            "browserhistory" => Some(CleanCategory::BrowserHistory),
            "downloads" => Some(CleanCategory::Downloads),
            "largefiles" => Some(CleanCategory::LargeFiles),
            _ => None,
        })
        .collect();

    let row_chosen = |key: &str, has_owner: bool| match cache_folders {
        Some(rows) => rows.iter().any(|row| row == key),
        None => has_owner,
    };
    let file_chosen = |candidate: &FileCandidate| {
        allowed_categories.contains(&candidate.category)
            && (candidate.root != RootKind::Caches || {
                let row = row_of(&candidate.relative_path);
                row_chosen(&row, row != LOOSE)
            })
    };
    let folder_chosen = |folder: &WholeFolder| {
        allowed_categories.contains(&CleanCategory::Caches)
            && row_chosen(&folder.key, folder.owner != Owner::Unknown)
    };

    // Tek kilit altında: okuma, ön kontrol ve tüketme aynı taramaya ait kalır.
    // Blok içinde .await yok (future Send kalır).
    let (home_path, home_dir, candidates, whole_caches, mode) = {
        let mut guard = LAST_SCAN
            .lock()
            .map_err(|_| "Tarama durumu okunamadı; yeniden tarayın".to_string())?;
        let state = guard
            .as_ref()
            .ok_or_else(|| "Önce tarama yapılmalıdır.".to_string())?;
        if let Some(expected) = state_id
            && state.id != expected
        {
            return Err(STALE_SCAN.to_string());
        }
        let scan_id = state.id;
        let home_path = state.home_path.clone();
        // Disposal choice cannot override an unreadable protection list. This also makes a
        // zero-candidate scan caused by corrupt preferences an explicit refusal, not Ok(0).
        // Reject before consuming the reviewed state or opening Trash.
        if let Some(issue) =
            crate::persistence::LocalStore::exclusion_rules(&home_path).integrity_issue()
        {
            return Err(issue.to_owned());
        }
        let mode = super::resolve_mode(&home_path, mode);
        let home_dir = scanner::open_verified_home(&home_path)
            .map_err(|e| format!("Kullanıcı klasörü açılamadı: {e}"))?;
        // İzin hatası tarama durumunu tüketmemeli: önce Çöp Sepeti kontrolü
        // (yalnız taşımada; kalıcı biçim Çöp'e dokunmaz).
        if mode == DisposalMode::Trash {
            scanner::trash_probe::check_trash(&home_dir)
                .map_err(|error| super::describe_error(&error))?;
        }
        // Yalnız seçilenler tüketilir; kalanlar aynı kimlikle temizlenebilir.
        let state = guard.take().expect("kilit altında doğrulandı");
        let (selected, rest): (Vec<_>, Vec<_>) =
            state.candidates.into_iter().partition(file_chosen);
        let (selected_caches, rest_caches): (Vec<_>, Vec<_>) =
            state.cache_folders.into_iter().partition(folder_chosen);
        if !rest.is_empty() || !rest_caches.is_empty() {
            *guard = Some(ScanState {
                id: scan_id,
                candidates: rest,
                cache_folders: rest_caches,
                home_path: home_path.clone(),
            });
        }
        (home_path, home_dir, selected, selected_caches, mode)
    };

    let mut system_trash = SystemTrash::with_mode(mode);
    let mut moved_count = 0usize;
    let mut failed_count = 0usize;
    let mut freed_bytes = 0u64;
    let mut issues = Vec::new();
    let mut notes = Vec::new();

    let excluded = crate::persistence::LocalStore::exclusion_rules(&home_path);
    // Re-read after obtaining the selected candidates, before any filesystem mutation. The
    // previously valid file may have become unreadable since the preflight.
    if let Some(issue) = excluded.integrity_issue() {
        return Err(issue.to_owned());
    }
    let mut recorded_categories = std::collections::BTreeMap::<StatsCategory, Vec<u64>>::new();

    for candidate in &candidates {
        if !excluded.is_empty()
            && excluded.protects_selection(&candidate_absolute_path(&home_path, candidate))
        {
            failed_count += 1;
            issues.push(super::issue_line(
                &candidate.relative_path,
                excluded
                    .integrity_issue()
                    .unwrap_or("hariç tutma listesinde, temizlenmedi"),
            ));
            continue;
        }
        // Taşımadan önce ölç: geri gelen alan hard link ve seyrek dosyada boyuttan azdır.
        let reclaimed = scanner::candidate_reclaimable(&home_dir, candidate);
        let moved = match scanner::revalidate(&home_dir, candidate) {
            // Taramadan sonra uygulamanın kendisi sildiyse amaç (dosyanın yerinde olmaması)
            // zaten sağlandı: ne taşındı ne de başarısız sayılır.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            checked => checked
                .and_then(|()| system_trash.move_to_trash_with_hook(&home_dir, candidate, || {})),
        };
        match moved {
            Ok(()) => {
                moved_count += 1;
                freed_bytes = freed_bytes.saturating_add(reclaimed);
                recorded_categories
                    .entry(stats_category(candidate.category))
                    .or_default()
                    .push(reclaimed);
            }
            Err(err) => {
                failed_count += 1;
                issues.push(super::issue_line(
                    &candidate.relative_path,
                    &super::describe_error(&err),
                ));
            }
        }
    }

    for folder in &whole_caches {
        let moved = if excluded.protects_selection(&cache_path(&home_path, &folder.key)) {
            Err("hariç tutma listesinde, temizlenmedi".to_owned())
        } else {
            match clean_whole_cache(&home_path, &home_dir, &mut system_trash, folder) {
                Ok(Some(reclaimed)) => Ok(reclaimed),
                // Taramadan sonra silinmiş: ne taşındı ne de başarısız sayılır.
                Ok(None) => continue,
                Err(error) => Err(super::describe_error(&error)),
            }
        };
        match moved {
            Ok(reclaimed) => {
                moved_count += 1;
                freed_bytes = freed_bytes.saturating_add(reclaimed);
                recorded_categories
                    .entry(StatsCategory::Cache)
                    .or_default()
                    .push(reclaimed);
            }
            Err(reason) => {
                failed_count += 1;
                issues.push(super::issue_line(&folder.relative_path, &reason));
            }
        }
    }

    // Bir tıklama = bir işlem: kategori başına satır (süzgeç için), tek işlem numarası.
    let parts: Vec<(StatsCategory, &[u64])> = recorded_categories
        .iter()
        .map(|(category, sizes)| (*category, sizes.as_slice()))
        .collect();
    super::record_operation_or_issue(
        &home_path,
        OperationKind::QuickClean,
        mode,
        &parts,
        None,
        &mut notes,
    );
    Ok(CleanReportDto {
        moved_count,
        failed_count,
        cancelled_count: 0,
        freed_bytes,
        issues,
        notes,
    })
}

/// Bir önbellek klasörünü bütün olarak temizler ve geri gelen alanı söyler; klasör artık yoksa `None`.
fn clean_whole_cache(
    home_path: &Path,
    home_dir: &cap_std::fs::Dir,
    trash: &mut SystemTrash,
    folder: &WholeFolder,
) -> std::io::Result<Option<u64>> {
    let root = SelectedRoot::open(&cache_path(home_path, LOOSE))?;
    let reclaimed = match cache_folders::reclaimable_if_unchanged(&root, folder) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => {
            return Err(std::io::Error::other(
                "klasör taramadan sonra değişti; dokunulmadı, yeniden tarayın",
            ));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    trash.move_directory(
        home_dir,
        &root,
        &folder.relative_path,
        folder.device,
        folder.inode,
    )?;
    Ok(Some(reclaimed))
}

/// Returns cleaned gigabytes, task count, and history. Fails loudly when the
/// local statistics store cannot be opened instead of reporting silent zeros.
pub(crate) fn get_statistics_at(home: &Path) -> std::io::Result<StatsDto> {
    let store = crate::persistence::LocalStore::for_home(home)
        .map_err(|error| std::io::Error::other(format!("İstatistik deposu açılamadı: {error}")))?;
    let loaded = store.load_statistics();
    if loaded.issue.is_some() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            crate::persistence::LEDGER_UNREADABLE,
        ));
    }
    let stats = loaded.value;

    let gigabytes = (stats.logical_bytes as f64) / (1024.0 * 1024.0 * 1024.0);

    // Çöp'e taşınan bayt yer açmaz; geri açılan alan kalıcı/güvenli silme ve boşaltılan Çöp'tür.
    let (mut freed_bytes, mut trashed_bytes) = (0_u64, 0_u64);
    for entry in &stats.history {
        let total =
            if entry.kind == OperationKind::TrashEmptied || entry.disposal != DisposalMode::Trash {
                &mut freed_bytes
            } else {
                &mut trashed_bytes
            };
        *total = total.saturating_add(entry.logical_bytes);
    }

    // Defter eskiden yeniye tutulur; arayüz ilk satırları gösterir: en yeni başta.
    let history = stats
        .history
        .into_iter()
        .rev()
        .map(|entry| HistoryItemDto {
            operation: entry.kind.title_for(entry.category).to_string(),
            category: entry.category.title().to_string(),
            bytes: entry.logical_bytes,
            timestamp: entry.at_unix_seconds,
            disposal: entry.disposal.key().to_owned(),
            kind: entry.kind.key().to_owned(),
            operation_id: entry.operation_id,
        })
        .collect();

    Ok(StatsDto {
        cleaned_gigabytes: gigabytes,
        task_count: stats.operations,
        history,
        freed_bytes,
        trashed_bytes,
    })
}

/// Erase every recorded statistic (the user's explicit "Kayıtları sil"); preferences stay.
pub(crate) fn reset_statistics_at(home: &Path) -> std::io::Result<bool> {
    crate::persistence::LocalStore::for_home(home)?.reset_statistics()
}

#[tauri::command]
pub async fn reset_statistics() -> Result<bool, String> {
    let home = super::get_verified_home()
        .map_err(|error| format!("İstatistik deposu açılamadı: {error}"))?;
    reset_statistics_at(&home).map_err(|error| super::describe_error(&error))
}

#[tauri::command]
pub async fn get_statistics() -> Result<StatsDto, String> {
    let home = super::get_verified_home()
        .map_err(|error| format!("İstatistik deposu açılamadı: {error}"))?;
    get_statistics_at(&home).map_err(|error| super::describe_error(&error))
}
