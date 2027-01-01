use std::{
    ffi::{OsStr, OsString},
    io,
    path::{Component, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime},
};

use cap_std::fs::{Dir, MetadataExt};

use super::{FileIdentity, ensure_same_device, open_verified_home};

/// A user-chosen directory held open for the entire review and cleanup flow.
#[derive(Clone, Debug)]
pub struct SelectedRoot {
    pub path: PathBuf,
    pub dir: Arc<Dir>,
    pub device: u64,
    pub inode: u64,
}

impl SelectedRoot {
    /// Open an absolute directory without following symlink components.
    pub fn open(path: &Path) -> io::Result<Self> {
        if path.components().any(|component| match component {
            Component::Normal(name) => is_package(name),
            _ => false,
        }) {
            return Err(invalid("selected folder is inside a package"));
        }
        let dir = open_verified_home(path)?;
        let metadata = dir.metadata(".")?;
        Ok(Self {
            path: path.to_path_buf(),
            dir: Arc::new(dir),
            device: metadata.dev(),
            inode: metadata.ino(),
        })
    }

    /// Space removing this reviewed file gives back, from its metadata now (hard links and
    /// sparse files hold less than the scanned size); falls back to the scanned size.
    // Yalnız Tauri komutları çağırır; scanner'ı o komutlar olmadan derleyen testler için.
    #[allow(dead_code)]
    pub fn reclaimable(&self, file: &SelectedFile) -> u64 {
        self.open_parent(file)
            .and_then(|(parent, name)| parent.symlink_metadata(&name))
            .map_or(file.identity.size, |metadata| {
                super::reclaimable_bytes(&metadata)
            })
    }

    /// Check the retained capability against its originally selected identity.
    pub fn revalidate_identity(&self) -> io::Result<()> {
        let metadata = self.dir.metadata(".")?;
        if metadata.dev() != self.device || metadata.ino() != self.inode {
            return Err(invalid("selected root identity changed"));
        }
        Ok(())
    }

    /// Open a reviewed file through the retained root capability.
    pub fn open_file(&self, file: &SelectedFile) -> io::Result<cap_std::fs::File> {
        let (parent, name) = self.open_parent(file)?;
        verify_leaf(&parent, &name, file)?;
        let opened = parent.open(&name)?;
        let metadata = opened.metadata()?;
        verify_metadata(&metadata, file)?;
        Ok(opened)
    }

    /// Open and verify every parent directory of a reviewed file.
    pub fn open_parent(&self, file: &SelectedFile) -> io::Result<(Dir, OsString)> {
        self.open_parent_of(&file.relative_path)
    }

    /// `open_parent` for any reviewed path below the root.
    pub fn open_parent_of(&self, relative_path: &Path) -> io::Result<(Dir, OsString)> {
        self.revalidate_identity()?;
        let parts = relative_path.components().collect::<Vec<_>>();
        if parts.is_empty()
            || parts
                .iter()
                .any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err(invalid("invalid relative file path"));
        }
        let mut current = self.dir.try_clone()?;
        for part in &parts[..parts.len() - 1] {
            let name = part.as_os_str();
            let before = current.symlink_metadata(name)?;
            if before.file_type().is_symlink() || !before.is_dir() || before.dev() != self.device {
                return Err(invalid("selected file parent changed"));
            }
            let child = current.open_dir(name)?;
            let after = child.metadata(".")?;
            if before.dev() != after.dev() || before.ino() != after.ino() {
                return Err(invalid("selected file parent changed"));
            }
            current = child;
        }
        Ok((
            current,
            parts
                .last()
                .expect("nonempty path")
                .as_os_str()
                .to_os_string(),
        ))
    }
}

#[derive(Clone, Debug)]
pub struct SelectedFile {
    pub relative_path: PathBuf,
    pub identity: FileIdentity,
}

#[derive(Clone, Debug)]
pub struct WalkResult {
    pub files: Vec<SelectedFile>,
    pub issues: Vec<String>,
    pub inspected: usize,
    pub cancelled: bool,
}

/// Recursively collect regular files without leaving the chosen device.
pub fn walk(
    root: &SelectedRoot,
    cancelled: &AtomicBool,
    progress: impl FnMut(usize),
) -> WalkResult {
    walk_with_metadata(root, cancelled, progress, |directory, name| {
        directory.symlink_metadata(name)
    })
}

pub(crate) fn walk_with_metadata(
    root: &SelectedRoot,
    cancelled: &AtomicBool,
    progress: impl FnMut(usize),
    metadata_for: impl FnMut(&Dir, &OsStr) -> io::Result<cap_std::fs::Metadata>,
) -> WalkResult {
    walk_with_metadata_and_open(
        root,
        cancelled,
        progress,
        metadata_for,
        |directory, name| directory.open_dir(name),
    )
}

pub(crate) fn walk_with_metadata_and_open(
    root: &SelectedRoot,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(usize),
    mut metadata_for: impl FnMut(&Dir, &OsStr) -> io::Result<cap_std::fs::Metadata>,
    mut open_directory: impl FnMut(&Dir, &OsStr) -> io::Result<Dir>,
) -> WalkResult {
    let mut result = WalkResult {
        files: Vec::new(),
        issues: Vec::new(),
        inspected: 0,
        cancelled: false,
    };
    let mut stack = match root.dir.try_clone().and_then(|dir| {
        let entries = dir.read_dir(".")?;
        Ok(vec![(dir, entries, PathBuf::new())])
    }) {
        Ok(stack) => stack,
        Err(error) => {
            result.issues.push(error.to_string());
            return result;
        }
    };
    while !stack.is_empty() {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        let Some(entry) = stack.last_mut().and_then(|(_, entries, _)| entries.next()) else {
            stack.pop();
            continue;
        };
        let (directory, _, prefix) = stack.last().expect("nonempty traversal stack");
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                result.issues.push(error.to_string());
                continue;
            }
        };
        result.inspected += 1;
        if result.inspected == 1 || result.inspected.is_multiple_of(64) {
            progress(result.inspected);
        }
        let name = entry.file_name();
        let relative = prefix.join(&name);
        let metadata = match metadata_for(directory, &name) {
            Ok(meta) => meta,
            Err(error) => {
                result
                    .issues
                    .push(format!("{}: {error}", relative.display()));
                continue;
            }
        };
        if metadata.file_type().is_symlink() || metadata.dev() != root.device {
            continue;
        }
        if metadata.is_dir() {
            if is_package(&name) {
                continue;
            }
            match open_directory(directory, &name) {
                Ok(child) => match child.metadata(".") {
                    Ok(opened)
                        if opened.dev() == metadata.dev() && opened.ino() == metadata.ino() =>
                    {
                        match child.read_dir(".") {
                            Ok(entries) => stack.push((child, entries, relative)),
                            Err(error) => result
                                .issues
                                .push(format!("{}: {error}", relative.display())),
                        }
                    }
                    Ok(_) => result
                        .issues
                        .push(format!("{}: directory changed", relative.display())),
                    Err(error) => result
                        .issues
                        .push(format!("{}: {error}", relative.display())),
                },
                Err(error) => result
                    .issues
                    .push(format!("{}: {error}", relative.display())),
            }
            continue;
        }
        if !metadata.is_file() {
            continue;
        }
        match metadata.modified() {
            Ok(modified) => result.files.push(SelectedFile {
                relative_path: relative,
                identity: FileIdentity {
                    size: metadata.len(),
                    modified: modified.into_std(),
                    device: metadata.dev(),
                    inode: metadata.ino(),
                },
            }),
            Err(error) => result
                .issues
                .push(format!("{}: {error}", relative.display())),
        }
    }
    result.cancelled = cancelled.load(Ordering::Relaxed);
    if result.cancelled {
        result.files.clear();
    }
    result
}

/// Candidate large or old files in a locally synced or ordinary folder.
pub fn scan_clutter(
    root: SelectedRoot,
    minimum_size: u64,
    minimum_age: Duration,
    now: SystemTime,
    cancelled: &AtomicBool,
    progress: impl FnMut(usize),
) -> ClutterResult {
    let walked = walk(&root, cancelled, progress);
    let files = walked
        .files
        .into_iter()
        .filter(|file| {
            file.identity.size >= minimum_size
                || now
                    .duration_since(file.identity.modified)
                    .is_ok_and(|age| age >= minimum_age)
        })
        .collect::<Vec<_>>();
    let selected = vec![false; files.len()];
    ClutterResult {
        root,
        files,
        selected,
        issues: walked.issues,
        inspected: walked.inspected,
        cancelled: walked.cancelled,
    }
}

#[derive(Clone, Debug)]
pub struct ClutterResult {
    pub root: SelectedRoot,
    pub files: Vec<SelectedFile>,
    pub selected: Vec<bool>,
    pub issues: Vec<String>,
    pub inspected: usize,
    pub cancelled: bool,
}

pub fn verify_leaf(
    parent: &Dir,
    name: &OsStr,
    file: &SelectedFile,
) -> io::Result<cap_std::fs::Metadata> {
    let metadata = parent.symlink_metadata(name)?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid("selected file is no longer regular"));
    }
    verify_metadata(&metadata, file)?;
    Ok(metadata)
}

fn verify_metadata(metadata: &cap_std::fs::Metadata, file: &SelectedFile) -> io::Result<()> {
    ensure_same_device(metadata.dev(), file.identity.device)?;
    let modified: SystemTime = metadata.modified()?.into_std();
    if metadata.ino() != file.identity.inode
        || metadata.len() != file.identity.size
        || modified != file.identity.modified
    {
        return Err(invalid("selected file changed since scan"));
    }
    Ok(())
}

pub(crate) fn is_package(name: &OsStr) -> bool {
    Path::new(name).extension().is_some_and(|extension| {
        matches!(
            extension
                .to_str()
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str(),
            "app" | "bundle" | "framework" | "plugin" | "appex" | "photoslibrary"
        )
    })
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
