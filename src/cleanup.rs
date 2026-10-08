use std::{io, path::Path};

use crate::{model::ReviewState, scanner};

/// Adapter for moving a reviewed file to the system Trash.
pub trait TrashBackend {
    fn move_to_trash(&mut self, path: &Path) -> io::Result<()>;
}

/// Production Trash adapter.
#[derive(Default)]
pub struct SystemTrash;

impl TrashBackend for SystemTrash {
    fn move_to_trash(&mut self, path: &Path) -> io::Result<()> {
        trash::delete(path).map_err(|error| io::Error::other(error.to_string()))
    }
}

/// Per-item outcome for a confirmed cleanup.
#[derive(Clone, Debug, Default)]
pub struct CleanupReport {
    pub moved: usize,
    pub failed: usize,
    pub outcomes: Vec<(std::path::PathBuf, Result<(), String>)>,
}

/// Revalidate and move selected candidates to Trash after explicit confirmation.
pub fn move_selected(
    review: &ReviewState,
    backend: &mut impl TrashBackend,
) -> io::Result<CleanupReport> {
    if !review.confirmed {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "cleanup requires confirmation",
        ));
    }
    let mut report = CleanupReport::default();
    for (candidate, selected) in review.candidates.iter().zip(&review.selected) {
        if !selected {
            continue;
        }
        let result =
            scanner::revalidate(candidate).and_then(|()| backend.move_to_trash(&candidate.path));
        match &result {
            Ok(()) => report.moved += 1,
            Err(_) => report.failed += 1,
        }
        report.outcomes.push((
            candidate.path.clone(),
            result.map_err(|error| error.to_string()),
        ));
    }
    Ok(report)
}
