pub mod roots;

use std::{
    path::{Component, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime},
};

use cap_std::{
    ambient_authority,
    fs::{Dir, MetadataExt},
};

use crate::model::{CleanCategory, ReviewState};

#[derive(Clone, Debug)]
pub struct ScanConfig {
    pub home: PathBuf,
    pub minimum_age: Duration,
    pub now: SystemTime,
}
impl ScanConfig {
    pub fn for_home(home: PathBuf, minimum_age: Duration, now: SystemTime) -> Self {
        Self {
            home,
            minimum_age,
            now,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FileIdentity {
    pub size: u64,
    pub modified: SystemTime,
    pub device: u64,
    pub inode: u64,
}

#[derive(Clone, Debug)]
pub struct FileCandidate {
    pub relative_path: PathBuf,
    pub root: roots::RootKind,
    pub root_device: u64,
    pub root_inode: u64,
    pub identity: FileIdentity,
    pub category: CleanCategory,
}

#[derive(Clone, Debug)]
pub enum ScanEvent {
    Progress { inspected: usize },
    Finished(ScanResult),
}

#[derive(Clone, Debug)]
pub struct ScanResult {
    pub candidates: Vec<FileCandidate>,
    pub review: ReviewState,
    pub issues: Vec<String>,
    pub cancelled: bool,
    pub inspected: usize,
    pub home: Option<Arc<Dir>>,
}

/// Open home by walking from `/` without following any component symlink.
pub fn open_verified_home(path: &Path) -> std::io::Result<Dir> {
    if !path.is_absolute() {
        return Err(invalid("home directory must be absolute"));
    }
    let root = Dir::open_ambient_dir("/", ambient_authority())?;
    let mut current = root;
    for component in path.components() {
        match component {
            Component::RootDir | Component::CurDir => continue,
            Component::Normal(name) => {
                let before = current.symlink_metadata(name)?;
                if before.file_type().is_symlink() || !before.is_dir() {
                    return Err(invalid("home ancestor is not a real directory"));
                }
                let opened = current.open_dir(name)?;
                let after = opened.metadata(".")?;
                if before.dev() != after.dev() || before.ino() != after.ino() {
                    return Err(invalid("home ancestor changed while opening"));
                }
                current = opened;
            }
            Component::ParentDir | Component::Prefix(_) => {
                return Err(invalid("invalid home path component"));
            }
        }
    }
    Ok(current)
}

pub fn scan(
    config: &ScanConfig,
    cancelled: &AtomicBool,
    emit: impl FnMut(ScanEvent),
) -> ScanResult {
    scan_with_root_opener(config, cancelled, open_root, emit)
}

pub fn scan_with_root_opener(
    config: &ScanConfig,
    cancelled: &AtomicBool,
    mut root_opener: impl FnMut(&Dir, roots::RootKind) -> std::io::Result<Option<Dir>>,
    mut emit: impl FnMut(ScanEvent),
) -> ScanResult {
    let home = match open_verified_home(&config.home) {
        Ok(home) => Arc::new(home),
        Err(error) => {
            return ScanResult {
                candidates: Vec::new(),
                review: ReviewState::new(Vec::new()),
                issues: vec![format!("Kullanıcı klasörü açılamadı: {error}")],
                cancelled: cancelled.load(Ordering::Relaxed),
                inspected: 0,
                home: None,
            };
        }
    };
    let mut candidates = Vec::new();
    let mut issues = Vec::new();
    let mut inspected = 0;
    for root in roots::user_roots() {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        let root_dir = match root_opener(&home, root.kind) {
            Ok(Some(dir)) => dir,
            Ok(None) => continue,
            Err(error) => {
                issues.push(format!("{}: {error}", root.kind.label()));
                continue;
            }
        };
        let root_meta = match root_dir.metadata(".") {
            Ok(meta) => meta,
            Err(error) => {
                issues.push(error.to_string());
                continue;
            }
        };
        let mut pending = vec![(root_dir, PathBuf::new())];
        while let Some((directory, relative_dir)) = pending.pop() {
            if cancelled.load(Ordering::Relaxed) {
                break;
            }
            let entries = match directory.read_dir(".") {
                Ok(entries) => entries,
                Err(error) => {
                    issues.push(format!("{}: {error}", relative_dir.display()));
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
                        issues.push(error.to_string());
                        continue;
                    }
                };
                inspected += 1;
                emit(ScanEvent::Progress { inspected });
                let name = entry.file_name();
                let relative = relative_dir.join(&name);
                let metadata = match directory.symlink_metadata(&name) {
                    Ok(meta) => meta,
                    Err(error) => {
                        issues.push(format!("{}: {error}", relative.display()));
                        continue;
                    }
                };
                if metadata.file_type().is_symlink() || metadata.dev() != root_meta.dev() {
                    continue;
                }
                if metadata.is_dir() {
                    if Path::new(&name)
                        .extension()
                        .is_none_or(|extension| extension != "app")
                    {
                        match directory.open_dir(&name) {
                            Ok(child) => {
                                if let Ok(opened_meta) = child.metadata(".")
                                    && opened_meta.dev() == metadata.dev()
                                    && opened_meta.ino() == metadata.ino()
                                {
                                    pending.push((child, relative));
                                }
                            }
                            Err(error) => issues.push(format!("{}: {error}", relative.display())),
                        }
                    }
                    continue;
                }
                if !metadata.is_file() {
                    continue;
                }
                let modified: SystemTime = match metadata.modified() {
                    Ok(value) => value.into_std(),
                    Err(error) => {
                        issues.push(error.to_string());
                        continue;
                    }
                };
                if config
                    .now
                    .duration_since(modified)
                    .is_ok_and(|age| age >= config.minimum_age)
                {
                    candidates.push(FileCandidate {
                        relative_path: relative,
                        root: root.kind,
                        root_device: root_meta.dev(),
                        root_inode: root_meta.ino(),
                        category: root.kind.category(),
                        identity: FileIdentity {
                            size: metadata.len(),
                            modified,
                            device: metadata.dev(),
                            inode: metadata.ino(),
                        },
                    });
                }
            }
        }
    }
    let was_cancelled = cancelled.load(Ordering::Relaxed);
    if was_cancelled {
        candidates.clear();
    }
    let review = ReviewState::new(candidates.clone());
    ScanResult {
        candidates,
        review,
        issues,
        cancelled: was_cancelled,
        inspected,
        home: Some(home),
    }
}

pub fn open_root(home: &Dir, kind: roots::RootKind) -> std::io::Result<Option<Dir>> {
    let home_device = home.metadata(".")?.dev();
    let mut current = home.try_clone()?;
    for component in kind.components() {
        let before = match current.symlink_metadata(component) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        if before.file_type().is_symlink() || !before.is_dir() || before.dev() != home_device {
            return Err(invalid("scan ancestor is not a real directory"));
        }
        let opened = current.open_dir(component)?;
        let after = opened.metadata(".")?;
        if before.dev() != after.dev() || before.ino() != after.ino() || after.dev() != home_device
        {
            return Err(invalid("scan ancestor changed while opening"));
        }
        current = opened;
    }
    Ok(Some(current))
}

pub fn revalidate(home: &Dir, candidate: &FileCandidate) -> std::io::Result<()> {
    let root = open_root(home, candidate.root)?.ok_or_else(|| invalid("scan root disappeared"))?;
    let root_metadata = root.metadata(".")?;
    if root_metadata.dev() != candidate.root_device || root_metadata.ino() != candidate.root_inode {
        return Err(invalid("scan root changed since scan"));
    }
    let mut current = root.try_clone()?;
    let components = candidate.relative_path.components().collect::<Vec<_>>();
    if components.is_empty()
        || components
            .iter()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(invalid("candidate path is invalid"));
    }
    for (index, component) in components.iter().enumerate() {
        let name = component.as_os_str();
        let metadata = current.symlink_metadata(name)?;
        if metadata.file_type().is_symlink()
            || ensure_same_device(metadata.dev(), candidate.identity.device).is_err()
        {
            return Err(invalid("candidate symlink or mount changed"));
        }
        if index + 1 == components.len() {
            let modified: SystemTime = metadata.modified()?.into_std();
            if !metadata.is_file()
                || metadata.len() != candidate.identity.size
                || metadata.ino() != candidate.identity.inode
                || modified != candidate.identity.modified
            {
                return Err(invalid("candidate changed since scan"));
            }
        } else {
            if !metadata.is_dir() {
                return Err(invalid("candidate parent changed"));
            }
            let child = current.open_dir(name)?;
            let opened = child.metadata(".")?;
            if opened.dev() != metadata.dev() || opened.ino() != metadata.ino() {
                return Err(invalid("candidate parent changed while opening"));
            }
            current = child;
        }
    }
    Ok(())
}

pub fn ensure_same_device(actual: u64, expected: u64) -> std::io::Result<()> {
    if actual == expected {
        Ok(())
    } else {
        Err(invalid("device changed during scan"))
    }
}

pub fn validated_parent(
    home: &Dir,
    candidate: &FileCandidate,
) -> std::io::Result<(Dir, std::ffi::OsString)> {
    revalidate(home, candidate)?;
    let mut current =
        open_root(home, candidate.root)?.ok_or_else(|| invalid("scan root disappeared"))?;
    let components = candidate.relative_path.components().collect::<Vec<_>>();
    for component in &components[..components.len() - 1] {
        let name = component.as_os_str();
        let before = current.symlink_metadata(name)?;
        let child = current.open_dir(name)?;
        let after = child.metadata(".")?;
        if before.file_type().is_symlink()
            || before.dev() != after.dev()
            || before.ino() != after.ino()
        {
            return Err(invalid("candidate parent changed while opening"));
        }
        current = child;
    }
    Ok((
        current,
        components
            .last()
            .ok_or_else(|| invalid("candidate path is empty"))?
            .as_os_str()
            .to_os_string(),
    ))
}

fn invalid(message: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, message)
}
