//! Disk Haritası komutları: ilerleme kanallı ağaç tarama, derinlik sınırlı
//! çocuk sorgusu ve seçili öğelerin doğrulanmış Çöp Sepeti taşıması.

use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::{
    cleanup::{SelectedTrashBackend, SystemTrash},
    model::DisposalMode,
    persistence::{OperationKind, StatsCategory},
    scanner::{
        self, FileIdentity,
        disk_map::{self, DiskKind, DiskNode, DiskTree, NodeKind},
        selected::{SelectedFile, SelectedRoot},
    },
};

/// Bir düğüm için DTO'ya yazılan en fazla çocuk (kalanı katlanır).
pub const MAX_CHILDREN: usize = 60;
/// "En Büyük Dosyalar" sekmesi uzunluğu.
pub const TOP_FILES: usize = 50;
const KEEP_STATES: usize = 2;

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DiskMapProgressDto {
    pub entries: u64,
    pub bytes: u64,
    pub current: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskNodeDto {
    pub name: String,
    pub kind: NodeKind,
    pub logical: u64,
    pub allocated: u64,
    pub files: u64,
    pub dirs: u64,
    pub modified_unix_seconds: u64,
    pub protected: bool,
    pub child_count: usize,
    pub children: Vec<DiskNodeDto>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopFileDto {
    pub path: Vec<String>,
    pub allocated: u64,
    pub logical: u64,
    pub kind: DiskKind,
    pub protected: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KindTotalDto {
    pub kind: DiskKind,
    pub title: String,
    pub allocated: u64,
    pub count: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskMapScanDto {
    pub scan_id: u64,
    pub root_path: String,
    pub display_root: String,
    pub root_is_home: bool,
    pub writable: bool,
    pub root: DiskNodeDto,
    pub top_files: Vec<TopFileDto>,
    pub kinds: Vec<KindTotalDto>,
    pub issues: Vec<String>,
    pub entries: u64,
    pub elapsed_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DiskTrashReportDto {
    pub moved_count: usize,
    pub freed_bytes: u64,
    pub issues: Vec<String>,
    pub root: Option<DiskNodeDto>,
    pub kinds: Vec<KindTotalDto>,
}

/// Where the scanned root sits relative to the home folder; drives the
/// protected-path rules so `~/Library` scanned directly still locks
/// `Keychains`, and a root outside home only protects itself.
#[derive(Clone, Debug)]
struct Scope {
    home_prefix: Option<Vec<String>>,
}

impl Scope {
    fn new(home: &Path, path: &Path, root_is_home: bool) -> Self {
        let home_prefix = if root_is_home {
            Some(Vec::new())
        } else {
            path.strip_prefix(home).ok().map(|rest| {
                rest.components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect()
            })
        };
        Self { home_prefix }
    }

    fn is_protected(&self, segments: &[String]) -> bool {
        if segments.is_empty() {
            return true;
        }
        match &self.home_prefix {
            Some(prefix) => {
                let mut full = prefix.clone();
                full.extend_from_slice(segments);
                disk_map::is_protected(true, &full)
            }
            None => false,
        }
    }
}

struct DiskState {
    root: SelectedRoot,
    tree: DiskTree,
    scope: Scope,
}

static STATES: Mutex<Option<HashMap<u64, DiskState>>> = Mutex::new(None);
static CANCEL: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

fn store_state(state: DiskState) -> u64 {
    let id = super::next_state_id();
    if let Ok(mut states) = STATES.lock() {
        let map = states.get_or_insert_with(HashMap::new);
        map.insert(id, state);
        while map.len() > KEEP_STATES {
            let Some(oldest) = map.keys().copied().min() else {
                break;
            };
            map.remove(&oldest);
        }
    }
    id
}

fn not_found() -> io::Error {
    io::Error::new(
        io::ErrorKind::NotFound,
        "Tarama durumu bulunamadı; yeniden tarayın",
    )
}

/// `""`/`"~"` → ev; göreli ad (ör. `Downloads`) → ev altı; mutlak yol olduğu
/// gibi. Göreli yolda `..` veya kök bileşeni reddedilir.
fn resolve_folder(home: &Path, folder: &Path) -> io::Result<PathBuf> {
    let text = folder.to_str().unwrap_or_default();
    if text.is_empty() || text == "~" {
        return Ok(home.to_path_buf());
    }
    if folder.is_absolute() {
        return Ok(folder.to_path_buf());
    }
    if folder
        .components()
        .all(|part| matches!(part, std::path::Component::Normal(_)))
    {
        return Ok(home.join(folder));
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        "geçersiz klasör yolu",
    ))
}

fn display_root(home: &Path, path: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

fn unix_seconds(time: Option<SystemTime>) -> u64 {
    time.and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

fn kind_totals(root: &DiskNode) -> Vec<KindTotalDto> {
    disk_map::kind_breakdown(root)
        .into_iter()
        .map(|(kind, allocated, count)| KindTotalDto {
            kind,
            title: kind.title().to_owned(),
            allocated,
            count,
        })
        .collect()
}

/// Depth-limited DTO; children sorted largest first, folded beyond `limit`
/// (`limit == 0` → hepsi).
fn to_dto(node: &DiskNode, scope: &Scope, path: &[String], depth: u8, limit: usize) -> DiskNodeDto {
    let mut children = Vec::new();
    if depth > 0 {
        let mut rest = DiskNode::new(String::new(), NodeKind::Folded, node.device, 0);
        for (index, child) in node.children.iter().enumerate() {
            if limit == 0 || index < limit {
                let mut child_path = path.to_vec();
                child_path.push(child.name.clone());
                children.push(to_dto(child, scope, &child_path, depth - 1, MAX_CHILDREN));
            } else {
                rest.logical += child.logical;
                rest.allocated += child.allocated;
                rest.files += child.files;
                rest.dirs += child.dirs;
                rest.folded_count += 1;
            }
        }
        if rest.folded_count > 0 {
            rest.name = format!("… diğer {} öğe", rest.folded_count);
            children.push(to_dto(&rest, scope, path, 0, limit));
        }
    }
    DiskNodeDto {
        name: node.name.clone(),
        kind: node.kind,
        logical: node.logical,
        allocated: node.allocated,
        files: node.files,
        dirs: node.dirs,
        modified_unix_seconds: unix_seconds(node.modified),
        protected: node.kind != NodeKind::Folded && scope.is_protected(path),
        child_count: node.children.len(),
        children,
    }
}

pub(crate) fn scan_disk_map_at(
    home: &Path,
    folder: &Path,
    cancelled: &AtomicBool,
    progress: impl FnMut(&disk_map::Progress),
) -> io::Result<DiskMapScanDto> {
    let path = resolve_folder(home, folder)?;
    let root = SelectedRoot::open(&path)?;
    let home_meta = scanner::open_verified_home(home)?.metadata(".")?;
    let home_device = cap_std::fs::MetadataExt::dev(&home_meta);
    let home_inode = cap_std::fs::MetadataExt::ino(&home_meta);
    let started = Instant::now();
    let tree = disk_map::scan_tree(&root, cancelled, progress);
    if tree.cancelled {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "Tarama iptal edildi",
        ));
    }
    // Identity, not spelling: `~` reached through any path form is still home.
    let root_is_home = root.device == home_device && root.inode == home_inode;
    let scope = Scope::new(home, &path, root_is_home);
    let top_files = disk_map::top_files(&tree.root, TOP_FILES)
        .into_iter()
        .map(|(segments, node)| TopFileDto {
            protected: scope.is_protected(&segments),
            kind: if node.kind == NodeKind::Package {
                DiskKind::Package
            } else {
                DiskKind::of_name(&node.name)
            },
            path: segments,
            allocated: node.allocated,
            logical: node.logical,
        })
        .collect();
    let kinds = kind_totals(&tree.root);
    let dto_root = to_dto(&tree.root, &scope, &[], 1, MAX_CHILDREN);
    let issues = tree.issues.clone();
    let entries = tree.entries;
    let writable = root.device == home_device;
    let scan_id = store_state(DiskState { root, tree, scope });
    Ok(DiskMapScanDto {
        scan_id,
        root_path: path.display().to_string(),
        display_root: display_root(home, &path),
        root_is_home,
        writable,
        root: dto_root,
        top_files,
        kinds,
        issues,
        entries,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

pub(crate) fn get_disk_map_children_at(
    scan_id: u64,
    path: &[String],
    depth: u8,
    limit: usize,
) -> io::Result<DiskNodeDto> {
    let states = STATES
        .lock()
        .map_err(|_| io::Error::other("durum kilidi"))?;
    let state = states
        .as_ref()
        .and_then(|m| m.get(&scan_id))
        .ok_or_else(not_found)?;
    let node = state
        .tree
        .root
        .find(path)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "klasör ağaçta yok"))?;
    Ok(to_dto(node, &state.scope, path, depth.clamp(1, 2), limit))
}

// Mevcut testlerin çağırdığı Çöp Sepeti yolu; uygulama `_with_mode` kullanır.
#[allow(dead_code)]
pub(crate) fn trash_disk_map_items_at(
    home: &Path,
    scan_id: u64,
    paths: &[Vec<String>],
) -> io::Result<DiskTrashReportDto> {
    trash_disk_map_items_with_mode(home, scan_id, paths, DisposalMode::Trash)
}

/// Seçili Disk Haritası öğelerini doğrulayıp seçilen biçimle temizler.
pub(crate) fn trash_disk_map_items_with_mode(
    home: &Path,
    scan_id: u64,
    paths: &[Vec<String>],
    mode: DisposalMode,
) -> io::Result<DiskTrashReportDto> {
    let home_dir = scanner::open_verified_home(home)?;
    if mode == DisposalMode::Trash {
        scanner::trash_probe::check_trash(&home_dir)?;
    }
    let home_device = cap_std::fs::MetadataExt::dev(&home_dir.metadata(".")?);
    let mut states = STATES
        .lock()
        .map_err(|_| io::Error::other("durum kilidi"))?;
    let state = states
        .as_mut()
        .and_then(|m| m.get_mut(&scan_id))
        .ok_or_else(not_found)?;
    if state.root.device != home_device {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Bu klasör başka bir diskte; yalnız analiz yapılabilir",
        ));
    }
    state.root.revalidate_identity()?;
    let mut backend = SystemTrash::with_mode(mode);
    let mut report = DiskTrashReportDto::default();
    let mut moved_sizes = Vec::new();
    for segments in paths {
        let display = if segments.is_empty() {
            "(kök)".to_owned()
        } else {
            segments.join("/")
        };
        if state.scope.is_protected(segments) {
            report
                .issues
                .push(format!("{display}: korunan konum, taşınmadı"));
            continue;
        }
        let Some(node) = state.tree.root.find(segments) else {
            report.issues.push(format!(
                "{display}: ağaçta bulunamadı (zaten taşınmış olabilir)"
            ));
            continue;
        };
        let relative: PathBuf = segments.iter().collect();
        let outcome = match node.kind {
            NodeKind::File => {
                let file = SelectedFile {
                    relative_path: relative,
                    identity: FileIdentity {
                        size: node.logical,
                        modified: node.modified.unwrap_or(UNIX_EPOCH),
                        device: node.device,
                        inode: node.inode,
                    },
                };
                backend.move_selected(&home_dir, &state.root, &file)
            }
            NodeKind::Dir | NodeKind::Package => {
                backend.move_directory(&home_dir, &state.root, &relative, node.device, node.inode)
            }
            NodeKind::Folded => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "katlanmış öğe taşınamaz",
            )),
        };
        match outcome {
            Ok(()) => {
                let bytes = state.tree.root.remove(segments).map_or(0, |n| n.logical);
                report.moved_count += 1;
                report.freed_bytes += bytes;
                moved_sizes.push(bytes);
            }
            Err(error) => report.issues.push(format!("{display}: {error}")),
        }
    }
    super::record_stats_or_issue(
        home,
        OperationKind::SelectedFolder,
        StatsCategory::Other,
        mode,
        &moved_sizes,
        &mut report.issues,
    );
    report.root = Some(to_dto(&state.tree.root, &state.scope, &[], 1, MAX_CHILDREN));
    report.kinds = kind_totals(&state.tree.root);
    Ok(report)
}

#[tauri::command(async)]
pub fn start_disk_map_scan(
    folder: Option<String>,
    on_progress: tauri::ipc::Channel<DiskMapProgressDto>,
) -> Result<DiskMapScanDto, String> {
    let home = super::get_verified_home()?;
    let cancelled = Arc::new(AtomicBool::new(false));
    if let Ok(mut slot) = CANCEL.lock()
        && let Some(previous) = slot.replace(Arc::clone(&cancelled))
    {
        previous.store(true, Ordering::Relaxed);
    }
    let result = scan_disk_map_at(
        &home,
        Path::new(&folder.unwrap_or_default()),
        &cancelled,
        |p| {
            let _ = on_progress.send(DiskMapProgressDto {
                entries: p.entries,
                bytes: p.bytes,
                current: p.current.clone(),
            });
        },
    );
    if let Ok(mut slot) = CANCEL.lock()
        && slot
            .as_ref()
            .is_some_and(|flag| Arc::ptr_eq(flag, &cancelled))
    {
        *slot = None;
    }
    result.map_err(|error| error.to_string())
}

#[tauri::command]
pub fn cancel_disk_map_scan() {
    if let Ok(slot) = CANCEL.lock()
        && let Some(flag) = slot.as_ref()
    {
        flag.store(true, Ordering::Relaxed);
    }
}

#[tauri::command(async)]
pub fn get_disk_map_children(
    scan_id: u64,
    path: Vec<String>,
    depth: u8,
    limit: usize,
) -> Result<DiskNodeDto, String> {
    get_disk_map_children_at(scan_id, &path, depth, limit).map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn trash_disk_map_items(
    scan_id: u64,
    paths: Vec<Vec<String>>,
    mode: Option<DisposalMode>,
) -> Result<DiskTrashReportDto, String> {
    let home = super::get_verified_home()?;
    let mode = super::resolve_mode(&home, mode);
    trash_disk_map_items_with_mode(&home, scan_id, &paths, mode).map_err(|error| error.to_string())
}
