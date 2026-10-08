use std::path::{Path, PathBuf};

use crate::model::CleanCategory;

/// A fixed, user-scoped directory that Quick Clean may inspect.
#[derive(Clone, Debug)]
pub struct ScanRoot {
    pub path: PathBuf,
    pub category: CleanCategory,
}

/// Derive the only roots Quick Clean accepts from a user's home directory.
pub fn user_roots(home: &Path) -> [ScanRoot; 2] {
    [
        ScanRoot {
            path: home.join("Library/Caches"),
            category: CleanCategory::Caches,
        },
        ScanRoot {
            path: home.join("Library/Logs"),
            category: CleanCategory::Logs,
        },
    ]
}
