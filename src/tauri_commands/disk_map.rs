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

use cap_std::fs::{Dir, MetadataExt as _};
use serde::{Deserialize, Serialize};

use crate::{
    cleanup::{SelectedTrashBackend, SystemTrash},
    model::DisposalMode,
    persistence::{ExclusionRules, LocalStore, OperationKind, StatsCategory},
    scanner::{
        self, FileIdentity,
        disk_map::{self, DiskKind, DiskNode, DiskTree, NodeKind, known_places},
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
    /// A personal folder directly under home (Downloads, Documents, …): selectable by a click, but
    /// "select all" and ⌘A skip it, as the Overview does for its personal categories.
    pub personal: bool,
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
    #[serde(default)]
    pub known_places: Vec<KnownPlaceDto>,
    pub issues: Vec<String>,
    pub entries: u64,
    pub elapsed_ms: u64,
}

/// Taramada bulunan tanınan klasör (`known_places::KnownPlace`) ve ölçümü.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownPlaceDto {
    pub key: String,
    pub title: String,
    pub what: String,
    pub loss: String,
    pub advice: String,
    pub command: Option<String>,
    pub managed: bool,
    pub path: Vec<String>,
    pub allocated: u64,
    pub folder: bool,
    pub incomplete: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DiskTrashReportDto {
    pub moved_count: usize,
    pub freed_bytes: u64,
    pub issues: Vec<String>,
    /// Dosya hatası olmayan bildirimler (ör. istatistik kaydedilemedi). `issues` yalnız dosya
    /// hatalarıdır: arayüz bunları "N öğe taşınamadı" diye sayar.
    #[serde(default)]
    pub notes: Vec<String>,
    pub root: Option<DiskNodeDto>,
    pub kinds: Vec<KindTotalDto>,
    #[serde(default)]
    pub known_places: Vec<KnownPlaceDto>,
}

/// Where the scanned root sits relative to the home folder, found by (dev,
/// ino) identity, never by path spelling (`/System/Volumes/Data/...`,
/// firmlinks). Drives the protected-path rules so `~/Library` scanned
/// directly still locks `Keychains`, a root above home locks home and its
/// protected trees, and a root outside home only protects itself.
#[derive(Clone, Debug)]
pub(crate) enum Scope {
    /// Root is below home: home-relative names of the root.
    InsideHome(Vec<String>),
    /// Root is home (empty offset) or an ancestor of it: every name path
    /// from root that reaches home's identity (firmlinks give several).
    AboveHome(Vec<Vec<String>>),
    /// Neither: only the root itself is protected.
    Outside,
    /// Root identity changed during the walk: everything is protected.
    Unknown,
}

impl Scope {
    pub(crate) fn locate(home_chain: &[scanner::ChainStep], root: &SelectedRoot) -> Self {
        let root_id = (root.device, root.inode);
        let Some(&(home_id, _)) = home_chain.last() else {
            return Self::Unknown;
        };
        let home_names: Vec<String> = home_chain.iter().filter_map(|(_, n)| n.clone()).collect();
        // Above (or equal to) home: some suffix of home's spelled path,
        // opened from the root capability without following symlinks, lands
        // on home's identity. `/System/Volumes/Data` + `Users/<u>` → home,
        // although no `..` or path walk from home ever passes that root.
        let offsets: Vec<Vec<String>> = (0..=home_names.len())
            .map(|k| home_names[k..].to_vec())
            .filter(|names| identity_at(&root.dir, names) == Some(home_id))
            .collect();
        if !offsets.is_empty() {
            return Self::AboveHome(offsets);
        }
        // Below home: walking down to the root passes through home's
        // directory, whatever the spelling (firmlinks keep its identity).
        let Ok((_, root_chain)) = scanner::open_verified_chain(&root.path) else {
            return Self::Unknown;
        };
        if root_chain.last().map(|(id, _)| *id) != Some(root_id) {
            return Self::Unknown;
        }
        match root_chain.iter().position(|(id, _)| *id == home_id) {
            Some(j) => root_chain[j + 1..]
                .iter()
                .map(|(_, name)| name.clone())
                .collect::<Option<Vec<_>>>()
                .map_or(Self::Unknown, Self::InsideHome),
            None => Self::Outside,
        }
    }

    /// A direct child of home named like one of the personal folders (names compare
    /// case-insensitively on APFS). Only identity-located scopes can tell; anything else is
    /// not personal.
    pub(crate) fn is_personal(&self, segments: &[String]) -> bool {
        const PERSONAL: [&str; 6] = [
            "Desktop",
            "Documents",
            "Downloads",
            "Movies",
            "Music",
            "Pictures",
        ];
        let is_personal_name =
            |name: &String| PERSONAL.iter().any(|p| p.eq_ignore_ascii_case(name));
        match self {
            Self::InsideHome(prefix) => {
                prefix.is_empty() && segments.len() == 1 && is_personal_name(&segments[0])
            }
            Self::AboveHome(offsets) => offsets.iter().any(|offset| {
                segments.len() == offset.len() + 1
                    && offset
                        .iter()
                        .zip(segments)
                        .all(|(a, b)| a.eq_ignore_ascii_case(b))
                    && is_personal_name(&segments[offset.len()])
            }),
            Self::Outside | Self::Unknown => false,
        }
    }

    /// Names from the scanned root to a home-relative folder. Empty when the root is that folder
    /// or lies inside it; nothing when the folder cannot be under this root.
    fn paths_to(&self, components: &[&str]) -> Vec<Vec<String>> {
        let owned = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect();
        match self {
            Self::InsideHome(prefix) => {
                let common = prefix.len().min(components.len());
                let same = components
                    .iter()
                    .zip(prefix)
                    .all(|(pattern, name)| known_places::name_matches(pattern, name));
                if same {
                    vec![owned(&components[common..])]
                } else {
                    Vec::new()
                }
            }
            Self::AboveHome(offsets) => offsets
                .iter()
                .map(|offset| offset.iter().cloned().chain(owned(components)).collect())
                .collect(),
            Self::Outside | Self::Unknown => Vec::new(),
        }
    }

    pub(crate) fn is_protected(&self, segments: &[String]) -> bool {
        if segments.is_empty() {
            return true;
        }
        match self {
            Self::InsideHome(prefix) => {
                let mut full = prefix.clone();
                full.extend_from_slice(segments);
                disk_map::is_protected(true, &full)
            }
            // Home and the chain leading to it, plus home's own rules below it.
            // Names compare case-insensitively (APFS): HOME may spell a folder
            // with other letter case than the scanned tree does.
            Self::AboveHome(offsets) => offsets.iter().any(|offset| {
                let common = offset.len().min(segments.len());
                let same = offset[..common]
                    .iter()
                    .zip(&segments[..common])
                    .all(|(a, b)| a.eq_ignore_ascii_case(b));
                same && (segments.len() <= offset.len()
                    || disk_map::is_protected(true, &segments[offset.len()..]))
            }),
            Self::Outside => false,
            Self::Unknown => true,
        }
    }
}

/// (dev, ino) of `names` under `dir`, every component a real directory
/// (no symlink followed); `None` when any step is missing or not a directory.
fn identity_at(dir: &Dir, names: &[String]) -> Option<(u64, u64)> {
    let mut current = dir.try_clone().ok()?;
    for name in names {
        let meta = current.symlink_metadata(name).ok()?;
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return None;
        }
        current = current.open_dir(name).ok()?;
    }
    let meta = current.metadata(".").ok()?;
    Some((meta.dev(), meta.ino()))
}

struct DiskState {
    home: PathBuf,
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

/// Clone the retained capability and scan measurement, then release STATES before any IO.
pub(super) fn space_source(scan_id: u64) -> io::Result<(SelectedRoot, u64)> {
    let states = STATES
        .lock()
        .map_err(|_| io::Error::other("Tarama durumu okunamadı"))?;
    let state = states
        .as_ref()
        .and_then(|m| m.get(&scan_id))
        .ok_or_else(not_found)?;
    Ok((state.root.clone(), state.tree.root.allocated))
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

/// Ağaçta bulunan tanınan klasörler, büyükten küçüğe.
fn known_places_of(tree: &DiskTree, scope: &Scope) -> Vec<KnownPlaceDto> {
    let mut out = Vec::new();
    for place in known_places::all() {
        for pattern in scope.paths_to(place.components) {
            for found in known_places::find(tree, &pattern) {
                out.push(KnownPlaceDto {
                    key: place.key.to_owned(),
                    title: place.title.to_owned(),
                    what: place.what.to_owned(),
                    loss: place.loss.to_owned(),
                    advice: place.advice.to_owned(),
                    command: place.command.map(str::to_owned),
                    managed: place.managed,
                    path: found.path,
                    allocated: found.allocated,
                    folder: found.folder,
                    incomplete: found.incomplete,
                });
            }
        }
    }
    out.sort_by_key(|place| std::cmp::Reverse(place.allocated));
    out
}

/// Same selection guard for the tree, top-files list, paginated children and clean command.
struct NodeProtection<'a> {
    scope: &'a Scope,
    root: &'a Path,
    exclusions: ExclusionRules,
}

impl<'a> NodeProtection<'a> {
    fn new(home: &Path, root: &'a Path, scope: &'a Scope) -> Self {
        Self {
            scope,
            root,
            exclusions: LocalStore::exclusion_rules(home),
        }
    }

    fn excluded(&self, segments: &[String]) -> bool {
        if self.exclusions.is_empty() {
            return false;
        }
        let target = segments
            .iter()
            .fold(self.root.to_path_buf(), |p, seg| p.join(seg));
        self.exclusions.protects_selection(&target)
    }

    fn protected(&self, segments: &[String]) -> bool {
        self.scope.is_protected(segments) || self.excluded(segments)
    }
}

/// Depth-limited DTO; children sorted largest first, folded beyond `limit`
/// (`limit == 0` → hepsi).
fn to_dto(
    node: &DiskNode,
    guard: &NodeProtection,
    path: &[String],
    depth: u8,
    limit: usize,
) -> DiskNodeDto {
    let mut children = Vec::new();
    if depth > 0 {
        let mut rest = DiskNode::new(String::new(), NodeKind::Folded, node.device, 0);
        for (index, child) in node.children.iter().enumerate() {
            if limit == 0 || index < limit {
                let mut child_path = path.to_vec();
                child_path.push(child.name.clone());
                children.push(to_dto(child, guard, &child_path, depth - 1, MAX_CHILDREN));
            } else {
                rest.logical += child.logical;
                rest.allocated += child.allocated;
                rest.files += child.files;
                rest.dirs += child.dirs;
                // Etiket kalan ÖĞE sayısıdır: tarayıcının katladığı düğüm içerdiği dosyalar kadardır.
                rest.folded_count += if child.kind == NodeKind::Folded {
                    child.folded_count.max(1)
                } else {
                    1
                };
            }
        }
        if rest.folded_count > 0 {
            rest.name = format!("… diğer {} öğe", rest.folded_count);
            children.push(to_dto(&rest, guard, path, 0, limit));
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
        protected: node.kind != NodeKind::Folded && guard.protected(path),
        personal: node.kind != NodeKind::Folded && guard.scope.is_personal(path),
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
    scan_disk_map_with_volume(home, folder, None, cancelled, progress)
}

fn scan_disk_map_with_volume(
    home: &Path,
    folder: &Path,
    volume: Option<&super::volumes::VolumeIdentity>,
    cancelled: &AtomicBool,
    progress: impl FnMut(&disk_map::Progress),
) -> io::Result<DiskMapScanDto> {
    let path = resolve_folder(home, folder)?;
    let root = SelectedRoot::open(&path)?;
    if volume.is_some_and(|v| !super::volumes::verify_choice(&root, v)) {
        return Err(io::Error::other(
            "Seçilen birim değişti; birimleri yeniden listeleyin.",
        ));
    }
    let (home_dir, home_chain) = scanner::open_verified_chain(home)?;
    let home_meta = home_dir.metadata(".")?;
    let home_device = home_meta.dev();
    let home_inode = home_meta.ino();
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
    let scope = Scope::locate(&home_chain, &root);
    let guard = NodeProtection::new(home, &root.path, &scope);
    let top_files = disk_map::top_files(&tree.root, TOP_FILES)
        .into_iter()
        .map(|(segments, node)| TopFileDto {
            protected: guard.protected(&segments),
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
    let known_places = known_places_of(&tree, &scope);
    let dto_root = to_dto(&tree.root, &guard, &[], 1, MAX_CHILDREN);
    let mut issues = tree.issues.clone();
    if let Some(issue) = guard.exclusions.integrity_issue() {
        issues.push(issue.to_owned());
    }
    let entries = tree.entries;
    // Kimlikle konum belirlenemeyen kök yalnız analiz edilir.
    let writable = root.device == home_device && !matches!(scope, Scope::Unknown);
    let scan_id = store_state(DiskState {
        home: home.to_path_buf(),
        root,
        tree,
        scope,
    });
    Ok(DiskMapScanDto {
        scan_id,
        root_path: path.display().to_string(),
        display_root: display_root(home, &path),
        root_is_home,
        writable,
        root: dto_root,
        top_files,
        kinds,
        known_places,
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
        .map_err(|_| io::Error::other("tarama durumu okunamadı; yeniden tarayın"))?;
    let state = states
        .as_ref()
        .and_then(|m| m.get(&scan_id))
        .ok_or_else(not_found)?;
    let node = state
        .tree
        .root
        .find(path)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "klasör ağaçta yok"))?;
    let guard = NodeProtection::new(&state.home, &state.root.path, &state.scope);
    Ok(to_dto(node, &guard, path, depth.clamp(1, 2), limit))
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
    // ponytail: STATES kilidi taşıma/silme (ön tarama + güvenli sıfırlama
    // dahil) boyunca tutulur; büyük klasörde diğer Disk Haritası komutları
    // bekler. Durumu çıkarıp sonra geri koymak gerekirse kilit daraltılır.
    let mut states = STATES
        .lock()
        .map_err(|_| io::Error::other("tarama durumu okunamadı; yeniden tarayın"))?;
    let state = match states.as_mut().and_then(|m| m.get_mut(&scan_id)) {
        Some(state) => state,
        None => {
            if mode == DisposalMode::Trash {
                scanner::trash_probe::check_trash(&home_dir)?;
            }
            return Err(not_found());
        }
    };
    let mut backend = SystemTrash::for_root(&home_dir, &state.root, mode).map_err(|err| {
        if err.kind() == io::ErrorKind::Unsupported {
            io::Error::new(
                io::ErrorKind::Unsupported,
                "Bu klasör başka bir diskte; yalnız analiz yapılabilir",
            )
        } else {
            err
        }
    })?;
    state.root.revalidate_identity()?;
    let guard = NodeProtection::new(&state.home, &state.root.path, &state.scope);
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
        if guard.excluded(segments) {
            report.issues.push(format!(
                "{display}: {}",
                guard
                    .exclusions
                    .integrity_issue()
                    .unwrap_or("hariç tutma listesinde, taşınmadı")
            ));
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
                // Geri gelen alan: hard link ve seyrek dosya mantıksal boyuttan azdır.
                let bytes = state.tree.remove(segments).map_or(0, |n| n.reclaimable);
                report.moved_count += 1;
                report.freed_bytes += bytes;
                moved_sizes.push(bytes);
            }
            Err(error) => report.issues.push(super::issue_line(
                Path::new(&display),
                &super::describe_error(&error),
            )),
        }
    }
    super::record_stats_or_issue(
        home,
        OperationKind::DiskMap,
        StatsCategory::Other,
        mode,
        &moved_sizes,
        &mut report.notes,
    );
    report.root = Some(to_dto(&state.tree.root, &guard, &[], 1, MAX_CHILDREN));
    report.kinds = kind_totals(&state.tree.root);
    report.known_places = known_places_of(&state.tree, &state.scope);
    Ok(report)
}

#[tauri::command(async)]
pub fn start_disk_map_scan(
    folder: Option<String>,
    volume: Option<super::volumes::VolumeIdentity>,
    on_progress: tauri::ipc::Channel<DiskMapProgressDto>,
) -> Result<DiskMapScanDto, String> {
    let home = super::get_verified_home()?;
    let cancelled = Arc::new(AtomicBool::new(false));
    if let Ok(mut slot) = CANCEL.lock()
        && let Some(previous) = slot.replace(Arc::clone(&cancelled))
    {
        previous.store(true, Ordering::Relaxed);
    }
    let folder = folder.unwrap_or_default();
    let folder = Path::new(&folder);
    let progress = |p: &disk_map::Progress| {
        let _ = on_progress.send(DiskMapProgressDto {
            entries: p.entries,
            bytes: p.bytes,
            current: p.current.clone(),
        });
    };
    // A selected volume always uses its pinned identity. An invalid identity
    // returns an error; there is deliberately no retry via the ordinary folder route.
    let result = match volume.as_ref() {
        Some(v) => scan_disk_map_with_volume(&home, folder, Some(v), &cancelled, progress),
        None => scan_disk_map_at(&home, folder, &cancelled, progress),
    };
    if let Ok(mut slot) = CANCEL.lock()
        && slot
            .as_ref()
            .is_some_and(|flag| Arc::ptr_eq(flag, &cancelled))
    {
        *slot = None;
    }
    result.map_err(|error| super::describe_error(&error))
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
    get_disk_map_children_at(scan_id, &path, depth, limit)
        .map_err(|error| super::describe_error(&error))
}

#[tauri::command(async)]
pub fn trash_disk_map_items(
    scan_id: u64,
    paths: Vec<Vec<String>>,
    mode: Option<DisposalMode>,
) -> Result<DiskTrashReportDto, String> {
    let home = super::get_verified_home()?;
    let mode = super::resolve_mode(&home, mode);
    trash_disk_map_items_with_mode(&home, scan_id, &paths, mode)
        .map_err(|error| super::describe_error(&error))
}
