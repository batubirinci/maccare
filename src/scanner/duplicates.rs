use std::{
    collections::HashMap,
    io,
    sync::atomic::{AtomicBool, Ordering},
};

use super::selected::{SelectedFile, SelectedRoot, walk};

#[derive(Clone, Debug)]
pub struct DuplicateGroup {
    pub files: Vec<SelectedFile>,
    pub keep: Option<usize>,
    pub selected: Vec<bool>,
}

#[derive(Clone, Debug)]
pub struct DuplicateResult {
    pub root: SelectedRoot,
    pub groups: Vec<DuplicateGroup>,
    pub issues: Vec<String>,
    pub inspected: usize,
    pub cancelled: bool,
}

impl DuplicateResult {
    /// Return only explicitly selected copies from groups with a distinct keeper.
    pub fn reviewed_files(&self) -> io::Result<Vec<&SelectedFile>> {
        let mut files = Vec::new();
        for group in &self.groups {
            if !group.selected.iter().any(|selected| *selected) {
                continue;
            }
            let keep = group.keep.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "choose a copy to keep")
            })?;
            if keep >= group.files.len()
                || group.selected.get(keep) == Some(&true)
                || group.selected.len() != group.files.len()
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "invalid duplicate selection",
                ));
            }
            files.extend(
                group
                    .files
                    .iter()
                    .zip(&group.selected)
                    .filter_map(|(file, selected)| selected.then_some(file)),
            );
        }
        Ok(files)
    }
}

/// Hash same-size files with bounded streaming reads and group exact digest matches.
pub fn scan(
    root: SelectedRoot,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(usize),
) -> DuplicateResult {
    let walked = walk(&root, cancelled, &mut progress);
    let mut by_size: HashMap<u64, Vec<SelectedFile>> = HashMap::new();
    for file in walked.files {
        by_size.entry(file.identity.size).or_default().push(file);
    }
    let mut issues = walked.issues;
    let mut by_hash: HashMap<(u64, blake3::Hash), Vec<SelectedFile>> = HashMap::new();
    let mut inspected = walked.inspected;
    for (size, files) in by_size {
        if files.len() < 2 {
            continue;
        }
        for file in files {
            if cancelled.load(Ordering::Relaxed) {
                break;
            }
            inspected += 1;
            if inspected.is_multiple_of(64) {
                progress(inspected);
            }
            match hash_file(&root, &file) {
                Ok(hash) => by_hash.entry((size, hash)).or_default().push(file),
                Err(error) => issues.push(format!("{}: {error}", file.relative_path.display())),
            }
        }
    }
    let mut groups = by_hash
        .into_values()
        .filter(|files| files.len() > 1)
        .map(|mut files| {
            files.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
            let selected = vec![false; files.len()];
            DuplicateGroup {
                files,
                keep: None,
                selected,
            }
        })
        .collect::<Vec<_>>();
    groups.sort_by(|a, b| a.files[0].relative_path.cmp(&b.files[0].relative_path));
    let was_cancelled = cancelled.load(Ordering::Relaxed);
    if was_cancelled {
        groups.clear();
    }
    DuplicateResult {
        root,
        groups,
        issues,
        inspected,
        cancelled: was_cancelled,
    }
}

fn hash_file(root: &SelectedRoot, file: &SelectedFile) -> io::Result<blake3::Hash> {
    let mut opened = root.open_file(file)?;
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(&mut opened)?;
    let after = opened.metadata()?;
    if after.len() != file.identity.size || after.modified()?.into_std() != file.identity.modified {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file changed while hashing",
        ));
    }
    Ok(hasher.finalize())
}
