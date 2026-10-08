use std::{
    io,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

use crate::{
    model::ReviewState,
    scanner::{self, FileCandidate},
};
use cap_std::fs::{Dir, MetadataExt};

pub trait TrashBackend {
    fn move_to_trash(&mut self, home: &Dir, candidate: &FileCandidate) -> io::Result<()>;
}

#[derive(Default)]
pub struct SystemTrash;

impl TrashBackend for SystemTrash {
    fn move_to_trash(&mut self, home: &Dir, candidate: &FileCandidate) -> io::Result<()> {
        static NEXT_NAME: AtomicU64 = AtomicU64::new(0);
        let (parent, name) = scanner::validated_parent(home, candidate)?;
        let trash_meta = home.symlink_metadata(".Trash")?;
        if trash_meta.file_type().is_symlink()
            || !trash_meta.is_dir()
            || trash_meta.dev() != candidate.identity.device
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Trash is not a verified same-volume directory",
            ));
        }
        let trash = home.open_dir(".Trash")?;
        let opened = trash.metadata(".")?;
        if opened.dev() != trash_meta.dev() || opened.ino() != trash_meta.ino() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Trash changed while opening",
            ));
        }
        let unique = format!(
            "maccare-{}-{}-{}",
            std::process::id(),
            NEXT_NAME.fetch_add(1, Ordering::Relaxed),
            Path::new(&name)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        );
        parent.rename(&name, &trash, unique)
    }
}

#[derive(Clone, Debug, Default)]
pub struct CleanupReport {
    pub moved: usize,
    pub failed: usize,
    pub outcomes: Vec<(std::path::PathBuf, Result<(), String>)>,
}

pub fn move_selected(
    home: &Dir,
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
        let result = scanner::revalidate(home, candidate)
            .and_then(|()| backend.move_to_trash(home, candidate));
        match &result {
            Ok(()) => report.moved += 1,
            Err(_) => report.failed += 1,
        }
        report.outcomes.push((
            candidate.relative_path.clone(),
            result.map_err(|error| error.to_string()),
        ));
    }
    Ok(report)
}
