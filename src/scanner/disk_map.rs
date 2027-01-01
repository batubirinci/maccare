//! Disk Haritası tarayıcısı: seçilen kökün altındaki her klasör ve dosyanın
//! mantıksal/ayrılmış boyutunu ağaç olarak toplar.
//!
//! Güvenlik: yetenek-göreli gezinme (`cap_std`), symlink izlenmez, aygıt sınırı
//! geçilmez, paketler (`.app` vb.) yalnız boyut için salt-okunur gezilir ve
//! yaprak olur. Hiçbir şey yazılmaz.
// Yalnız Disk Haritası komutları kullanır; `#[path]` ile dahil eden UI test
// crate'leri bu modülü hiç çağırmaz (bkz. `scanner::browser`).
#![allow(dead_code)]

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::SystemTime,
};

use cap_std::fs::{Dir, MetadataExt, ReadDir};
use serde::{Deserialize, Serialize};

use super::selected::{SelectedRoot, is_package};

pub mod known_places;

/// Dizin başına tek tek listelenen dosya sayısı; kalanı `Folded` düğümde toplanır.
pub const FILES_PER_DIR: usize = 200;
/// İlerleme bildirimi sıklığı (girdi sayısı).
pub const PROGRESS_EVERY: u64 = 256;
/// Paket içi gezinme derinlik sınırı.
const PACKAGE_MAX_DEPTH: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeKind {
    Dir,
    File,
    Package,
    Folded,
}

#[derive(Clone, Debug)]
pub struct DiskNode {
    pub name: String,
    pub kind: NodeKind,
    pub logical: u64,
    pub allocated: u64,
    /// Space that really comes back when this node goes away (see
    /// `scanner::reclaimable_bytes`), summed over its files. Hard-linked files count
    /// 0 even when every link lies inside the node: an under-report, never an over-claim.
    pub reclaimable: u64,
    pub files: u64,
    pub dirs: u64,
    pub device: u64,
    pub inode: u64,
    pub modified: Option<SystemTime>,
    pub folded_count: u64,
    pub children: Vec<DiskNode>,
}

impl DiskNode {
    pub fn new(name: String, kind: NodeKind, device: u64, inode: u64) -> Self {
        Self {
            name,
            kind,
            logical: 0,
            allocated: 0,
            reclaimable: 0,
            files: 0,
            dirs: 0,
            device,
            inode,
            modified: None,
            folded_count: 0,
            children: Vec::new(),
        }
    }

    fn sort_children(&mut self) {
        self.children.sort_by(|a, b| {
            b.allocated
                .cmp(&a.allocated)
                .then_with(|| b.logical.cmp(&a.logical))
                .then_with(|| a.name.cmp(&b.name))
        });
    }

    /// Children largest first; files beyond `FILES_PER_DIR` folded into one node.
    fn finalize(&mut self) {
        self.sort_children();
        let file_count = self
            .children
            .iter()
            .filter(|c| c.kind == NodeKind::File)
            .count();
        if file_count <= FILES_PER_DIR {
            return;
        }
        let mut folded = DiskNode::new(String::new(), NodeKind::Folded, self.device, 0);
        let mut kept = Vec::with_capacity(FILES_PER_DIR + 8);
        let mut seen_files = 0;
        for child in self.children.drain(..) {
            if child.kind == NodeKind::File {
                seen_files += 1;
                if seen_files > FILES_PER_DIR {
                    folded.logical += child.logical;
                    folded.allocated += child.allocated;
                    folded.reclaimable += child.reclaimable;
                    folded.files += 1;
                    folded.folded_count += 1;
                    continue;
                }
            }
            kept.push(child);
        }
        folded.name = format!("… diğer {} dosya", folded.folded_count);
        kept.push(folded);
        self.children = kept;
        self.sort_children();
    }

    /// Resolve a descendant by name segments (folded nodes are not addressable).
    pub fn find(&self, segments: &[String]) -> Option<&DiskNode> {
        let mut node = self;
        for segment in segments {
            node = node
                .children
                .iter()
                .find(|c| c.kind != NodeKind::Folded && &c.name == segment)?;
        }
        Some(node)
    }

    /// Remove a descendant and subtract its totals from every ancestor.
    pub fn remove(&mut self, segments: &[String]) -> Option<DiskNode> {
        let (first, rest) = segments.split_first()?;
        let index = self
            .children
            .iter()
            .position(|c| c.kind != NodeKind::Folded && &c.name == first)?;
        let removed = if rest.is_empty() {
            self.children.remove(index)
        } else {
            self.children[index].remove(rest)?
        };
        self.logical = self.logical.saturating_sub(removed.logical);
        self.allocated = self.allocated.saturating_sub(removed.allocated);
        self.reclaimable = self.reclaimable.saturating_sub(removed.reclaimable);
        self.files = self.files.saturating_sub(removed.files);
        let own_dir = u64::from(matches!(removed.kind, NodeKind::Dir | NodeKind::Package));
        self.dirs = self.dirs.saturating_sub(removed.dirs + own_dir);
        Some(removed)
    }
}

#[derive(Clone, Debug)]
pub struct Progress {
    pub entries: u64,
    pub bytes: u64,
    pub current: String,
}

#[derive(Clone, Debug)]
pub struct DiskTree {
    pub root: DiskNode,
    pub issues: Vec<String>,
    /// Var olan ama (tümüyle) okunamayan klasörler, köke göre adlarıyla: boyutları eksiktir.
    pub unreadable: Vec<Vec<String>>,
    pub entries: u64,
    pub cancelled: bool,
}

impl DiskTree {
    /// Remove a cleaned item from the tree, and with it the unreadable folders it took along.
    pub fn remove(&mut self, segments: &[String]) -> Option<DiskNode> {
        let removed = self.root.remove(segments)?;
        self.unreadable.retain(|path| !path.starts_with(segments));
        Some(removed)
    }
}

/// Names of a root-relative path, as the tree spells them.
fn names_of(relative: &Path) -> Vec<String> {
    relative
        .iter()
        .map(|name| name.to_string_lossy().into_owned())
        .collect()
}

struct Frame {
    dir: Dir,
    entries: ReadDir,
    node: DiskNode,
    relative: PathBuf,
}

fn modified_of(metadata: &cap_std::fs::Metadata) -> Option<SystemTime> {
    metadata.modified().ok().map(|time| time.into_std())
}

fn allocated_of(metadata: &cap_std::fs::Metadata) -> u64 {
    metadata.blocks().saturating_mul(512)
}

/// Pop the deepest frame, finalize it and fold it into its parent (or the slot).
fn pop_frame(stack: &mut Vec<Frame>, root_slot: &mut Option<DiskNode>) {
    let Some(mut finished) = stack.pop() else {
        return;
    };
    finished.node.finalize();
    match stack.last_mut() {
        Some(parent) => {
            parent.node.logical += finished.node.logical;
            parent.node.allocated += finished.node.allocated;
            parent.node.reclaimable += finished.node.reclaimable;
            parent.node.files += finished.node.files;
            parent.node.dirs += finished.node.dirs + 1;
            parent.node.children.push(finished.node);
        }
        None => *root_slot = Some(finished.node),
    }
}

/// Size-only, read-only traversal of a package (`.app`, `.photoslibrary`, …).
/// Returns false when part of it could not be read, so its size is a lower bound.
#[allow(clippy::too_many_arguments)]
fn sum_package(
    dir: &Dir,
    device: u64,
    node: &mut DiskNode,
    seen_links: &mut HashSet<(u64, u64)>,
    cancelled: &AtomicBool,
    issues: &mut Vec<String>,
    entries_seen: &mut u64,
    depth: usize,
) -> bool {
    if depth > PACKAGE_MAX_DEPTH {
        return false;
    }
    let read = match dir.read_dir(".") {
        Ok(read) => read,
        Err(error) => {
            issues.push(format!("{}: {error}", node.name));
            return false;
        }
    };
    let mut complete = true;
    for entry in read {
        if cancelled.load(Ordering::Relaxed) {
            return complete;
        }
        let Ok(entry) = entry else {
            complete = false;
            continue;
        };
        let name = entry.file_name();
        let meta = match dir.symlink_metadata(&name) {
            Ok(meta) => meta,
            Err(error) => {
                complete &= error.kind() == std::io::ErrorKind::NotFound;
                continue;
            }
        };
        *entries_seen += 1;
        if meta.file_type().is_symlink() || meta.dev() != device {
            continue;
        }
        if meta.is_dir() {
            if let Ok(child) = dir.open_dir(&name)
                && let Ok(opened) = child.metadata(".")
                && opened.dev() == meta.dev()
                && opened.ino() == meta.ino()
            {
                complete &= sum_package(
                    &child,
                    device,
                    node,
                    seen_links,
                    cancelled,
                    issues,
                    entries_seen,
                    depth + 1,
                );
            } else {
                complete = false;
            }
        } else if meta.is_file() {
            if meta.nlink() > 1 && !seen_links.insert((meta.dev(), meta.ino())) {
                continue;
            }
            node.files += 1;
            node.logical += meta.len();
            node.allocated += allocated_of(&meta);
            node.reclaimable += super::reclaimable_bytes(&meta);
        }
    }
    complete
}

/// Build the size tree under `root`. Never follows symlinks, never crosses the
/// root's device, never writes.
pub fn scan_tree(
    root: &SelectedRoot,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(&Progress),
) -> DiskTree {
    let root_name = root
        .path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| root.path.display().to_string());
    let mut issues = Vec::new();
    let mut unreadable: Vec<Vec<String>> = Vec::new();
    let mut seen_links: HashSet<(u64, u64)> = HashSet::new();
    let mut entries_seen: u64 = 0;
    let mut bytes_seen: u64 = 0;
    let mut root_slot: Option<DiskNode> = None;
    let mut stack: Vec<Frame> = Vec::new();
    let root_node = DiskNode::new(root_name.clone(), NodeKind::Dir, root.device, root.inode);
    match root.dir.try_clone().and_then(|dir| {
        let entries = dir.read_dir(".")?;
        Ok((dir, entries))
    }) {
        Ok((dir, entries)) => stack.push(Frame {
            dir,
            entries,
            node: root_node,
            relative: PathBuf::new(),
        }),
        Err(error) => {
            issues.push(error.to_string());
            return DiskTree {
                root: root_node,
                issues,
                unreadable: vec![Vec::new()],
                entries: 0,
                cancelled: false,
            };
        }
    }
    loop {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        let next = match stack.last_mut() {
            Some(frame) => frame.entries.next(),
            None => break,
        };
        let Some(entry) = next else {
            pop_frame(&mut stack, &mut root_slot);
            continue;
        };
        let mut new_frame: Option<Frame> = None;
        {
            let frame = stack.last_mut().expect("frame");
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    issues.push(format!("{}: {error}", frame.relative.display()));
                    unreadable.push(names_of(&frame.relative));
                    continue;
                }
            };
            let name = entry.file_name();
            let relative = frame.relative.join(&name);
            let metadata = match frame.dir.symlink_metadata(&name) {
                Ok(meta) => meta,
                Err(error) => {
                    issues.push(format!("{}: {error}", relative.display()));
                    // Bu arada silinen öğe boyutu eksik bırakmaz.
                    if error.kind() != std::io::ErrorKind::NotFound {
                        unreadable.push(names_of(&frame.relative));
                    }
                    continue;
                }
            };
            entries_seen += 1;
            if entries_seen.is_multiple_of(PROGRESS_EVERY) {
                progress(&Progress {
                    entries: entries_seen,
                    bytes: bytes_seen,
                    current: frame.relative.display().to_string(),
                });
            }
            if metadata.file_type().is_symlink() || metadata.dev() != root.device {
                continue;
            }
            let display = name.to_string_lossy().into_owned();
            if metadata.is_dir() {
                if is_package(&name) {
                    match frame.dir.open_dir(&name) {
                        Ok(package_dir) => {
                            let mut node = DiskNode::new(
                                display,
                                NodeKind::Package,
                                metadata.dev(),
                                metadata.ino(),
                            );
                            node.modified = modified_of(&metadata);
                            if !sum_package(
                                &package_dir,
                                root.device,
                                &mut node,
                                &mut seen_links,
                                cancelled,
                                &mut issues,
                                &mut entries_seen,
                                0,
                            ) {
                                unreadable.push(names_of(&relative));
                            }
                            bytes_seen += node.allocated;
                            frame.node.logical += node.logical;
                            frame.node.allocated += node.allocated;
                            frame.node.reclaimable += node.reclaimable;
                            frame.node.files += node.files;
                            frame.node.dirs += 1;
                            frame.node.children.push(node);
                        }
                        Err(error) => {
                            issues.push(format!("{}: {error}", relative.display()));
                            unreadable.push(names_of(&relative));
                        }
                    }
                    continue;
                }
                let opened = frame.dir.open_dir(&name).and_then(|child| {
                    let meta = child.metadata(".")?;
                    if (meta.dev(), meta.ino()) != (metadata.dev(), metadata.ino()) {
                        return Err(std::io::Error::other("dizin değişti"));
                    }
                    let entries = child.read_dir(".")?;
                    Ok((child, entries))
                });
                match opened {
                    Ok((dir, entries)) => {
                        let mut node =
                            DiskNode::new(display, NodeKind::Dir, metadata.dev(), metadata.ino());
                        node.modified = modified_of(&metadata);
                        new_frame = Some(Frame {
                            dir,
                            entries,
                            node,
                            relative,
                        });
                    }
                    Err(error) => {
                        issues.push(format!("{}: {error}", relative.display()));
                        unreadable.push(names_of(&relative));
                    }
                }
            } else if metadata.is_file() {
                if metadata.nlink() > 1 && !seen_links.insert((metadata.dev(), metadata.ino())) {
                    continue;
                }
                let mut node =
                    DiskNode::new(display, NodeKind::File, metadata.dev(), metadata.ino());
                node.logical = metadata.len();
                node.allocated = allocated_of(&metadata);
                node.reclaimable = super::reclaimable_bytes(&metadata);
                node.files = 1;
                node.modified = modified_of(&metadata);
                bytes_seen += node.allocated;
                frame.node.logical += node.logical;
                frame.node.allocated += node.allocated;
                frame.node.reclaimable += node.reclaimable;
                frame.node.files += 1;
                frame.node.children.push(node);
            }
        }
        if let Some(frame) = new_frame {
            stack.push(frame);
        }
    }
    let was_cancelled = cancelled.load(Ordering::Relaxed);
    while !stack.is_empty() {
        pop_frame(&mut stack, &mut root_slot);
    }
    let root_node = root_slot
        .unwrap_or_else(|| DiskNode::new(root_name, NodeKind::Dir, root.device, root.inode));
    DiskTree {
        root: root_node,
        issues,
        unreadable,
        entries: entries_seen,
        cancelled: was_cancelled,
    }
}

/// `((allocated, logical), name path, index into the candidate list)`.
type TopEntry = ((u64, u64), Vec<String>, usize);

/// Largest files (and packages) anywhere in the tree, with their name path.
pub fn top_files(root: &DiskNode, limit: usize) -> Vec<(Vec<String>, &DiskNode)> {
    // Key: (allocated, logical) — logical breaks block-rounding ties.
    let mut heap: BinaryHeap<Reverse<TopEntry>> = BinaryHeap::new();
    let mut nodes: Vec<&DiskNode> = Vec::new();
    let mut stack: Vec<(&DiskNode, Vec<String>)> = vec![(root, Vec::new())];
    while let Some((node, path)) = stack.pop() {
        for child in &node.children {
            match child.kind {
                NodeKind::Dir => {
                    let mut next = path.clone();
                    next.push(child.name.clone());
                    stack.push((child, next));
                }
                NodeKind::File | NodeKind::Package => {
                    let key = (child.allocated, child.logical);
                    if heap.len() < limit
                        || heap.peek().is_some_and(|Reverse((min, _, _))| key > *min)
                    {
                        let mut next = path.clone();
                        next.push(child.name.clone());
                        nodes.push(child);
                        heap.push(Reverse((key, next, nodes.len() - 1)));
                        if heap.len() > limit {
                            heap.pop();
                        }
                    }
                }
                NodeKind::Folded => {}
            }
        }
    }
    let mut out: Vec<(Vec<String>, &DiskNode)> = heap
        .into_iter()
        .map(|Reverse((_, path, index))| (path, nodes[index]))
        .collect();
    out.sort_by(|a, b| {
        b.1.allocated
            .cmp(&a.1.allocated)
            .then_with(|| b.1.logical.cmp(&a.1.logical))
            .then_with(|| a.0.cmp(&b.0))
    });
    out
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiskKind {
    Image,
    Video,
    Audio,
    Document,
    Archive,
    Code,
    Disk,
    Package,
    Other,
}

/// File extension → kind. `ui/diskmap-logic.js` carries the same table for the map's colours;
/// `tests/disk_map.rs` compares the two.
pub const KIND_EXTENSIONS: &[(DiskKind, &[&str])] = &[
    (
        DiskKind::Image,
        &[
            "png", "jpg", "jpeg", "gif", "webp", "bmp", "tiff", "tif", "heic", "heif", "raw",
            "dng", "svg", "psd",
        ],
    ),
    (
        DiskKind::Video,
        &["mp4", "mov", "mkv", "avi", "webm", "m4v", "mts", "wmv"],
    ),
    (
        DiskKind::Audio,
        &["mp3", "wav", "aac", "flac", "m4a", "ogg", "aiff", "alac"],
    ),
    (
        DiskKind::Document,
        &[
            "pdf", "doc", "docx", "txt", "md", "rtf", "odt", "pages", "xls", "xlsx", "numbers",
            "ppt", "pptx", "key", "csv",
        ],
    ),
    (
        DiskKind::Archive,
        &[
            "zip", "rar", "7z", "tar", "gz", "bz2", "xz", "dmg", "iso", "pkg",
        ],
    ),
    (
        DiskKind::Code,
        &[
            "rs", "js", "ts", "py", "swift", "c", "cpp", "h", "java", "go", "rb", "json", "toml",
            "yaml", "yml", "html", "css", "o", "a", "rlib", "wasm",
        ],
    ),
    (
        DiskKind::Disk,
        &["img", "qcow2", "vmdk", "vdi", "vhd", "vhdx", "hds"],
    ),
];

impl DiskKind {
    pub const ALL: [Self; 9] = [
        Self::Video,
        Self::Image,
        Self::Audio,
        Self::Document,
        Self::Archive,
        Self::Code,
        Self::Disk,
        Self::Package,
        Self::Other,
    ];

    pub fn of_name(name: &str) -> Self {
        // `.raw` bir fotoğraf biçimidir; Docker'ın diski ve `*.img.raw` ise sanal disktir.
        let lower = name.to_ascii_lowercase();
        if lower == "docker.raw" || lower.ends_with(".img.raw") {
            return Self::Disk;
        }
        let extension = Path::new(&lower)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default();
        KIND_EXTENSIONS
            .iter()
            .find(|(_, extensions)| extensions.contains(&extension))
            .map_or(Self::Other, |(kind, _)| *kind)
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Image => "Görsel",
            Self::Video => "Video",
            Self::Audio => "Müzik",
            Self::Document => "Belge",
            Self::Archive => "Arşiv",
            Self::Code => "Kod ve derleme",
            Self::Disk => "Sanal disk",
            Self::Package => "Uygulama ve paket",
            Self::Other => "Diğer",
        }
    }
}

/// Allocated bytes and item count per kind over the whole tree.
pub fn kind_breakdown(root: &DiskNode) -> Vec<(DiskKind, u64, u64)> {
    let mut totals: HashMap<DiskKind, (u64, u64)> = HashMap::new();
    let mut stack: Vec<&DiskNode> = vec![root];
    while let Some(node) = stack.pop() {
        for child in &node.children {
            let kind = match child.kind {
                NodeKind::Dir => {
                    stack.push(child);
                    continue;
                }
                NodeKind::Package => DiskKind::Package,
                NodeKind::File => DiskKind::of_name(&child.name),
                NodeKind::Folded => DiskKind::Other,
            };
            let entry = totals.entry(kind).or_insert((0, 0));
            entry.0 += child.allocated;
            entry.1 += child.files.max(1);
        }
    }
    let mut out: Vec<(DiskKind, u64, u64)> = DiskKind::ALL
        .iter()
        .filter_map(|kind| {
            totals
                .get(kind)
                .map(|(bytes, count)| (*kind, *bytes, *count))
        })
        .collect();
    out.sort_by_key(|entry| Reverse(entry.1));
    out
}

/// Home-relative locations that are never offered for moving to Trash.
/// Home-relative trees that are never offered for moving to Trash (the entry
/// itself and everything below it). `Library` is protected only as a whole so
/// `Library/Caches` and similar stay cleanable.
pub const HOME_PROTECTED_TREES: [&str; 6] = [
    "Library/Keychains",
    "Library/Application Support/MacCare",
    "Library/Mobile Documents",
    ".Trash",
    ".ssh",
    ".gnupg",
];

/// The scan root itself is always protected; under the home folder the
/// `Library` root, the fixed trees (with all descendants and every ancestor
/// folder that contains one) and every top-level dot entry (itself only) are
/// protected as well.
pub fn is_protected(root_is_home: bool, segments: &[String]) -> bool {
    if segments.is_empty() {
        return true;
    }
    if !root_is_home {
        return false;
    }
    // APFS is case-insensitive by default: `library/keychains` is the same
    // folder as `Library/Keychains`.
    // ponytail: ASCII case folding only; add Unicode folding if a protected
    // name ever gains non-ASCII letters.
    let joined = segments.join("/").to_ascii_lowercase();
    if joined == "library" {
        return true;
    }
    if HOME_PROTECTED_TREES.iter().any(|tree| {
        let tree = tree.to_ascii_lowercase();
        joined == tree
            || joined.starts_with(&format!("{tree}/"))
            // Üst klasörü seçmek korunan ağacı da götürürdü.
            || tree.starts_with(&format!("{joined}/"))
    }) {
        return true;
    }
    // A top-level dot entry (`.cargo`, `.npm`, …) is never moved wholesale, but
    // its contents stay cleanable: hidden caches are classic space hogs.
    segments.len() == 1 && segments[0].starts_with('.')
}
