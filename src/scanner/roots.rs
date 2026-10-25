#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RootKind {
    Caches,
    Logs,
    DevelopmentDerivedData,
    DevelopmentDeviceSupport,
    SimulatorCaches,
    /// Browser data roots are discovered by the browser screen, never scanned
    /// by Quick Clean (they are absent from `user_roots`).
    SafariData,
    SafariCache,
    ChromeProfiles,
    /// Chrome's user cache dir (`~/Library/Caches/Google/Chrome/<profile>`): the HTTP cache lives
    /// under `<profile>/Cache`, not in the profile dir (Chromium docs/user_data_dir.md).
    ChromeCacheProfiles,
    FirefoxProfiles,
    FirefoxCacheProfiles,
    /// Deep-analysis opt-in roots (absent from `user_roots`). Constructed only
    /// by the Tauri deep scan, hence unused in egui-only test crates.
    #[allow(dead_code)]
    Downloads,
    #[allow(dead_code)]
    LargeDesktop,
    #[allow(dead_code)]
    LargeDocuments,
    #[allow(dead_code)]
    LargeMovies,
}

impl RootKind {
    pub const fn category(self) -> CleanCategory {
        match self {
            Self::Caches => CleanCategory::Caches,
            Self::Logs => CleanCategory::Logs,
            Self::DevelopmentDerivedData
            | Self::DevelopmentDeviceSupport
            | Self::SimulatorCaches => CleanCategory::Development,
            // Browser roots carry mixed content; the browser screen sets the
            // precise category per entry when building synthetic candidates.
            Self::SafariData
            | Self::SafariCache
            | Self::ChromeProfiles
            | Self::ChromeCacheProfiles
            | Self::FirefoxProfiles
            | Self::FirefoxCacheProfiles => CleanCategory::BrowserHistory,
            Self::Downloads => CleanCategory::Downloads,
            Self::LargeDesktop | Self::LargeDocuments | Self::LargeMovies => {
                CleanCategory::LargeFiles
            }
        }
    }
    /// Root-relative directories Quick Clean never descends into. Browser
    /// caches belong to the browser screen (CCleaner `Cache.User` excludes too).
    pub const fn excluded_dirs(self) -> &'static [&'static str] {
        match self {
            Self::Caches => &["com.apple.Safari", "Google/Chrome", "Firefox"],
            _ => &[],
        }
    }
    /// Personal-document roots: never descend into packages (any dotted dir).
    pub const fn is_personal(self) -> bool {
        matches!(
            self,
            Self::Downloads | Self::LargeDesktop | Self::LargeDocuments | Self::LargeMovies
        )
    }
    pub const fn components(self) -> &'static [&'static str] {
        match self {
            Self::Caches => ["Library", "Caches"].as_slice(),
            Self::Logs => ["Library", "Logs"].as_slice(),
            Self::DevelopmentDerivedData => {
                ["Library", "Developer", "Xcode", "DerivedData"].as_slice()
            }
            Self::DevelopmentDeviceSupport => {
                ["Library", "Developer", "Xcode", "iOS DeviceSupport"].as_slice()
            }
            Self::SimulatorCaches => ["Library", "Developer", "CoreSimulator", "Caches"].as_slice(),
            Self::SafariData => ["Library", "Safari"].as_slice(),
            Self::SafariCache => ["Library", "Caches", "com.apple.Safari"].as_slice(),
            Self::ChromeProfiles => {
                ["Library", "Application Support", "Google", "Chrome"].as_slice()
            }
            Self::ChromeCacheProfiles => ["Library", "Caches", "Google", "Chrome"].as_slice(),
            Self::FirefoxProfiles => {
                ["Library", "Application Support", "Firefox", "Profiles"].as_slice()
            }
            Self::FirefoxCacheProfiles => ["Library", "Caches", "Firefox", "Profiles"].as_slice(),
            Self::Downloads => ["Downloads"].as_slice(),
            Self::LargeDesktop => ["Desktop"].as_slice(),
            Self::LargeDocuments => ["Documents"].as_slice(),
            Self::LargeMovies => ["Movies"].as_slice(),
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Self::Caches => "Önbellekler",
            Self::Logs => "Günlükler",
            Self::DevelopmentDerivedData => "Geliştirme: DerivedData",
            Self::DevelopmentDeviceSupport => "Geliştirme: Aygıt Desteği",
            Self::SimulatorCaches => "Geliştirme: Simülatör Önbellekleri",
            Self::SafariData => "Safari Verileri",
            Self::SafariCache => "Safari Önbelleği",
            Self::ChromeProfiles => "Chrome Profilleri",
            Self::ChromeCacheProfiles => "Chrome Önbelleği",
            Self::FirefoxProfiles => "Firefox Profilleri",
            Self::FirefoxCacheProfiles => "Firefox Önbelleği",
            Self::Downloads => "İndirilenler",
            Self::LargeDesktop => "Masaüstü",
            Self::LargeDocuments => "Belgeler",
            Self::LargeMovies => "Filmler",
        }
    }
}

pub struct ScanRoot {
    pub kind: RootKind,
}
pub const fn user_roots() -> [ScanRoot; 5] {
    [
        ScanRoot {
            kind: RootKind::Caches,
        },
        ScanRoot {
            kind: RootKind::Logs,
        },
        ScanRoot {
            kind: RootKind::DevelopmentDerivedData,
        },
        ScanRoot {
            kind: RootKind::DevelopmentDeviceSupport,
        },
        ScanRoot {
            kind: RootKind::SimulatorCaches,
        },
    ]
}
use crate::model::CleanCategory;
