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

/// User-editable local thresholds, motion preferences, appearance and statistics privacy choice.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Preferences {
    pub quick_clean_age_days: u32,
    pub clutter_minimum_bytes: u64,
    pub clutter_minimum_age_days: u32,
    pub keep_local_statistics: bool,
    pub reduce_motion: bool,
    pub appearance: Appearance,
    pub ignore_hidden_files: bool,
    pub duplicate_minimum_bytes: u64,
    pub large_app_bytes: u64,
    pub disk_warning_percent: u8,
    /// Arayüz yazı boyutu: %100 (Normal), %115 (Büyük), %130 (Çok büyük); 100–150 arası geçerli.
    pub ui_scale_percent: u16,
    pub protected_cookie_domains: Vec<String>,
    /// Temizlik komutu biçim göndermezse kullanılan biçim; eski dosyalarda yoktur → `Trash`.
    pub default_disposal: DisposalMode,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            quick_clean_age_days: 7,
            clutter_minimum_bytes: 500 * 1024 * 1024,
            clutter_minimum_age_days: 90,
            keep_local_statistics: true,
            reduce_motion: false,
            appearance: Appearance::Light,
            ignore_hidden_files: false,
            duplicate_minimum_bytes: 1024 * 1024,
            large_app_bytes: 1024 * 1024 * 1024,
            disk_warning_percent: 85,
            ui_scale_percent: 100,
            protected_cookie_domains: Vec::new(),
            default_disposal: DisposalMode::Trash,
        }
    }
}

impl Preferences {
    /// Reject thresholds outside safe, useful bounds.
    pub fn validate(&self) -> io::Result<()> {
        if !(1..=3650).contains(&self.quick_clean_age_days)
            || !(1..=10 * 1024 * 1024 * 1024).contains(&self.clutter_minimum_bytes)
            || !(1..=3650).contains(&self.clutter_minimum_age_days)
            || self.duplicate_minimum_bytes > 1024 * 1024 * 1024
            || self.large_app_bytes > 512 * 1024 * 1024 * 1024
            || !(50..=99).contains(&self.disk_warning_percent)
            || !(100..=150).contains(&self.ui_scale_percent)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "preference threshold is out of range",
            ));
        }
        Ok(())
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
    SelectedFolder,
    Application,
    TrashEmptied,
}

impl OperationKind {
    /// Turkish display name used by the local history screen.
    pub fn title(self) -> &'static str {
        match self {
            Self::QuickClean => "Hızlı Temizlik",
            Self::SelectedFolder => "Seçilen Klasör",
            Self::Application => "Uygulama Kaldırma",
            Self::TrashEmptied => "Çöp Sepeti Boşaltma",
        }
    }

    /// Stable key for the IPC layer (the display title is Turkish prose).
    pub fn key(self) -> &'static str {
        match self {
            Self::QuickClean => "QuickClean",
            Self::SelectedFolder => "SelectedFolder",
            Self::Application => "Application",
            Self::TrashEmptied => "TrashEmptied",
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
            Self::Duplicate => "Yinelenen",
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

    /// Return defaults on missing, corrupt, or invalid data without rewriting the source.
    pub fn load_preferences(&self) -> Loaded<Preferences> {
        match self.read_text("preferences.toml") {
            Ok(text) => match toml::from_str::<Preferences>(&text) {
                Ok(value) if value.validate().is_ok() => Loaded { value, issue: None },
                Ok(_) => Loaded {
                    value: Preferences::default(),
                    issue: Some(
                        "Kaydedilmiş ayar sınır dışında; güvenli varsayılanlar kullanılıyor."
                            .to_owned(),
                    ),
                },
                Err(error) => Loaded {
                    value: Preferences::default(),
                    issue: Some(format!("Ayar dosyası okunamadı: {error}")),
                },
            },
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

    /// Atomically save validated preferences after an explicit change.
    pub fn save_preferences(&self, preferences: &Preferences) -> io::Result<()> {
        preferences.validate()?;
        let text = toml::to_string(preferences).map_err(io::Error::other)?;
        self.with_transaction(|| self.atomic_write("preferences.toml", text.as_bytes()))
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
        if sizes.is_empty() {
            return Ok(());
        }
        self.with_transaction(|| {
            let preferences = self.load_preferences();
            if preferences.issue.is_some() || !preferences.value.keep_local_statistics {
                return Ok(());
            }
            let loaded = self.load_statistics();
            if loaded.issue.is_some() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "existing statistics are corrupt",
                ));
            }
            let mut statistics = loaded.value;
            let timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            // Bir toplu çağrı = bir temizlik: tek işlem, tek günlük satırı.
            let logical_bytes = sizes
                .iter()
                .fold(0_u64, |sum, &size| sum.saturating_add(size));
            statistics.operations = statistics.operations.saturating_add(1);
            // Boşaltılan Çöp, taşınırken zaten sayılan baytlardır: temizlenen toplamına girmez.
            if kind != OperationKind::TrashEmptied {
                statistics.logical_bytes = statistics.logical_bytes.saturating_add(logical_bytes);
            }
            statistics.history.push(HistoryEntry {
                kind,
                logical_bytes,
                at_unix_seconds: timestamp,
                category: category.unwrap_or_default(),
                disposal,
            });
            let text = toml::to_string(&statistics).map_err(io::Error::other)?;
            self.atomic_write("statistics.toml", text.as_bytes())
        })
    }

    fn with_transaction<T>(&self, operation: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
        let _process_guard = STATISTICS_LOCK
            .get_or_init(|| Mutex::new(()))
            .lock()
            .map_err(|_| io::Error::other("state lock poisoned"))?;
        let lock = open_nofollow(&self.directory, ".state.lock", libc::O_RDWR | libc::O_CREAT)?;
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

    fn read_text(&self, name: &str) -> io::Result<String> {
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
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "state file changed while opening",
            ));
        }
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        Ok(text)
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
