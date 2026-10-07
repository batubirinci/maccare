/// Screens available from the main navigation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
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

    /// Return the symbol shown beside the visible navigation title.
    pub const fn icon(self) -> &'static str {
        match self {
            Self::Overview => "⌂",
            Self::QuickClean => "✦",
            Self::JunkFiles => "▤",
            Self::Browser => "◎",
            Self::Duplicates => "▣",
            Self::Photos => "▧",
            Self::Applications => "▦",
            Self::Startup => "↗",
            Self::System => "◉",
            Self::Statistics => "▥",
            Self::Settings => "⚙",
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
