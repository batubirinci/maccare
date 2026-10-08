#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RootKind {
    Caches,
    Logs,
}

impl RootKind {
    pub const fn category(self) -> CleanCategory {
        match self {
            Self::Caches => CleanCategory::Caches,
            Self::Logs => CleanCategory::Logs,
        }
    }
    pub const fn components(self) -> [&'static str; 2] {
        [
            "Library",
            match self {
                Self::Caches => "Caches",
                Self::Logs => "Logs",
            },
        ]
    }
    pub const fn label(self) -> &'static str {
        match self {
            Self::Caches => "Önbellekler",
            Self::Logs => "Günlükler",
        }
    }
}

pub struct ScanRoot {
    pub kind: RootKind,
}
pub const fn user_roots() -> [ScanRoot; 2] {
    [
        ScanRoot {
            kind: RootKind::Caches,
        },
        ScanRoot {
            kind: RootKind::Logs,
        },
    ]
}
use crate::model::CleanCategory;
