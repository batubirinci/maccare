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
    FirefoxProfiles,
    FirefoxCacheProfiles,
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
            | Self::FirefoxProfiles
            | Self::FirefoxCacheProfiles => CleanCategory::BrowserHistory,
        }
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
            Self::FirefoxProfiles => {
                ["Library", "Application Support", "Firefox", "Profiles"].as_slice()
            }
            Self::FirefoxCacheProfiles => ["Library", "Caches", "Firefox", "Profiles"].as_slice(),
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
            Self::FirefoxProfiles => "Firefox Profilleri",
            Self::FirefoxCacheProfiles => "Firefox Önbelleği",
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
