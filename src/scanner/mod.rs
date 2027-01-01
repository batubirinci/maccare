pub mod apps;
pub mod browser;
pub mod cache_folders;
pub mod dev_projects;
pub mod disk_map;
pub mod duplicates;
pub mod leftovers;
pub mod orphans;
pub mod photos;
pub mod roots;
pub mod selected;
pub mod trash_probe;
mod tree;

use std::{
    collections::HashSet,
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
    /// Smallest candidate size in bytes (0 = no size filter).
    pub minimum_size: u64,
    /// Folders of the Caches root that are cleaned whole (`cache_folders`), never file by file.
    pub whole_caches: HashSet<PathBuf>,
}
impl ScanConfig {
    pub fn for_home(home: PathBuf, minimum_age: Duration, now: SystemTime) -> Self {
        Self {
            home,
            minimum_age,
            now,
            minimum_size: 0,
            whole_caches: HashSet::new(),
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
    open_verified_chain(path).map(|(dir, _)| dir)
}

/// One step of a verified walk: a directory's (dev, ino) and the name that
/// leads to it from the previous step (`None` for `/`).
pub type ChainStep = ((u64, u64), Option<String>);

/// `open_verified_home` plus the identity of `/`, every ancestor and the
/// target itself, in walk order (last step is the target).
pub fn open_verified_chain(path: &Path) -> std::io::Result<(Dir, Vec<ChainStep>)> {
    if !path.is_absolute() {
        return Err(invalid("home directory must be absolute"));
    }
    let root = Dir::open_ambient_dir("/", ambient_authority())?;
    let meta = root.metadata(".")?;
    let mut chain = vec![((meta.dev(), meta.ino()), None)];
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
                chain.push((
                    (after.dev(), after.ino()),
                    Some(name.to_string_lossy().into_owned()),
                ));
                current = opened;
            }
            Component::ParentDir | Component::Prefix(_) => {
                return Err(invalid("invalid home path component"));
            }
        }
    }
    Ok((current, chain))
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
    root_opener: impl FnMut(&Dir, roots::RootKind) -> std::io::Result<Option<Dir>>,
    emit: impl FnMut(ScanEvent),
) -> ScanResult {
    let kinds = roots::user_roots().map(|root| root.kind);
    scan_kinds_with_opener(config, &kinds, cancelled, root_opener, emit)
}

// Only the Tauri deep scan calls this; egui-only test crates include the scanner without it.
#[allow(dead_code)]
pub fn scan_roots(
    config: &ScanConfig,
    kinds: &[roots::RootKind],
    cancelled: &AtomicBool,
    emit: impl FnMut(ScanEvent),
) -> ScanResult {
    scan_kinds_with_opener(config, kinds, cancelled, open_root, emit)
}

pub fn scan_kinds_with_opener(
    config: &ScanConfig,
    kinds: &[roots::RootKind],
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
    let mut failed_prefixes: Vec<&'static [&'static str]> = Vec::new();
    let mut inspected = 0;
    for &kind in kinds {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        if failed_prefixes
            .iter()
            .any(|prefix| kind.components().starts_with(prefix))
        {
            continue;
        }
        let root_dir = match root_opener(&home, kind) {
            Ok(Some(dir)) => dir,
            Ok(None) => continue,
            Err(error) => {
                failed_prefixes.push(kind.components());
                issues.push(format!("{}: {error}", kind.label()));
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
        // Only the chain from the root to the current folder stays open: one open folder per
        // waiting sibling used up the 256 files launchd grants an app.
        let mut stack = match root_dir.read_dir(".") {
            Ok(entries) => vec![(root_dir, entries, PathBuf::new())],
            Err(error) => {
                issues.push(format!("{}: {error}", kind.label()));
                continue;
            }
        };
        while let Some((directory, entries, relative_dir)) = stack.last_mut() {
            if cancelled.load(Ordering::Relaxed) {
                break;
            }
            let entry = match entries.next() {
                Some(Ok(entry)) => entry,
                Some(Err(error)) => {
                    let place = Path::new(kind.label()).join(relative_dir);
                    issues.push(format!("{}: {error}", place.display()));
                    continue;
                }
                None => {
                    stack.pop();
                    continue;
                }
            };
            inspected += 1;
            emit(ScanEvent::Progress { inspected });
            let name = entry.file_name();
            // Personal roots: hidden entries (.DS_Store, .localized, .git)
            // are never candidates and never descended.
            if kind.is_personal() && name.as_encoded_bytes().first() == Some(&b'.') {
                continue;
            }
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
                if kind
                    .excluded_dirs()
                    .iter()
                    .any(|excluded| relative == Path::new(excluded))
                    || (kind == roots::RootKind::Caches && config.whole_caches.contains(&relative))
                {
                    continue;
                }
                // Personal roots treat any dotted dir as a package
                // (.photoslibrary, .fcpbundle): never move files out of one.
                let is_package = if kind.is_personal() {
                    Path::new(&name).extension().is_some()
                } else {
                    is_app_package(directory, &name)
                };
                if !is_package {
                    let opened = open_listed(directory, &name, metadata.dev(), metadata.ino())
                        .and_then(|child| Ok((child.read_dir(".")?, child)));
                    match opened {
                        Ok((entries, child)) => stack.push((child, entries, relative)),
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
            if metadata.len() >= config.minimum_size
                && config
                    .now
                    .duration_since(modified)
                    .is_ok_and(|age| age >= config.minimum_age)
            {
                candidates.push(FileCandidate {
                    relative_path: relative,
                    root: kind,
                    root_device: root_meta.dev(),
                    root_inode: root_meta.ino(),
                    category: kind.category(),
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

/// Bir `.app` yalnız `Contents` klasörü varsa pakettir: kimliği `.app` ile biten önbellek klasörü
/// (`com.vendor.app`) paket değildir. APFS'te büyük/küçük harf ayrımı yoktur (`Foo.APP` da paket).
fn is_app_package(parent: &Dir, name: &std::ffi::OsStr) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
        && parent
            .symlink_metadata(Path::new(name).join("Contents"))
            .is_ok_and(|contents| contents.is_dir())
}

pub fn open_root(home: &Dir, kind: roots::RootKind) -> std::io::Result<Option<Dir>> {
    open_components(home, kind.components())
}

/// Open a home-relative directory chain without following symlinks or
/// crossing devices. `Ok(None)` when any component is missing.
pub fn open_components(home: &Dir, components: &[&str]) -> std::io::Result<Option<Dir>> {
    let home_device = home.metadata(".")?.dev();
    let mut current = home.try_clone()?;
    for component in components {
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

/// Open a listed subfolder; it must still be the folder (`device`, `inode`) the listing saw.
pub(crate) fn open_listed(
    parent: &Dir,
    name: &std::ffi::OsStr,
    device: u64,
    inode: u64,
) -> std::io::Result<Dir> {
    let opened = parent.open_dir(name)?;
    let metadata = opened.metadata(".")?;
    if (metadata.dev(), metadata.ino()) != (device, inode) {
        return Err(invalid("listed folder changed while opening"));
    }
    Ok(opened)
}

pub fn revalidate(home: &Dir, candidate: &FileCandidate) -> std::io::Result<()> {
    let (parent, name) = open_candidate_parent(home, candidate)?;
    verify_candidate_leaf(&parent, &name, candidate).map(|_| ())
}

/// Space a removed regular file really gives back: nothing while another hard link keeps
/// the data, and never more than its allocated blocks (sparse and compressed files hold
/// less than their length). Reports and statistics use this instead of the logical size.
pub fn reclaimable_bytes(metadata: &cap_std::fs::Metadata) -> u64 {
    if metadata.nlink() > 1 {
        0
    } else {
        held_bytes(metadata)
    }
}

/// What a regular file holds on disk: its length, but never more than its allocated blocks
/// (sparse and compressed files hold less). Hard links are not considered here.
pub fn held_bytes(metadata: &cap_std::fs::Metadata) -> u64 {
    metadata.len().min(metadata.blocks().saturating_mul(512))
}

/// `reclaimable_bytes` of a scanned candidate as it is on disk now (call before the move);
/// falls back to the scanned size when the file cannot be inspected.
// Yalnız Tauri komutları çağırır; scanner'ı o komutlar olmadan derleyen testler için.
#[allow(dead_code)]
pub fn candidate_reclaimable(home: &Dir, candidate: &FileCandidate) -> u64 {
    open_candidate_parent(home, candidate)
        .and_then(|(parent, name)| parent.symlink_metadata(&name))
        .map_or(candidate.identity.size, |metadata| {
            reclaimable_bytes(&metadata)
        })
}

pub fn ensure_same_device(actual: u64, expected: u64) -> std::io::Result<()> {
    if actual == expected {
        Ok(())
    } else {
        Err(invalid("device changed during scan"))
    }
}

pub fn open_candidate_parent(
    home: &Dir,
    candidate: &FileCandidate,
) -> std::io::Result<(Dir, std::ffi::OsString)> {
    let mut current =
        open_root(home, candidate.root)?.ok_or_else(|| invalid("scan root disappeared"))?;
    let root_metadata = current.metadata(".")?;
    if root_metadata.dev() != candidate.root_device || root_metadata.ino() != candidate.root_inode {
        return Err(invalid("scan root changed since scan"));
    }
    let components = candidate.relative_path.components().collect::<Vec<_>>();
    if components.is_empty()
        || components
            .iter()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(invalid("candidate path is invalid"));
    }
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
    let name = components
        .last()
        .ok_or_else(|| invalid("candidate path is empty"))?
        .as_os_str()
        .to_os_string();
    verify_candidate_leaf(&current, &name, candidate)?;
    Ok((current, name))
}

pub fn verify_candidate_leaf(
    parent: &Dir,
    name: &std::ffi::OsStr,
    candidate: &FileCandidate,
) -> std::io::Result<cap_std::fs::Metadata> {
    let metadata = parent.symlink_metadata(name)?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid("candidate changed to a non-regular file"));
    }
    ensure_same_device(metadata.dev(), candidate.identity.device)?;
    let modified: SystemTime = metadata.modified()?.into_std();
    if metadata.len() != candidate.identity.size
        || metadata.ino() != candidate.identity.inode
        || modified != candidate.identity.modified
    {
        return Err(invalid("candidate changed since scan"));
    }
    Ok(metadata)
}

fn invalid(message: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, message)
}
