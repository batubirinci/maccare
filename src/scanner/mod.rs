pub mod roots;

use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, SystemTime},
};

use crate::model::{CleanCategory, ReviewState};

/// Explicit scan boundary and age threshold.
#[derive(Clone, Debug)]
pub struct ScanConfig {
    pub home: PathBuf,
    pub minimum_age: Duration,
    pub now: SystemTime,
}

impl ScanConfig {
    /// Build a scan for the fixed cache and log roots under `home`.
    pub fn for_home(home: PathBuf, minimum_age: Duration, now: SystemTime) -> Self {
        Self {
            home,
            minimum_age,
            now,
        }
    }
}

/// Metadata captured at scan time for revalidation before Trash.
#[derive(Clone, Debug)]
pub struct FileCandidate {
    pub path: PathBuf,
    pub root: PathBuf,
    pub category: CleanCategory,
    pub size: u64,
    pub modified: SystemTime,
    pub device: u64,
    pub inode: u64,
}

/// Progress and recoverable errors emitted while scanning.
#[derive(Clone, Debug)]
pub enum ScanEvent {
    Progress { inspected: usize },
    Issue { path: PathBuf, message: String },
    Finished(ScanResult),
}

/// Complete read-only scan result.
#[derive(Clone, Debug)]
pub struct ScanResult {
    pub candidates: Vec<FileCandidate>,
    pub review: ReviewState,
    pub issues: Vec<String>,
    pub cancelled: bool,
    pub inspected: usize,
}

/// Enumerate old regular files in the two explicit user roots.
pub fn scan(
    config: &ScanConfig,
    cancelled: &AtomicBool,
    mut emit: impl FnMut(ScanEvent),
) -> ScanResult {
    let mut candidates = Vec::new();
    let mut issues = Vec::new();
    let mut inspected = 0;
    for root in roots::user_roots(&config.home) {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        let root_metadata = match fs::symlink_metadata(&root.path) {
            Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => metadata,
            Ok(_) => {
                issues.push(format!("Geçersiz kök: {}", root.path.display()));
                continue;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                issues.push(format!("{}: {error}", root.path.display()));
                continue;
            }
        };
        let mut pending = vec![root.path.clone()];
        while let Some(directory) = pending.pop() {
            if cancelled.load(Ordering::Relaxed) {
                break;
            }
            let entries = match fs::read_dir(&directory) {
                Ok(entries) => entries,
                Err(error) => {
                    issues.push(format!("{}: {error}", directory.display()));
                    continue;
                }
            };
            for entry in entries {
                if cancelled.load(Ordering::Relaxed) {
                    break;
                }
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(error) => {
                        issues.push(format!("Dizin girdisi: {error}"));
                        continue;
                    }
                };
                inspected += 1;
                emit(ScanEvent::Progress { inspected });
                let path = entry.path();
                let metadata = match fs::symlink_metadata(&path) {
                    Ok(metadata) => metadata,
                    Err(error) => {
                        issues.push(format!("{}: {error}", path.display()));
                        continue;
                    }
                };
                if metadata.file_type().is_symlink() || metadata.dev() != root_metadata.dev() {
                    continue;
                }
                if metadata.is_dir() {
                    if path.extension().is_none_or(|extension| extension != "app") {
                        pending.push(path);
                    }
                    continue;
                }
                if !metadata.is_file() {
                    continue;
                }
                let modified = match metadata.modified() {
                    Ok(modified) => modified,
                    Err(error) => {
                        issues.push(format!("{}: {error}", path.display()));
                        continue;
                    }
                };
                if config
                    .now
                    .duration_since(modified)
                    .is_ok_and(|age| age >= config.minimum_age)
                {
                    candidates.push(FileCandidate {
                        path,
                        root: root.path.clone(),
                        category: root.category,
                        size: metadata.len(),
                        modified,
                        device: metadata.dev(),
                        inode: metadata.ino(),
                    });
                }
            }
        }
    }
    let was_cancelled = cancelled.load(Ordering::Relaxed);
    if was_cancelled {
        candidates.clear();
    }
    for issue in &issues {
        emit(ScanEvent::Issue {
            path: PathBuf::new(),
            message: issue.clone(),
        });
    }
    let review = ReviewState::new(candidates.clone());
    ScanResult {
        candidates,
        review,
        issues,
        cancelled: was_cancelled,
        inspected,
    }
}

/// Verify a candidate still points to the same regular file beneath its original root.
pub fn revalidate(candidate: &FileCandidate) -> std::io::Result<()> {
    let relative = candidate.path.strip_prefix(&candidate.root).map_err(|_| {
        std::io::Error::new(std::io::ErrorKind::InvalidData, "path escaped scan root")
    })?;
    if relative.as_os_str().is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "root is not a file",
        ));
    }
    let mut current = candidate.root.clone();
    verify_directory(&current, candidate.device)?;
    for component in relative.components() {
        current.push(component);
        let metadata = fs::symlink_metadata(&current)?;
        if metadata.file_type().is_symlink() || metadata.dev() != candidate.device {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "symlink or mount changed",
            ));
        }
        if current != candidate.path && !metadata.is_dir() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "parent is not a directory",
            ));
        }
    }
    let metadata = fs::symlink_metadata(&candidate.path)?;
    if !metadata.is_file()
        || metadata.len() != candidate.size
        || metadata.ino() != candidate.inode
        || metadata.modified()? != candidate.modified
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "file changed since scan",
        ));
    }
    Ok(())
}

fn verify_directory(path: &Path, device: u64) -> std::io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() || metadata.dev() != device {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "scan root changed",
        ));
    }
    Ok(())
}
