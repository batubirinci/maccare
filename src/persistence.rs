use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
static STATISTICS_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

/// User-editable local thresholds and statistics privacy choice.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Preferences {
    pub quick_clean_age_days: u32,
    pub clutter_minimum_bytes: u64,
    pub clutter_minimum_age_days: u32,
    pub keep_local_statistics: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            quick_clean_age_days: 30,
            clutter_minimum_bytes: 100 * 1024 * 1024,
            clutter_minimum_age_days: 365,
            keep_local_statistics: true,
        }
    }
}

impl Preferences {
    /// Reject thresholds outside safe, useful bounds.
    pub fn validate(&self) -> io::Result<()> {
        if !(1..=3650).contains(&self.quick_clean_age_days)
            || !(1..=10 * 1024 * 1024 * 1024).contains(&self.clutter_minimum_bytes)
            || !(1..=3650).contains(&self.clutter_minimum_age_days)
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

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub enum OperationKind {
    QuickClean,
    SelectedFolder,
    Application,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct HistoryEntry {
    pub kind: OperationKind,
    pub logical_bytes: u64,
    pub at_unix_seconds: u64,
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
    directory: PathBuf,
}

impl LocalStore {
    /// Construct an injectable store; tests can use an isolated temporary directory.
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    /// Resolve the production-only local state directory.
    pub fn for_home(home: &Path) -> Self {
        Self::new(home.join("Library/Application Support/MacCare"))
    }

    /// Return defaults on missing, corrupt, or invalid data without rewriting the source.
    pub fn load_preferences(&self) -> Loaded<Preferences> {
        match fs::read_to_string(self.directory.join("preferences.toml")) {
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
        self.atomic_write("preferences.toml", text.as_bytes())
    }

    /// Load local successful-operation history with nonfatal corrupt fallback.
    pub fn load_statistics(&self) -> Loaded<Statistics> {
        match fs::read_to_string(self.directory.join("statistics.toml")) {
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

    /// Record one successful operation when local history is enabled.
    pub fn record_success(
        &self,
        kind: OperationKind,
        logical_bytes: u64,
        enabled: bool,
    ) -> io::Result<()> {
        if !enabled {
            return Ok(());
        }
        let _guard = STATISTICS_LOCK
            .get_or_init(|| Mutex::new(()))
            .lock()
            .map_err(|_| io::Error::other("statistics lock poisoned"))?;
        let loaded = self.load_statistics();
        if loaded.issue.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "existing statistics are corrupt",
            ));
        }
        let mut statistics = loaded.value;
        statistics.operations = statistics.operations.saturating_add(1);
        statistics.logical_bytes = statistics.logical_bytes.saturating_add(logical_bytes);
        statistics.history.push(HistoryEntry {
            kind,
            logical_bytes,
            at_unix_seconds: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        });
        let text = toml::to_string(&statistics).map_err(io::Error::other)?;
        self.atomic_write("statistics.toml", text.as_bytes())
    }

    fn atomic_write(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        fs::create_dir_all(&self.directory)?;
        let temporary = self.directory.join(format!(
            ".{name}.{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        let result = (|| -> io::Result<()> {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            fs::rename(&temporary, self.directory.join(name))?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }
}
