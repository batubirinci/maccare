use crate::model::CleanCategory;

/// Temizleme güven katmanı: kullanıcının hangi geliştirici önbelleğinin
/// sıfır riskle yeniden indirilebildiğini, hangisinin derleme/sembol maliyeti
/// taşıdığını tek bakışta görmesini sağlar.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SafetyTier {
    /// Paket yöneticisi gerektiğinde kendiliğinden yeniden indirir.
    Safe,
    /// Temizlenebilir ancak yeniden derleme, klonlama veya arşiv indirmesi gerekir.
    Review,
}

impl SafetyTier {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Safe => "safe",
            Self::Review => "review",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Safe => "Güvenli · Yeniden indirilebilir",
            Self::Review => "İncele · Yeniden derleme/indirme gerekir",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum RootKind {
    Caches,
    Logs,
    DevelopmentDerivedData,
    DevelopmentDeviceSupport,
    SimulatorCaches,
    DevelopmentHomebrew,
    DevelopmentNpm,
    DevelopmentPnpm,
    DevelopmentYarn,
    DevelopmentBun,
    DevelopmentPip,
    DevelopmentUv,
    DevelopmentCargoRegistry,
    DevelopmentCargoGit,
    DevelopmentGradle,
    DevelopmentXcodeArchives,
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
    ArcProfiles,
    ArcCacheProfiles,
    BraveProfiles,
    BraveCacheProfiles,
    EdgeProfiles,
    EdgeCacheProfiles,
    VivaldiProfiles,
    VivaldiCacheProfiles,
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
            | Self::SimulatorCaches
            | Self::DevelopmentHomebrew
            | Self::DevelopmentNpm
            | Self::DevelopmentPnpm
            | Self::DevelopmentYarn
            | Self::DevelopmentBun
            | Self::DevelopmentPip
            | Self::DevelopmentUv
            | Self::DevelopmentCargoRegistry
            | Self::DevelopmentCargoGit
            | Self::DevelopmentGradle
            | Self::DevelopmentXcodeArchives => CleanCategory::Development,
            // Browser roots carry mixed content; the browser screen sets the
            // precise category per entry when building synthetic candidates.
            Self::SafariData
            | Self::SafariCache
            | Self::ChromeProfiles
            | Self::ChromeCacheProfiles
            | Self::FirefoxProfiles
            | Self::FirefoxCacheProfiles
            | Self::ArcProfiles
            | Self::ArcCacheProfiles
            | Self::BraveProfiles
            | Self::BraveCacheProfiles
            | Self::EdgeProfiles
            | Self::EdgeCacheProfiles
            | Self::VivaldiProfiles
            | Self::VivaldiCacheProfiles => CleanCategory::BrowserHistory,
            Self::Downloads => CleanCategory::Downloads,
            Self::LargeDesktop | Self::LargeDocuments | Self::LargeMovies => {
                CleanCategory::LargeFiles
            }
        }
    }

    pub const fn safety_tier(self) -> SafetyTier {
        match self {
            Self::Caches
            | Self::Logs
            | Self::DevelopmentDerivedData
            | Self::SimulatorCaches
            | Self::DevelopmentHomebrew
            | Self::DevelopmentNpm
            | Self::DevelopmentYarn
            | Self::DevelopmentBun
            | Self::DevelopmentPip
            | Self::DevelopmentUv
            | Self::DevelopmentCargoRegistry => SafetyTier::Safe,
            Self::DevelopmentDeviceSupport
            | Self::DevelopmentPnpm
            | Self::DevelopmentCargoGit
            | Self::DevelopmentGradle
            | Self::DevelopmentXcodeArchives
            | Self::SafariData
            | Self::SafariCache
            | Self::ChromeProfiles
            | Self::ChromeCacheProfiles
            | Self::FirefoxProfiles
            | Self::FirefoxCacheProfiles
            | Self::ArcProfiles
            | Self::ArcCacheProfiles
            | Self::BraveProfiles
            | Self::BraveCacheProfiles
            | Self::EdgeProfiles
            | Self::EdgeCacheProfiles
            | Self::VivaldiProfiles
            | Self::VivaldiCacheProfiles
            | Self::Downloads
            | Self::LargeDesktop
            | Self::LargeDocuments
            | Self::LargeMovies => SafetyTier::Review,
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::Caches => "caches",
            Self::Logs => "logs",
            Self::DevelopmentDerivedData => "xcode_derived_data",
            Self::DevelopmentDeviceSupport => "xcode_device_support",
            Self::SimulatorCaches => "simulator_caches",
            Self::DevelopmentHomebrew => "homebrew",
            Self::DevelopmentNpm => "npm",
            Self::DevelopmentPnpm => "pnpm",
            Self::DevelopmentYarn => "yarn",
            Self::DevelopmentBun => "bun",
            Self::DevelopmentPip => "pip",
            Self::DevelopmentUv => "uv",
            Self::DevelopmentCargoRegistry => "cargo_registry",
            Self::DevelopmentCargoGit => "cargo_git",
            Self::DevelopmentGradle => "gradle",
            Self::DevelopmentXcodeArchives => "xcode_archives",
            Self::SafariData => "safari_data",
            Self::SafariCache => "safari_cache",
            Self::ChromeProfiles => "chrome_profiles",
            Self::ChromeCacheProfiles => "chrome_cache",
            Self::FirefoxProfiles => "firefox_profiles",
            Self::FirefoxCacheProfiles => "firefox_cache",
            Self::ArcProfiles => "arc_profiles",
            Self::ArcCacheProfiles => "arc_cache",
            Self::BraveProfiles => "brave_profiles",
            Self::BraveCacheProfiles => "brave_cache",
            Self::EdgeProfiles => "edge_profiles",
            Self::EdgeCacheProfiles => "edge_cache",
            Self::VivaldiProfiles => "vivaldi_profiles",
            Self::VivaldiCacheProfiles => "vivaldi_cache",
            Self::Downloads => "downloads",
            Self::LargeDesktop => "desktop",
            Self::LargeDocuments => "documents",
            Self::LargeMovies => "movies",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Caches => "Uygulamalar gerektiğinde yeniden üretir.",
            Self::Logs => "Eski tanı ve kilitlenme kayıtları.",
            Self::DevelopmentDerivedData => {
                "Xcode ara derleme dosyaları; bir sonraki derlemede yeniden üretilir."
            }
            Self::DevelopmentDeviceSupport => {
                "Eski iOS/watchOS aygıt hata ayıklama sembolleri; aygıt bağlanınca yeniden indirilir."
            }
            Self::SimulatorCaches => {
                "CoreSimulator geçici önbellekleri; simülatör açıldığında yeniden oluşur."
            }
            Self::DevelopmentHomebrew => {
                "İndirilen Homebrew şişe ve formül arşivleri; brew gerektiğinde yeniden indirir."
            }
            Self::DevelopmentNpm => {
                "npm indirilen paket önbelleği; kurulum sırasında yeniden indirilebilir."
            }
            Self::DevelopmentPnpm => {
                "Paylaşılan pnpm deposu; bir sonraki kurulumda paketler yeniden indirilir."
            }
            Self::DevelopmentYarn => "Yarn paket indirme önbelleği; güvenle temizlenebilir.",
            Self::DevelopmentBun => "Bun paket kurulum önbelleği; kurulumda yeniden indirilir.",
            Self::DevelopmentPip => "Python pip indirme önbelleği; güvenle temizlenebilir.",
            Self::DevelopmentUv => "Python uv paket önbelleği; gerektiğinde yeniden indirilir.",
            Self::DevelopmentCargoRegistry => {
                "Sıkıştırılmış .crate arşivleri; Cargo gerektiğinde yeniden indirir."
            }
            Self::DevelopmentCargoGit => {
                "Cargo Git bağımlılık depoları; bir sonraki derlemede yeniden klonlanır."
            }
            Self::DevelopmentGradle => {
                "Gradle derleme ve bağımlılık önbelleği; sonraki derleme daha uzun sürebilir."
            }
            Self::DevelopmentXcodeArchives => {
                "Uygulama dağıtım ve dSYM arşivleri; eski sürümlerin sembolleri burada saklanır."
            }
            _ => "Kullanıcı tarama kökü.",
        }
    }

    /// Root-relative directories Quick Clean never descends into. Browser caches
    /// belong to the browser screen, and dedicated package-manager caches belong
    /// to the Development category so they are never double-counted under Caches.
    pub const fn excluded_dirs(self) -> &'static [&'static str] {
        match self {
            Self::Caches => &[
                "com.apple.Safari",
                "Google/Chrome",
                "Firefox",
                "Arc",
                "BraveSoftware/Brave-Browser",
                "Microsoft Edge",
                "Vivaldi",
                "Homebrew",
                "Yarn",
                "pip",
                "uv",
            ],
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
            Self::DevelopmentHomebrew => ["Library", "Caches", "Homebrew"].as_slice(),
            Self::DevelopmentNpm => [".npm", "_cacache"].as_slice(),
            Self::DevelopmentPnpm => ["Library", "pnpm", "store"].as_slice(),
            Self::DevelopmentYarn => ["Library", "Caches", "Yarn"].as_slice(),
            Self::DevelopmentBun => [".bun", "install", "cache"].as_slice(),
            Self::DevelopmentPip => ["Library", "Caches", "pip"].as_slice(),
            Self::DevelopmentUv => ["Library", "Caches", "uv"].as_slice(),
            Self::DevelopmentCargoRegistry => [".cargo", "registry", "cache"].as_slice(),
            Self::DevelopmentCargoGit => [".cargo", "git", "db"].as_slice(),
            Self::DevelopmentGradle => [".gradle", "caches"].as_slice(),
            Self::DevelopmentXcodeArchives => {
                ["Library", "Developer", "Xcode", "Archives"].as_slice()
            }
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
            Self::ArcProfiles => ["Library", "Application Support", "Arc", "User Data"].as_slice(),
            Self::ArcCacheProfiles => ["Library", "Caches", "Arc"].as_slice(),
            Self::BraveProfiles => [
                "Library",
                "Application Support",
                "BraveSoftware",
                "Brave-Browser",
            ]
            .as_slice(),
            Self::BraveCacheProfiles => {
                ["Library", "Caches", "BraveSoftware", "Brave-Browser"].as_slice()
            }
            Self::EdgeProfiles => ["Library", "Application Support", "Microsoft Edge"].as_slice(),
            Self::EdgeCacheProfiles => ["Library", "Caches", "Microsoft Edge"].as_slice(),
            Self::VivaldiProfiles => ["Library", "Application Support", "Vivaldi"].as_slice(),
            Self::VivaldiCacheProfiles => ["Library", "Caches", "Vivaldi"].as_slice(),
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
            Self::DevelopmentHomebrew => "Homebrew Önbelleği",
            Self::DevelopmentNpm => "npm Önbelleği",
            Self::DevelopmentPnpm => "pnpm Deposu",
            Self::DevelopmentYarn => "Yarn Önbelleği",
            Self::DevelopmentBun => "Bun Önbelleği",
            Self::DevelopmentPip => "pip Önbelleği",
            Self::DevelopmentUv => "uv Önbelleği",
            Self::DevelopmentCargoRegistry => "Cargo Kayıt Önbelleği",
            Self::DevelopmentCargoGit => "Cargo Git Önbelleği",
            Self::DevelopmentGradle => "Gradle Önbelleği",
            Self::DevelopmentXcodeArchives => "Xcode Arşivleri",
            Self::SafariData => "Safari Verileri",
            Self::SafariCache => "Safari Önbelleği",
            Self::ChromeProfiles => "Chrome Profilleri",
            Self::ChromeCacheProfiles => "Chrome Önbelleği",
            Self::FirefoxProfiles => "Firefox Profilleri",
            Self::FirefoxCacheProfiles => "Firefox Önbelleği",
            Self::ArcProfiles => "Arc Profilleri",
            Self::ArcCacheProfiles => "Arc Önbelleği",
            Self::BraveProfiles => "Brave Profilleri",
            Self::BraveCacheProfiles => "Brave Önbelleği",
            Self::EdgeProfiles => "Edge Profilleri",
            Self::EdgeCacheProfiles => "Edge Önbelleği",
            Self::VivaldiProfiles => "Vivaldi Profilleri",
            Self::VivaldiCacheProfiles => "Vivaldi Önbelleği",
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

pub const fn user_roots() -> [ScanRoot; 16] {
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
        ScanRoot {
            kind: RootKind::DevelopmentHomebrew,
        },
        ScanRoot {
            kind: RootKind::DevelopmentNpm,
        },
        ScanRoot {
            kind: RootKind::DevelopmentPnpm,
        },
        ScanRoot {
            kind: RootKind::DevelopmentYarn,
        },
        ScanRoot {
            kind: RootKind::DevelopmentBun,
        },
        ScanRoot {
            kind: RootKind::DevelopmentPip,
        },
        ScanRoot {
            kind: RootKind::DevelopmentUv,
        },
        ScanRoot {
            kind: RootKind::DevelopmentCargoRegistry,
        },
        ScanRoot {
            kind: RootKind::DevelopmentCargoGit,
        },
        ScanRoot {
            kind: RootKind::DevelopmentGradle,
        },
        ScanRoot {
            kind: RootKind::DevelopmentXcodeArchives,
        },
    ]
}
