use std::{
    ffi::CString,
    io::{self, Read, Write},
    os::fd::{AsRawFd, FromRawFd},
    path::Path,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use cap_std::fs::{Dir, File, MetadataExt};
use serde::{Deserialize, Serialize};

use crate::model::DisposalMode;
use crate::scanner::open_verified_home;
use crate::theme::Appearance;

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
static STATISTICS_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

pub const MAX_EXCLUDED_PATHS: usize = 200;

/// User-editable local thresholds, motion preferences, appearance and statistics privacy choice.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Preferences {
    pub quick_clean_age_days: u32,
    pub clutter_minimum_bytes: u64,
    pub clutter_minimum_age_days: u32,
    pub keep_local_statistics: bool,
    pub reduce_motion: bool,
    pub tray_enabled: bool,
    pub appearance: Appearance,
    pub ignore_hidden_files: bool,
    pub duplicate_minimum_bytes: u64,
    pub large_app_bytes: u64,
    pub disk_warning_percent: u8,
    /// Arayüz yazı boyutu: %100 (Normal), %115 (Büyük), %130 (Çok büyük); 100–150 arası geçerli.
    pub ui_scale_percent: u16,
    pub protected_cookie_domains: Vec<String>,
    /// Kalıcı hariç tutma (beyaz liste) yolları: mutlak (`/…`) veya ev-göreli (`~/…`), en fazla 200.
    pub excluded_paths: Vec<String>,
    /// Temizlik komutu biçim göndermezse kullanılan biçim; eski dosyalarda yoktur → `Trash`.
    pub default_disposal: DisposalMode,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            quick_clean_age_days: 7,
            clutter_minimum_bytes: 500_000_000,
            clutter_minimum_age_days: 30,
            keep_local_statistics: true,
            reduce_motion: false,
            tray_enabled: false,
            appearance: Appearance::Light,
            ignore_hidden_files: false,
            duplicate_minimum_bytes: 1024 * 1024,
            large_app_bytes: 1_000_000_000,
            disk_warning_percent: 85,
            ui_scale_percent: 100,
            protected_cookie_domains: Vec::new(),
            excluded_paths: Vec::new(),
            default_disposal: DisposalMode::Trash,
        }
    }
}

#[path = "exclusion_rules.rs"]
mod exclusion_rules;
pub(crate) use exclusion_rules::{ExclusionRules, validate_excluded_path};

impl LocalStore {
    pub(crate) fn exclusion_rules(home: &Path) -> ExclusionRules {
        // An absent file is normal on first use. Any other read/parse failure must not turn
        // a saved protection into an empty list when a pending clean is confirmed.
        let loaded = (|| -> io::Result<Vec<String>> {
            let Some(store) = Self::open_existing(home)? else {
                return Ok(Vec::new());
            };
            let text = match store.read_text("preferences.toml") {
                Ok(text) => text,
                Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
                Err(err) => return Err(err),
            };
            let table: toml::Table = text.parse().map_err(io::Error::other)?;
            let Some(raw) = table.get("excluded_paths") else {
                return Ok(Vec::new());
            };
            let entries = raw
                .as_array()
                .ok_or_else(|| io::Error::other("hariç tutma listesi geçersiz"))?;
            Ok(recover_excluded_paths(entries).0)
        })();
        match loaded {
            Ok(paths) => ExclusionRules::new(home, &paths),
            Err(_) => ExclusionRules::unavailable(),
        }
    }
}

/// Salvage valid entries individually rather than dropping every protection for one bad item.
fn recover_excluded_paths(entries: &[toml::Value]) -> (Vec<String>, bool) {
    let mut valid = Vec::new();
    let mut dropped = false;
    for entry in entries {
        if valid.len() >= MAX_EXCLUDED_PATHS {
            dropped = true;
            break;
        }
        let Some(entry) = entry.as_str() else {
            dropped = true;
            continue;
        };
        match validate_excluded_path(entry) {
            Ok(clean) => {
                if !valid
                    .iter()
                    .any(|existing: &String| existing.eq_ignore_ascii_case(&clean))
                {
                    valid.push(clean);
                }
            }
            Err(_) => dropped = true,
        }
    }
    (valid, dropped)
}

/// One range check of `Preferences::validate`: the sentence the Settings screen shows when a
/// save is refused, and the reset `load_preferences` applies to a saved value that is out of range.
struct Bound {
    label: &'static str,
    message: &'static str,
    holds: fn(&Preferences) -> bool,
    reset: fn(&mut Preferences, &Preferences),
}

const BOUNDS: &[Bound] = &[
    Bound {
        label: "Hızlı temizlik yaşı",
        message: "Hızlı temizlik yaşı 1 ile 3650 gün arasında olmalı.",
        holds: |p| (1..=3650).contains(&p.quick_clean_age_days),
        reset: |p, d| p.quick_clean_age_days = d.quick_clean_age_days,
    },
    Bound {
        label: "Büyük dosya eşiği",
        message: "Büyük dosya eşiği 1 ile 10240 MB arasında olmalı.",
        holds: |p| (1..=10 * 1024 * 1024 * 1024).contains(&p.clutter_minimum_bytes),
        reset: |p, d| p.clutter_minimum_bytes = d.clutter_minimum_bytes,
    },
    Bound {
        label: "Eski indirilenler eşiği",
        message: "Eski indirilenler eşiği 1 ile 3650 gün arasında olmalı.",
        holds: |p| (1..=3650).contains(&p.clutter_minimum_age_days),
        reset: |p, d| p.clutter_minimum_age_days = d.clutter_minimum_age_days,
    },
    Bound {
        label: "Çift dosya alt sınırı",
        message: "Çift dosya alt sınırı 0 ile 1024 MB arasında olmalı.",
        holds: |p| p.duplicate_minimum_bytes <= 1024 * 1024 * 1024,
        reset: |p, d| p.duplicate_minimum_bytes = d.duplicate_minimum_bytes,
    },
    Bound {
        label: "Büyük uygulama eşiği",
        message: "Büyük uygulama eşiği 0 ile 512 GB arasında olmalı.",
        holds: |p| p.large_app_bytes <= 512 * 1024 * 1024 * 1024,
        reset: |p, d| p.large_app_bytes = d.large_app_bytes,
    },
    Bound {
        label: "Disk uyarı eşiği",
        message: "Disk uyarı eşiği %50 ile %99 arasında olmalı.",
        holds: |p| (50..=99).contains(&p.disk_warning_percent),
        reset: |p, d| p.disk_warning_percent = d.disk_warning_percent,
    },
    Bound {
        label: "Yazı boyutu",
        message: "Yazı boyutu %100 ile %150 arasında olmalı.",
        holds: |p| (100..=150).contains(&p.ui_scale_percent),
        reset: |p, d| p.ui_scale_percent = d.ui_scale_percent,
    },
];

/// Shown when a clean was not recorded because a state file is unusable. The Settings and
/// Statistics screens carry the buttons these sentences name.
const PREFERENCES_NOT_RECORDED: &str = "Ayar dosyası (preferences.toml) bozuk olduğu için bu temizlik istatistiğe yazılmadı. Ayarlar ekranından ayarları kaydederek dosyayı onarabilirsiniz.";
pub const LEDGER_NOT_RECORDED: &str = "İstatistik defteri (statistics.toml) bozuk olduğu için bu temizlik kaydedilmedi. İstatistikler ekranındaki \"Kayıtları sil\" düğmesiyle defteri sıfırlayabilirsiniz.";
pub const LEDGER_UNREADABLE: &str = "İstatistik dosyası (statistics.toml) bozuk; kayıtlar okunamıyor. İstatistikler ekranındaki \"Kayıtları sil\" düğmesiyle sıfırlayabilirsiniz (bozuk kayıtlar da silinir).";

impl Preferences {
    /// Reject thresholds outside safe, useful bounds; the message is the user-facing sentence.
    pub fn validate(&self) -> io::Result<()> {
        if let Some(bound) = BOUNDS.iter().find(|bound| !(bound.holds)(self)) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, bound.message));
        }
        if self.excluded_paths.len() > MAX_EXCLUDED_PATHS {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("En fazla {MAX_EXCLUDED_PATHS} hariç tutulan yol eklenebilir."),
            ));
        }
        for path in &self.excluded_paths {
            if let Err(msg) = validate_excluded_path(path) {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, msg));
            }
        }
        Ok(())
    }

    /// Read a saved file: a valid one as is; otherwise every readable, in-range field is kept and
    /// only the broken ones fall back to the default (so a bad threshold cannot silently turn the
    /// saved statistics opt-out back on). A file that does not parse at all gives the defaults.
    fn parse(text: &str) -> Loaded<Self> {
        if let Ok(value) = toml::from_str::<Self>(text)
            && value.validate().is_ok()
        {
            return Loaded { value, issue: None };
        }
        let Ok(table) = text.parse::<toml::Table>() else {
            return Loaded {
                value: Self::default(),
                issue: Some(
                    "Ayar dosyası (preferences.toml) okunamadı; varsayılanlar gösteriliyor. Kaydederseniz bozuk dosya preferences.toml.bozuk-… adıyla saklanır."
                        .to_owned(),
                ),
            };
        };
        let defaults = Self::default();
        let mut value = Self::default();
        let mut broken: Vec<String> = Vec::new();
        macro_rules! take {
            ($($field:ident),+ $(,)?) => {$(
                if let Some(raw) = table.get(stringify!($field)) {
                    match raw.clone().try_into() {
                        Ok(parsed) => value.$field = parsed,
                        Err(_) => broken.push(stringify!($field).to_owned()),
                    }
                }
            )+};
        }
        take!(
            quick_clean_age_days,
            clutter_minimum_bytes,
            clutter_minimum_age_days,
            keep_local_statistics,
            reduce_motion,
            tray_enabled,
            appearance,
            ignore_hidden_files,
            duplicate_minimum_bytes,
            large_app_bytes,
            disk_warning_percent,
            ui_scale_percent,
            protected_cookie_domains,
            default_disposal,
        );
        // Bozuk hariç tutma girdisi varsa yalnız geçersiz girdiler düşürülür, geçerliler korunur.
        if let Some(raw) = table.get("excluded_paths") {
            match raw.as_array() {
                Some(entries) => {
                    let (valid, dropped) = recover_excluded_paths(entries);
                    value.excluded_paths = valid;
                    if dropped {
                        broken.push("Hariç tutulan yollar".to_owned());
                    }
                }
                None => broken.push("Hariç tutulan yollar".to_owned()),
            }
        }
        for bound in BOUNDS {
            if !(bound.holds)(&value) {
                (bound.reset)(&mut value, &defaults);
                broken.push(bound.label.to_owned());
            }
        }
        let issue = format!(
            "Ayar dosyasında (preferences.toml) geçersiz değerler var: {}. Bunlar için varsayılan gösteriliyor, diğer ayarlar korundu. Kaydederseniz bozuk dosya preferences.toml.bozuk-… adıyla saklanır.",
            broken.join(", ")
        );
        Loaded {
            value,
            issue: Some(issue),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Loaded<T> {
    pub value: T,
    pub issue: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum OperationKind {
    QuickClean,
    /// Eski kayıtlar: Çift Dosyalar, Fotoğraflar ve Disk Haritası bu adla yazılırdı.
    SelectedFolder,
    Application,
    TrashEmptied,
    Browser,
    SystemLocations,
    Duplicates,
    Photos,
    DiskMap,
}

impl OperationKind {
    /// Turkish display name used by the local history screen.
    pub fn title(self) -> &'static str {
        match self {
            Self::QuickClean => "Hızlı Temizlik",
            Self::SelectedFolder => "Seçilen Klasör",
            Self::Application => "Uygulama Kaldırma",
            Self::TrashEmptied => "Çöp Sepeti Boşaltma",
            Self::Browser => "Tarayıcı Temizliği",
            Self::SystemLocations => "Sistem Konumları",
            Self::Duplicates => "Çift Dosyalar",
            Self::Photos => "Fotoğraflar",
            Self::DiskMap => "Disk Haritası",
        }
    }

    /// Ekranda görünen ad: eski `SelectedFolder` satırları kategoriden hangi ekranın temizlediğine çevrilir.
    pub fn title_for(self, category: StatsCategory) -> &'static str {
        match (self, category) {
            (Self::SelectedFolder, StatsCategory::Duplicate) => Self::Duplicates.title(),
            (Self::SelectedFolder, StatsCategory::Photo) => Self::Photos.title(),
            (Self::SelectedFolder, _) => Self::DiskMap.title(),
            _ => self.title(),
        }
    }

    /// Stable key for the IPC layer (the display title is Turkish prose).
    pub fn key(self) -> &'static str {
        match self {
            Self::QuickClean => "QuickClean",
            Self::SelectedFolder => "SelectedFolder",
            Self::Application => "Application",
            Self::TrashEmptied => "TrashEmptied",
            Self::Browser => "Browser",
            Self::SystemLocations => "SystemLocations",
            Self::Duplicates => "Duplicates",
            Self::Photos => "Photos",
            Self::DiskMap => "DiskMap",
        }
    }
}

/// Cleaning category recorded per history entry so the statistics screen can
/// show a breakdown. Older files lack the key and decode as `Other`.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub enum StatsCategory {
    Cache,
    Log,
    Browser,
    Duplicate,
    Photo,
    Application,
    Development,
    #[default]
    Other,
}

impl StatsCategory {
    /// Turkish display name used by the statistics breakdown.
    #[allow(dead_code)]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Cache => "Önbellek",
            Self::Log => "Günlük",
            Self::Browser => "Tarayıcı",
            Self::Duplicate => "Çift dosya",
            Self::Photo => "Fotoğraf",
            Self::Application => "Uygulama",
            Self::Development => "Geliştirme",
            Self::Other => "Diğer",
        }
    }
}

/// Bir temizliğin (komut + kategori) toplam boyutu; eski dosyalarda dosya
/// başına satırlar kalır.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct HistoryEntry {
    pub kind: OperationKind,
    pub logical_bytes: u64,
    pub at_unix_seconds: u64,
    #[serde(default)]
    pub category: StatsCategory,
    /// Eski kayıtlarda yoktur → `Trash` (o sürümler yalnız taşırdı).
    #[serde(default)]
    pub disposal: DisposalMode,
    /// Bir kullanıcı eyleminin (tek tıklama) satırları aynı numarayı taşır; arayüz işlemi bu
    /// numarayla sayar. Eski satırlarda yoktur → 0 (her biri tek başına sayılır).
    #[serde(default)]
    pub operation_id: u64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Statistics {
    pub operations: u64,
    pub logical_bytes: u64,
    pub history: Vec<HistoryEntry>,
}

/// A file store rooted at the current user's Application Support directory.
#[derive(Clone, Debug)]
pub struct LocalStore {
    directory: Arc<Dir>,
}

impl LocalStore {
    /// Open an existing, absolute storage directory without following symlink components.
    #[cfg(test)]
    pub fn new(directory: std::path::PathBuf) -> io::Result<Self> {
        Ok(Self {
            directory: Arc::new(open_verified_home(&directory)?),
        })
    }

    /// Open or create the local state directory beneath a verified absolute home.
    pub fn for_home(home: &Path) -> io::Result<Self> {
        let mut directory = open_verified_home(home)?;
        let home_device = directory.metadata(".")?.dev();
        for component in ["Library", "Application Support", "MacCare"] {
            directory = open_or_create_child(&directory, component, home_device)?;
        }
        Ok(Self {
            directory: Arc::new(directory),
        })
    }

    /// Open the state directory only if it already exists; creates nothing (`Ok(None)` when a
    /// component is missing). Read-only callers (scans, the boot theme) use this so that looking
    /// at the preferences never writes into the user's Library.
    pub fn open_existing(home: &Path) -> io::Result<Option<Self>> {
        let mut directory = open_verified_home(home)?;
        let home_device = directory.metadata(".")?.dev();
        for component in ["Library", "Application Support", "MacCare"] {
            match open_child(&directory, component, home_device) {
                Ok(child) => directory = child,
                Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(error),
            }
        }
        Ok(Some(Self {
            directory: Arc::new(directory),
        }))
    }

    /// `load_preferences` without ever creating the state folder: defaults when it (or the file)
    /// is missing, the same readable-fields recovery when the file is damaged.
    pub fn read_preferences(home: &Path) -> Loaded<Preferences> {
        match Self::open_existing(home) {
            Ok(Some(store)) => store.load_preferences(),
            Ok(None) => Loaded {
                value: Preferences::default(),
                issue: None,
            },
            Err(error) => Loaded {
                value: Preferences::default(),
                issue: Some(format!("Ayar klasörü açılamadı: {error}")),
            },
        }
    }

    /// Defaults when the file is missing; the readable fields (the rest default, `issue` names
    /// them) when it is corrupt or out of range. Never rewrites the source.
    pub fn load_preferences(&self) -> Loaded<Preferences> {
        match self.read_text("preferences.toml") {
            Ok(text) => Preferences::parse(&text),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Loaded {
                value: Preferences::default(),
                issue: None,
            },
            Err(error) => Loaded {
                value: Preferences::default(),
                issue: Some(format!("Ayar dosyası açılamadı: {error}")),
            },
        }
    }

    /// The growth baseline is explicit and separate from historical clean statistics.
    /// It contains only folder identity, hashed direct-child names, times and byte counts.
    pub(crate) fn growth_record(home: &Path) -> io::Result<Option<String>> {
        let Some(store) = Self::open_existing(home)? else {
            return Ok(None);
        };
        // Fixed name, bounded read, O_NOFOLLOW and O_NONBLOCK (reject a substituted FIFO).
        let file = match open_nofollow(
            &store.directory,
            "growth-v1.json",
            libc::O_RDONLY | libc::O_NONBLOCK,
        ) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        let m = file.metadata()?;
        if !m.is_file() || m.len() > 2_000_000 {
            return Err(io::Error::other("Önceki klasör ölçümü okunamadı."));
        }
        let mut text = String::new();
        file.take(2_000_001).read_to_string(&mut text)?;
        if text.len() > 2_000_000 {
            return Err(io::Error::other("Önceki ölçüm sınırı aşıyor."));
        }
        Ok(Some(text))
    }

    pub(crate) fn save_growth_record(home: &Path, text: &str) -> io::Result<()> {
        if text.len() > 2_000_000 {
            return Err(io::Error::other("Ölçüm yerel kayıt sınırını aşıyor."));
        }
        let store = Self::for_home(home)?;
        store.with_transaction(|| {
            match store.directory.symlink_metadata("growth-v1.json") {
                Ok(_) => {
                    return Err(io::Error::other(
                        "Kayıtlı bir ilk ölçüm var. Önce onu unutun.",
                    ));
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e),
            }
            store.atomic_write("growth-v1.json", text.as_bytes())
        })
    }

    /// Never remove user data; only forget our one named local measurement file.
    pub(crate) fn forget_growth_record(home: &Path) -> io::Result<()> {
        let Some(store) = Self::open_existing(home)? else {
            return Ok(());
        };
        store.with_transaction(|| match store.directory.remove_file("growth-v1.json") {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        })
    }

    /// Add/remove a single rule under the existing process + file lock. A row action must
    /// never silently replace an unreadable saved whitelist with defaults.
    pub(crate) fn edit_exclusions(
        &self,
        change: impl FnOnce(&mut Vec<String>),
    ) -> io::Result<Preferences> {
        self.with_transaction(|| {
            let loaded = self.load_preferences();
            if let Some(issue) = loaded.issue {
                return Err(io::Error::new(io::ErrorKind::InvalidData, issue));
            }
            let mut prefs = loaded.value;
            let previous = prefs.excluded_paths.clone();
            change(&mut prefs.excluded_paths);
            if prefs.excluded_paths != previous {
                prefs.validate()?;
                let text = toml::to_string(&prefs).map_err(io::Error::other)?;
                self.atomic_write("preferences.toml", text.as_bytes())?;
            }
            Ok(prefs)
        })
    }

    /// Atomically save validated preferences after an explicit change.
    pub fn save_preferences(&self, preferences: &Preferences) -> io::Result<()> {
        preferences.validate()?;
        let text = toml::to_string(preferences).map_err(io::Error::other)?;
        self.with_transaction(|| {
            // Bozuk dosya yedeksiz ezilmez: kullanıcı elle düzeltebilsin.
            if self.load_preferences().issue.is_some() {
                self.keep_corrupt_copy("preferences.toml")?;
            }
            self.atomic_write("preferences.toml", text.as_bytes())
        })
    }

    /// Copy the current bytes of `name` to `<name>.bozuk-<unix seconds>` before it is replaced.
    fn keep_corrupt_copy(&self, name: &str) -> io::Result<()> {
        let bytes = match self.read_bytes(name) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.atomic_write(&format!("{name}.bozuk-{stamp}"), &bytes)
    }

    /// Load local successful-operation history with nonfatal corrupt fallback.
    pub fn load_statistics(&self) -> Loaded<Statistics> {
        match self.read_text("statistics.toml") {
            Ok(text) => match toml::from_str::<Statistics>(&text) {
                Ok(value) => Loaded { value, issue: None },
                Err(error) => Loaded {
                    value: Statistics::default(),
                    issue: Some(format!("İstatistik dosyası okunamadı: {error}")),
                },
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => Loaded {
                value: Statistics::default(),
                issue: None,
            },
            Err(error) => Loaded {
                value: Statistics::default(),
                issue: Some(format!("İstatistik dosyası açılamadı: {error}")),
            },
        }
    }

    /// Delete the statistics ledger ("Kayıtları sil"); it also repairs a corrupt one. A symlinked
    /// ledger is unlinked itself, never its target. Returns whether a ledger was there.
    pub fn reset_statistics(&self) -> io::Result<bool> {
        self.with_transaction(|| match self.directory.remove_file("statistics.toml") {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        })
    }

    /// Record one successful item using the privacy setting saved at commit time.
    #[cfg(test)]
    pub fn record_success(&self, kind: OperationKind, logical_bytes: u64) -> io::Result<()> {
        self.record_success_batch(kind, &[logical_bytes])
    }

    /// Record one successful item with a cleaning category for the breakdown.
    #[allow(dead_code)]
    pub fn record_success_with_category(
        &self,
        kind: OperationKind,
        category: StatsCategory,
        logical_bytes: u64,
    ) -> io::Result<()> {
        self.record_success_batch_with_category(kind, category, &[logical_bytes])
    }

    /// Record successful items with a cleaning category in one transaction.
    #[allow(dead_code)]
    pub fn record_success_batch_with_category(
        &self,
        kind: OperationKind,
        category: StatsCategory,
        sizes: &[u64],
    ) -> io::Result<()> {
        self.record_batch(kind, Some(category), DisposalMode::Trash, sizes)
    }

    /// Record successful items with category and disposal mode in one transaction.
    // Uygulama `record_operation` kullanır; bu sarmalayıcıyı testler çağırır.
    #[allow(dead_code)]
    pub fn record_disposed_batch(
        &self,
        kind: OperationKind,
        category: StatsCategory,
        disposal: DisposalMode,
        sizes: &[u64],
    ) -> io::Result<()> {
        self.record_batch(kind, Some(category), disposal, sizes)
    }

    /// Persist successful items in one transaction and honor the current opt-out.
    #[allow(dead_code)]
    pub fn record_success_batch(&self, kind: OperationKind, sizes: &[u64]) -> io::Result<()> {
        self.record_batch(kind, None, DisposalMode::Trash, sizes)
    }

    fn record_batch(
        &self,
        kind: OperationKind,
        category: Option<StatsCategory>,
        disposal: DisposalMode,
        sizes: &[u64],
    ) -> io::Result<()> {
        let part = (category.unwrap_or_default(), sizes);
        self.record_operation(kind, disposal, &[part], None)
            .map(|_| ())
    }

    /// Bir kullanıcı eylemi = bir işlem: `operations` bir artar, boş olmayan her kategori için
    /// bir günlük satırı yazılır ve satırlar aynı `operation_id`'yi taşır. `join`, aynı eylemin
    /// önceki kaydının numarasıdır (kaldırmanın kalıntı temizliği): defterin SON satırı o
    /// numarayı taşıyorsa yeni işlem açılmaz. Dönen değer işlem numarasıdır; yazılacak bir şey
    /// yoksa ya da gizlilik kapalıysa `None`.
    pub fn record_operation(
        &self,
        kind: OperationKind,
        disposal: DisposalMode,
        parts: &[(StatsCategory, &[u64])],
        join: Option<u64>,
    ) -> io::Result<Option<u64>> {
        let total = |sizes: &[u64]| {
            sizes
                .iter()
                .fold(0_u64, |sum, &size| sum.saturating_add(size))
        };
        if parts.iter().all(|(_, sizes)| sizes.is_empty()) {
            return Ok(None);
        }
        self.with_transaction(|| {
            let preferences = self.load_preferences();
            // Kapalı (okunabilen) tercih sessiz kalır; bozuk dosyada okunamayan alan varsayılan
            // olarak açık görünür, o yüzden yazılmaz ve kullanıcıya söylenir.
            if !preferences.value.keep_local_statistics {
                return Ok(None);
            }
            if preferences.issue.is_some() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    PREFERENCES_NOT_RECORDED,
                ));
            }
            let loaded = self.load_statistics();
            if loaded.issue.is_some() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    LEDGER_NOT_RECORDED,
                ));
            }
            let mut statistics = loaded.value;
            let timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let joined = join.filter(|&id| {
                id != 0
                    && statistics
                        .history
                        .last()
                        .is_some_and(|last| last.operation_id == id)
            });
            let operation_id = match joined {
                Some(id) => id,
                None => {
                    statistics.operations = statistics.operations.saturating_add(1);
                    statistics.operations
                }
            };
            for (category, sizes) in parts.iter().filter(|(_, sizes)| !sizes.is_empty()) {
                let logical_bytes = total(sizes);
                // Boşaltılan Çöp, taşınırken zaten sayılan baytlardır: temizlenen toplamına girmez.
                if kind != OperationKind::TrashEmptied {
                    statistics.logical_bytes =
                        statistics.logical_bytes.saturating_add(logical_bytes);
                }
                statistics.history.push(HistoryEntry {
                    kind,
                    logical_bytes,
                    at_unix_seconds: timestamp,
                    category: *category,
                    disposal,
                    operation_id,
                });
            }
            let text = toml::to_string(&statistics).map_err(io::Error::other)?;
            self.atomic_write("statistics.toml", text.as_bytes())?;
            Ok(Some(operation_id))
        })
    }

    fn with_transaction<T>(&self, operation: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
        let _process_guard = STATISTICS_LOCK
            .get_or_init(|| Mutex::new(()))
            .lock()
            .map_err(|_| {
                io::Error::other("kayıt şu anda kullanılamıyor; MacCare'i yeniden açıp deneyin")
            })?;
        let lock = self.open_lock()?;
        if !lock.metadata()?.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "state lock is not a regular file",
            ));
        }
        // SAFETY: `lock` is a live regular file descriptor; its drop releases the advisory lock.
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
            return Err(io::Error::last_os_error());
        }
        operation()
    }

    /// Open (creating) the advisory lock file. When two processes create it for the first time at
    /// once, one `openat(O_CREAT)` can fail with ENOENT on APFS although the file exists a moment
    /// later, so a not-found is retried briefly.
    fn open_lock(&self) -> io::Result<File> {
        let mut attempt = 0_u64;
        loop {
            match open_nofollow(&self.directory, ".state.lock", libc::O_RDWR | libc::O_CREAT) {
                Err(error) if error.kind() == io::ErrorKind::NotFound && attempt < 20 => {
                    attempt += 1;
                    std::thread::sleep(std::time::Duration::from_millis(attempt));
                }
                other => return other,
            }
        }
    }

    fn read_text(&self, name: &str) -> io::Result<String> {
        String::from_utf8(self.read_bytes(name)?).map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidData, "state file is not valid UTF-8")
        })
    }

    fn read_bytes(&self, name: &str) -> io::Result<Vec<u8>> {
        // A save replaces the file by an atomic rename, possibly between the `lstat` and the
        // `open`. Both versions are complete, so look again instead of failing (the reader
        // would otherwise fall back to the defaults for a moment).
        const ATTEMPTS: usize = 16;
        let mut attempt = 0;
        loop {
            attempt += 1;
            let before = self.directory.symlink_metadata(name)?;
            if before.file_type().is_symlink() || !before.is_file() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "state file is not regular",
                ));
            }
            let mut file = open_nofollow(&self.directory, name, libc::O_RDONLY)?;
            let after = file.metadata()?;
            if after.dev() != before.dev() || after.ino() != before.ino() {
                if attempt < ATTEMPTS {
                    continue;
                }
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "state file changed while opening",
                ));
            }
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)?;
            return Ok(bytes);
        }
    }

    fn atomic_write(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let temporary = format!(
            ".{name}.{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        );
        let result = (|| -> io::Result<()> {
            match self.directory.symlink_metadata(name) {
                Ok(existing) if !existing.is_file() => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "state file is not regular",
                    ));
                }
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
            let mut file = open_nofollow(
                &self.directory,
                &temporary,
                libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL,
            )?;
            file.write_all(bytes)?;
            file.sync_all()?;
            self.directory.rename(&temporary, &self.directory, name)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = self.directory.remove_file(&temporary);
        }
        result
    }
}

/// Open one entry of `dir` with a real `O_NOFOLLOW`. cap-std 4 resolves paths itself and,
/// with its default `follow`, retries a final-component symlink after `ELOOP`.
fn open_nofollow(dir: &Dir, name: &str, flags: libc::c_int) -> io::Result<File> {
    let name = CString::new(name)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "state file name has NUL"))?;
    // SAFETY: `dir` is a live directory descriptor and `name` is NUL-terminated.
    let fd = unsafe {
        libc::openat(
            dir.as_raw_fd(),
            name.as_ptr(),
            flags | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            0o666 as libc::c_uint,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `fd` was just opened and nothing else owns it.
    Ok(File::from_std(unsafe { std::fs::File::from_raw_fd(fd) }))
}

fn open_or_create_child(parent: &Dir, name: &str, device: u64) -> io::Result<Dir> {
    match parent.create_dir(name) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    open_child(parent, name, device)
}

/// Open an existing same-device directory child without following a symlink.
fn open_child(parent: &Dir, name: &str, device: u64) -> io::Result<Dir> {
    let before = parent.symlink_metadata(name)?;
    if before.file_type().is_symlink() || !before.is_dir() || before.dev() != device {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "state directory is not a same-device directory",
        ));
    }
    let opened = parent.open_dir(name)?;
    let after = opened.metadata(".")?;
    if after.dev() != before.dev() || after.ino() != before.ino() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "state directory changed while opening",
        ));
    }
    Ok(opened)
}

#[cfg(test)]
mod tests {
    use super::{LocalStore, OperationKind, Preferences};
    use std::{fs, os::unix::fs::symlink, path::PathBuf};

    /// A store with `name` as a relative symlink to `target` in the same directory:
    /// cap-std already refuses escaping links, but follows ones that stay inside.
    fn store_with_symlink(
        name: &str,
        target_text: Option<&str>,
    ) -> (tempfile::TempDir, LocalStore, PathBuf, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let target = root.join("target");
        if let Some(text) = target_text {
            fs::write(&target, text).unwrap();
        }
        let link = root.join(name);
        symlink("target", &link).unwrap();
        let store = LocalStore::new(root).unwrap();
        (temp, store, link, target)
    }

    #[test]
    fn symlinked_state_lock_is_refused_and_target_is_not_created() {
        let (_temp, store, link, target) = store_with_symlink(".state.lock", None);
        assert!(store.save_preferences(&Preferences::default()).is_err());
        assert!(!target.exists());
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert!(!link.with_file_name("preferences.toml").exists());
    }

    #[test]
    fn symlinked_preferences_file_is_refused_and_target_untouched() {
        let original = "reduce_motion = true\n";
        let (_temp, store, link, target) = store_with_symlink("preferences.toml", Some(original));
        assert!(store.load_preferences().issue.is_some());
        assert!(store.save_preferences(&Preferences::default()).is_err());
        assert_eq!(fs::read_to_string(&target).unwrap(), original);
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }

    #[test]
    fn symlinked_statistics_file_is_refused_and_target_untouched() {
        let original = "operations = 7\nlogical_bytes = 9\nhistory = []\n";
        let (_temp, store, link, target) = store_with_symlink("statistics.toml", Some(original));
        assert!(store.load_statistics().issue.is_some());
        assert!(store.record_success(OperationKind::QuickClean, 42).is_err());
        assert_eq!(fs::read_to_string(&target).unwrap(), original);
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }

    #[test]
    fn store_seam_rejects_relative_paths_and_records_one_success() {
        assert!(LocalStore::new(std::path::PathBuf::from("relative-store")).is_err());
        let temp = tempfile::tempdir().unwrap();
        let store = LocalStore::new(temp.path().canonicalize().unwrap()).unwrap();
        store.record_success(OperationKind::QuickClean, 42).unwrap();
        let statistics = store.load_statistics().value;
        assert_eq!(statistics.operations, 1);
        assert_eq!(statistics.logical_bytes, 42);
    }
}
