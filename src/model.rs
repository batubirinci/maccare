/// Screens available from the main navigation.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Destination {
    #[default]
    Overview,
    QuickClean,
    JunkFiles,
    Browser,
    Duplicates,
    Photos,
    Applications,
    Startup,
    System,
    Statistics,
    Settings,
}

/// Quick Clean categories with explicit user selection state.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum CleanCategory {
    Caches,
    Logs,
    Development,
    BrowserCookies,
    BrowserHistory,
    Downloads,
    LargeFiles,
}

impl CleanCategory {
    pub const ALL: [Self; 7] = [
        Self::Caches,
        Self::Logs,
        Self::Development,
        Self::BrowserCookies,
        Self::BrowserHistory,
        Self::Downloads,
        Self::LargeFiles,
    ];
    pub const fn title(self) -> &'static str {
        match self {
            Self::Caches => "Önbellekler",
            Self::Logs => "Günlükler",
            Self::Development => "Geliştirme Artıkları",
            Self::BrowserCookies => "Tarayıcı çerezleri",
            Self::BrowserHistory => "Tarayıcı geçmişi",
            Self::Downloads => "Eski İndirilenler",
            Self::LargeFiles => "Büyük Dosyalar",
        }
    }
}

/// User-reviewed Quick Clean selection. Browser data is always disabled by default.
#[derive(Clone, Debug)]
pub struct ReviewState {
    pub candidates: Vec<crate::scanner::FileCandidate>,
    pub selected: Vec<bool>,
    pub confirmed: bool,
}

impl ReviewState {
    pub fn new(candidates: Vec<crate::scanner::FileCandidate>) -> Self {
        let selected = candidates
            .iter()
            .map(|candidate| {
                matches!(
                    candidate.category,
                    CleanCategory::Caches | CleanCategory::Logs | CleanCategory::Development
                )
            })
            .collect();
        Self {
            candidates,
            selected,
            confirmed: false,
        }
    }
    pub fn selected_count(&self) -> usize {
        self.selected.iter().filter(|selected| **selected).count()
    }
    pub fn selected_bytes(&self) -> u64 {
        self.candidates
            .iter()
            .zip(&self.selected)
            .filter(|(_, selected)| **selected)
            .map(|(candidate, _)| candidate.identity.size)
            .sum()
    }
    pub fn category_selected(&self, category: CleanCategory) -> bool {
        let members = self
            .candidates
            .iter()
            .enumerate()
            .filter(|(_, candidate)| candidate.category == category)
            .collect::<Vec<_>>();
        !members.is_empty() && members.iter().all(|(index, _)| self.selected[*index])
    }
    pub fn set_category_selected(&mut self, category: CleanCategory, selected: bool) {
        for (index, candidate) in self.candidates.iter().enumerate() {
            if candidate.category == category {
                self.selected[index] = selected;
            }
        }
    }
}

impl Destination {
    /// Navigation order used by both the sidebar and the compact menu.
    pub const ALL: [Self; 11] = [
        Self::Overview,
        Self::QuickClean,
        Self::JunkFiles,
        Self::Browser,
        Self::Duplicates,
        Self::Photos,
        Self::Applications,
        Self::Startup,
        Self::System,
        Self::Statistics,
        Self::Settings,
    ];

    /// Return the Turkish screen title.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Overview => "Genel Bakış",
            Self::QuickClean => "Hızlı Temizlik",
            Self::JunkFiles => "Gereksiz Dosyaları Temizleyin",
            Self::Browser => "Tarayıcıyı Temizleyin",
            Self::Duplicates => "Yinelenen Dosyaları Bulun",
            Self::Photos => "Fotoğrafları Analiz Edin",
            Self::Applications => "Uygulamaları Kaldırın",
            Self::Startup => "Başlangıç Uygulamalarını Yönetin",
            Self::System => "Sistem İzleme",
            Self::Statistics => "İstatistikler",
            Self::Settings => "Ayarlar",
        }
    }

    /// Compact Turkish label used on the Stitch neo-brutalist sidebar.
    pub const fn short_title(self) -> &'static str {
        match self {
            Self::Overview => "Genel Bakış",
            Self::QuickClean => "Hızlı Temizlik",
            Self::JunkFiles => "Gereksiz",
            Self::Browser => "Tarayıcı",
            Self::Duplicates => "Çift Dosyalar",
            Self::Photos => "Fotoğraflar",
            Self::Applications => "Uygulamalar",
            Self::Startup => "Başlangıç",
            Self::System => "Sistem İzleme",
            Self::Statistics => "İstatistikler",
            Self::Settings => "Ayarlar",
        }
    }

    /// Return the visible keyboard shortcut, when assigned.
    pub const fn shortcut(self) -> Option<&'static str> {
        match self {
            Self::Overview => Some("⌘1"),
            Self::QuickClean => Some("⌘2"),
            Self::JunkFiles => Some("⌘3"),
            Self::Browser => Some("⌘4"),
            Self::Duplicates => Some("⌘5"),
            Self::Photos => Some("⌘6"),
            Self::Applications => Some("⌘7"),
            Self::Startup => Some("⌘8"),
            Self::System => Some("⌘9"),
            Self::Statistics | Self::Settings => None,
        }
    }

    /// Explain the screen without suggesting that a scan has started.
    pub const fn introduction(self) -> &'static str {
        match self {
            Self::Overview => "Mac'iniz için yerel ve açık kaynaklı bakım.",
            Self::QuickClean => "Önbellek ve günlükleri inceleyerek başlayın.",
            Self::JunkFiles => "Gereksiz dosyaları kategori kategori inceleyin.",
            Self::Browser => "Tarayıcı verilerini seçerek inceleyin.",
            Self::Duplicates => "Bir klasör seçerek yinelenen dosyaları bulun.",
            Self::Photos => "Bir klasör seçerek fotoğraflarınızı analiz edin.",
            Self::Applications => "Uygulamaları ve kapladıkları alanı inceleyin.",
            Self::Startup => "Başlangıç öğelerini macOS ayarlarında yönetin.",
            Self::System => "Mac'inizin kaynak kullanımını izleyin.",
            Self::Statistics => "Bu cihazdaki bakım geçmişini görüntüleyin.",
            Self::Settings => "Tarama ve gizlilik tercihlerini düzenleyin.",
        }
    }
}

/// Onaylı öğelerin diskten nasıl ayrılacağı. Varsayılan her yerde `Trash`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize)]
pub enum DisposalMode {
    #[default]
    Trash,
    Delete,
    SecureDelete,
}

impl DisposalMode {
    /// Stable IPC key (matches the saved preference and the ledger value).
    pub fn key(self) -> &'static str {
        match self {
            Self::Trash => "Trash",
            Self::Delete => "Delete",
            Self::SecureDelete => "SecureDelete",
        }
    }

    /// Bilinmeyen metin `Trash` olur: bozuk bir tercih ya da IPC değeri
    /// yalnız geri alınabilir biçime düşebilir.
    pub fn parse(text: &str) -> Self {
        match text {
            "Delete" => Self::Delete,
            "SecureDelete" => Self::SecureDelete,
            _ => Self::Trash,
        }
    }
}

impl<'de> serde::Deserialize<'de> for DisposalMode {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = <String as serde::Deserialize>::deserialize(deserializer)?;
        Ok(Self::parse(&text))
    }
}
