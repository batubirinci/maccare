use std::{
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::SystemTime,
};

use cap_std::fs::{Dir, MetadataExt};

use super::selected::SelectedRoot;

const MAX_DEPTH: usize = 64;
// Bir paketin boyu bu kadar girdiye kadar eksiksiz sayılır (yardımcının boyut yürüyüşüyle aynı sınır);
// yürüyüş iptal edilebilir ve ilerleme bildirir, sınır yalnız kaçak bir döngüye karşıdır.
const MAX_ENTRIES: usize = 2_000_000;

/// Identity and approximate logical size of one complete application bundle.
#[derive(Clone, Debug)]
pub struct AppBundle {
    pub relative_path: PathBuf,
    pub device: u64,
    pub inode: u64,
    pub modified: SystemTime,
    pub logical_bytes: u64,
    pub complete: bool,
}

#[derive(Clone, Debug)]
pub struct AppScanResult {
    pub root: SelectedRoot,
    pub bundles: Vec<AppBundle>,
    pub selected: Vec<bool>,
    pub issues: Vec<String>,
    pub inspected: usize,
    pub cancelled: bool,
}

/// Inventory only immediate `.app` directories of a user-chosen folder.
pub fn scan(
    root: SelectedRoot,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(usize),
) -> AppScanResult {
    let mut result = AppScanResult {
        root,
        bundles: Vec::new(),
        selected: Vec::new(),
        issues: Vec::new(),
        inspected: 0,
        cancelled: false,
    };
    let entries = match result.root.dir.read_dir(".") {
        Ok(entries) => entries,
        Err(error) => {
            result.issues.push(error.to_string());
            return result;
        }
    };
    for entry in entries {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        result.inspected += 1;
        if result.inspected == 1 || result.inspected.is_multiple_of(16) {
            progress(result.inspected);
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                result.issues.push(error.to_string());
                continue;
            }
        };
        let name = entry.file_name();
        if Path::new(&name).extension() != Some(std::ffi::OsStr::new("app")) {
            continue;
        }
        match inspect_bundle(
            &result.root,
            &name,
            cancelled,
            &mut result.inspected,
            &mut progress,
        ) {
            Ok(bundle) => {
                result.bundles.push(bundle);
                result.selected.push(false);
            }
            Err(error) => result
                .issues
                .push(format!("{}: {error}", name.to_string_lossy())),
        }
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
    }
    result.cancelled = cancelled.load(Ordering::Relaxed);
    result
}

fn inspect_bundle(
    root: &SelectedRoot,
    name: &std::ffi::OsStr,
    cancelled: &AtomicBool,
    inspected: &mut usize,
    progress: &mut impl FnMut(usize),
) -> io::Result<AppBundle> {
    let before = root.dir.symlink_metadata(name)?;
    if before.file_type().is_symlink() || !before.is_dir() || before.dev() != root.device {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "bundle is not a same-device directory",
        ));
    }
    let opened = root.dir.open_dir(name)?;
    let after = opened.metadata(".")?;
    if before.dev() != after.dev() || before.ino() != after.ino() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "bundle changed while opening",
        ));
    }
    let (logical_bytes, complete) = estimate(opened, root.device, cancelled, inspected, progress);
    Ok(AppBundle {
        relative_path: PathBuf::from(name),
        device: before.dev(),
        inode: before.ino(),
        modified: before.modified()?.into_std(),
        logical_bytes,
        complete,
    })
}

pub(super) fn estimate(
    bundle: Dir,
    device: u64,
    cancelled: &AtomicBool,
    inspected: &mut usize,
    progress: &mut impl FnMut(usize),
) -> (u64, bool) {
    let entries = match bundle.read_dir(".") {
        Ok(entries) => entries,
        Err(_) => return (0, false),
    };
    let mut stack = vec![(bundle, entries)];
    let (mut total, mut complete, mut walked) = (0u64, true, 0usize);
    while !stack.is_empty() {
        if cancelled.load(Ordering::Relaxed) {
            return (total, false);
        }
        let Some(entry) = stack.last_mut().and_then(|(_, entries)| entries.next()) else {
            stack.pop();
            continue;
        };
        let directory = &stack.last().expect("nonempty traversal stack").0;
        walked += 1;
        *inspected = (*inspected).saturating_add(1);
        if *inspected == 1 || (*inspected).is_multiple_of(16) {
            progress(*inspected);
        }
        if walked > MAX_ENTRIES {
            return (total, false);
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => {
                complete = false;
                continue;
            }
        };
        let name = entry.file_name();
        let metadata = match directory.symlink_metadata(&name) {
            Ok(metadata) => metadata,
            Err(_) => {
                complete = false;
                continue;
            }
        };
        if metadata.file_type().is_symlink() || metadata.dev() != device {
            complete = false;
            continue;
        }
        if metadata.is_file() {
            total = total.saturating_add(metadata.len());
            continue;
        }
        if metadata.is_dir() {
            if stack.len() > MAX_DEPTH {
                complete = false;
                continue;
            }
            match directory.open_dir(&name) {
                Ok(child) => match child.metadata(".") {
                    Ok(opened)
                        if opened.dev() == metadata.dev() && opened.ino() == metadata.ino() =>
                    {
                        match child.read_dir(".") {
                            Ok(entries) => stack.push((child, entries)),
                            Err(_) => complete = false,
                        }
                    }
                    _ => complete = false,
                },
                Err(_) => complete = false,
            }
        }
    }
    (total, complete)
}

/// Verify the retained root and whole bundle before an exclusive Trash move.
pub fn verify_bundle(root: &SelectedRoot, bundle: &AppBundle) -> io::Result<()> {
    root.revalidate_identity()?;
    let components = bundle.relative_path.components().collect::<Vec<_>>();
    if components.len() != 1
        || !matches!(components[0], std::path::Component::Normal(_))
        || bundle.relative_path.extension() != Some(std::ffi::OsStr::new("app"))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid bundle path",
        ));
    }
    let metadata = root.dir.symlink_metadata(&bundle.relative_path)?;
    if metadata.file_type().is_symlink()
        || !metadata.is_dir()
        || metadata.dev() != bundle.device
        || metadata.ino() != bundle.inode
        || metadata.modified()?.into_std() != bundle.modified
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "bundle changed since scan",
        ));
    }
    Ok(())
}
