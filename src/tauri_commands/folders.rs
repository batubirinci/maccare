//! Folder scanning commands: duplicates and photos with a state handle so the
//! review (FE) and the confirmed clean reference the exact scanned snapshot.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, atomic::AtomicBool},
};

use serde::{Deserialize, Serialize};

use super::disk_map::Scope;
use crate::{
    cleanup::{self, SystemTrash},
    model::DisposalMode,
    persistence::{OperationKind, StatsCategory},
    scanner::{
        self,
        duplicates::{self, DuplicateOptions, FileKindGroup},
        photos,
        selected::{SelectedFile, SelectedRoot},
    },
};

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateFileDto {
    pub path: String,
    pub size_bytes: u64,
    pub modified_unix_seconds: u64,
    pub kind: String,
    pub display_folder: String,
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroupDto {
    pub keep: Option<usize>,
    pub files: Vec<DuplicateFileDto>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateScanDto {
    pub state_id: u64,
    pub groups: Vec<DuplicateGroupDto>,
    pub issues: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateCleanSelection {
    pub group_index: usize,
    pub keep_index: usize,
    pub remove_indexes: Vec<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FolderCleanReportDto {
    pub moved_count: usize,
    pub freed_bytes: u64,
    pub issues: Vec<String>,
    /// Dosya hatası olmayan bildirimler (ör. istatistik kaydedilemedi). `issues` yalnız dosya
    /// hatalarıdır: arayüz bunları "N öğe taşınamadı" diye sayar.
    #[serde(default)]
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PhotoDto {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub size_bytes: u64,
    pub blurry: bool,
    pub dark: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoScanDto {
    pub state_id: u64,
    pub photos: Vec<PhotoDto>,
    pub similar_groups: Vec<Vec<usize>>,
    pub issues: Vec<String>,
}

enum FolderState {
    Duplicates {
        root: SelectedRoot,
        groups: Vec<duplicates::DuplicateGroup>,
    },
    Photos {
        root: SelectedRoot,
        files: Vec<SelectedFile>,
    },
}

static STATES: Mutex<Option<HashMap<u64, FolderState>>> = Mutex::new(None);

fn store_state(state: FolderState) -> u64 {
    let id = super::next_state_id();
    if let Ok(mut states) = STATES.lock() {
        states.get_or_insert_with(HashMap::new).insert(id, state);
        // Keep the map bounded: scans without a matching clean leak otherwise.
        if let Some(map) = states.as_mut()
            && map.len() > 8
        {
            let oldest = map.keys().copied().min();
            if let Some(oldest) = oldest {
                map.remove(&oldest);
            }
        }
    }
    id
}

fn peek_root(state_id: u64) -> Option<SelectedRoot> {
    STATES.lock().ok().and_then(|states| {
        states.as_ref().and_then(|map| {
            map.get(&state_id).map(|state| match state {
                FolderState::Duplicates { root, .. } | FolderState::Photos { root, .. } => {
                    root.clone()
                }
            })
        })
    })
}

fn take_state(state_id: u64) -> Option<FolderState> {
    STATES
        .lock()
        .ok()
        .and_then(|mut states| states.as_mut().and_then(|map| map.remove(&state_id)))
}

fn kind_title(kind: FileKindGroup) -> String {
    match kind {
        FileKindGroup::Document => "Document",
        FileKindGroup::Image => "Image",
        FileKindGroup::Audio => "Audio",
        FileKindGroup::Video => "Video",
        FileKindGroup::Other => "Other",
    }
    .to_string()
}

fn modified_seconds(file: &SelectedFile) -> u64 {
    file.identity
        .modified
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0)
}

fn tilde_folder(home: &Path, file: &Path) -> String {
    let parent = file.parent().unwrap_or(file);
    match parent.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => parent.display().to_string(),
    }
}

fn default_folder(home: &Path) -> PathBuf {
    home.join("Downloads")
}

/// Bilinen göreli adları (`Downloads`, `Documents`, `Desktop`, `Pictures`)
/// home altına çözümle; mutlak yolları ve bilinmeyen değerleri olduğu gibi
/// `SelectedRoot` doğrulamasına bırak.
fn resolve_folder(home: &Path, folder: &Path) -> PathBuf {
    if folder.as_os_str().is_empty() {
        return default_folder(home);
    }
    if let Some(name) = folder.to_str()
        && matches!(name, "Downloads" | "Documents" | "Desktop" | "Pictures")
    {
        return home.join(name);
    }
    folder.to_path_buf()
}

fn read_preferences(home: &Path) -> crate::persistence::Preferences {
    crate::persistence::LocalStore::read_preferences(home).value
}

/// Disk Haritası ile aynı korunan ağaç politikası (kimlik tabanlı, AGENTS.md): ev klasörü
/// seçilince `.ssh`, `Keychains`, MacCare deposu ya da iCloud Drive içindeki dosyalar kopya
/// ya da fotoğraf adayı olarak hiç sunulmaz. Konum çözülemezse hiçbir şey sunulmaz.
fn protection_scope(home: &Path, root: &SelectedRoot) -> Scope {
    scanner::open_verified_chain(home)
        .map_or(Scope::Unknown, |(_, chain)| Scope::locate(&chain, root))
}

fn is_protected_file(scope: &Scope, file: &SelectedFile) -> bool {
    let segments: Vec<String> = file
        .relative_path
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    scope.is_protected(&segments)
}

/// Korunan ağaçtaki fotoğrafları ve onlara giden benzerlik indekslerini düşürür.
fn drop_protected_photos(result: &mut photos::PhotoResult, scope: &Scope) {
    result
        .unsupported
        .retain(|file| !is_protected_file(scope, file));
    let keep: Vec<bool> = result
        .images
        .iter()
        .map(|image| !is_protected_file(scope, &image.file))
        .collect();
    if keep.iter().all(|&kept| kept) {
        return;
    }
    let mut new_index = vec![None; keep.len()];
    let mut next = 0;
    for (old, &kept) in keep.iter().enumerate() {
        if kept {
            new_index[old] = Some(next);
            next += 1;
        }
    }
    let mut flags = keep.iter();
    result.images.retain(|_| *flags.next().unwrap_or(&true));
    result.selected = vec![false; result.images.len()];
    result.similar_groups = result
        .similar_groups
        .iter()
        .map(|group| {
            group
                .iter()
                .filter_map(|&old| new_index.get(old).copied().flatten())
                .collect::<Vec<_>>()
        })
        .filter(|group| group.len() > 1)
        .collect();
}

/// Scan a folder (or `~/Downloads` when unset) for exact duplicates.
// İptalsiz sarmalayıcı: testler çağırır; uygulama `_with` kullanır.
#[allow(dead_code)]
pub(crate) fn scan_duplicates_at(home: &Path, folder: &Path) -> std::io::Result<DuplicateScanDto> {
    scan_duplicates_with(home, folder, &AtomicBool::new(false), |_| {})
}

/// `scan_duplicates_at` with a cancel flag and a counter of inspected entries.
pub(crate) fn scan_duplicates_with(
    home: &Path,
    folder: &Path,
    cancelled: &AtomicBool,
    progress: impl FnMut(usize),
) -> std::io::Result<DuplicateScanDto> {
    let path = resolve_folder(home, folder);
    let root = SelectedRoot::open(&path)?;
    let preferences = read_preferences(home);
    let mut result = duplicates::scan(
        root.clone(),
        &DuplicateOptions {
            minimum_bytes: preferences.duplicate_minimum_bytes,
            ignore_hidden: preferences.ignore_hidden_files,
        },
        cancelled,
        progress,
    );
    // Iptal: sonuç yok, durum saklanmaz.
    if result.cancelled {
        return Err(super::scan_control::cancelled_error());
    }
    let scope = protection_scope(home, &root);
    result.groups.retain_mut(|group| {
        group.files.retain(|file| !is_protected_file(&scope, file));
        group.selected = vec![false; group.files.len()];
        group.keep = None;
        group.files.len() > 1
    });
    duplicates::protect_oldest(&mut result.groups);
    let groups = result
        .groups
        .iter()
        .map(|group| DuplicateGroupDto {
            keep: group.keep,
            files: group
                .files
                .iter()
                .map(|file| DuplicateFileDto {
                    path: path
                        .join(&file.relative_path)
                        .to_string_lossy()
                        .into_owned(),
                    size_bytes: file.identity.size,
                    modified_unix_seconds: modified_seconds(file),
                    kind: kind_title(FileKindGroup::of_path(&file.relative_path)),
                    display_folder: tilde_folder(home, &path.join(&file.relative_path)),
                })
                .collect(),
        })
        .collect();
    let state_id = store_state(FolderState::Duplicates {
        root,
        groups: result.groups,
    });
    Ok(DuplicateScanDto {
        state_id,
        groups,
        issues: result.issues,
    })
}

/// Move the reviewed duplicate copies to Trash, keeping the chosen keeper.
// Mevcut testlerin çağırdığı Çöp Sepeti yolu; uygulama `_with_mode` kullanır.
#[allow(dead_code)]
pub(crate) fn clean_duplicates_at(
    home: &Path,
    folder: &Path,
    state_id: u64,
    selection: &[DuplicateCleanSelection],
) -> std::io::Result<FolderCleanReportDto> {
    clean_duplicates_with_mode(home, folder, state_id, selection, DisposalMode::Trash)
}

/// İncelenen kopyaları, saklanacak kopyayı koruyarak seçilen biçimle temizler.
pub(crate) fn clean_duplicates_with_mode(
    home: &Path,
    _folder: &Path,
    state_id: u64,
    selection: &[DuplicateCleanSelection],
    mode: DisposalMode,
) -> std::io::Result<FolderCleanReportDto> {
    let home_dir = scanner::open_verified_home(home)?;
    let mut backend = match peek_root(state_id) {
        Some(ref root) => SystemTrash::for_root(&home_dir, root, mode)?,
        None => {
            if mode == DisposalMode::Trash {
                scanner::trash_probe::check_trash(&home_dir)?;
            }
            SystemTrash::with_mode(mode)
        }
    };
    let FolderState::Duplicates { root, mut groups } = take_state(state_id).ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, "Tarama durumu bulunamadı")
    })?
    else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "durum bir yinelenen taraması değil",
        ));
    };
    let mut plan_groups = Vec::new();
    let mut planned_sizes = Vec::new();
    for chosen in selection {
        let group = groups.get_mut(chosen.group_index).ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "geçersiz grup indeksi")
        })?;
        group.keep = Some(chosen.keep_index);
        group.selected = vec![false; group.files.len()];
        for index in &chosen.remove_indexes {
            *group.selected.get_mut(*index).ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::InvalidInput, "geçersiz dosya indeksi")
            })? = true;
        }
        if group.selected.get(chosen.keep_index) == Some(&true) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "tutulacak kopya seçilemez",
            ));
        }
        let keeper = group.files.get(chosen.keep_index).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "tutulacak kopya indeksi grup dışında",
            )
        })?;
        for (file, selected) in group.files.iter().zip(&group.selected) {
            if *selected {
                planned_sizes.push(root.reclaimable(file));
            }
        }
        plan_groups.push(cleanup::SelectedCleanupGroup {
            keeper: Some(keeper.clone()),
            files: group
                .files
                .iter()
                .zip(&group.selected)
                .filter_map(|(file, selected)| selected.then_some(file.clone()))
                .collect(),
        });
    }
    let plan = cleanup::SelectedCleanupPlan {
        groups: plan_groups,
        confirmed: true,
    };
    let cancelled = AtomicBool::new(false);
    let root = root.clone();
    let outcome =
        cleanup::move_selected_plan(&home_dir, &root, &plan, &cancelled, |_| {}, &mut backend);
    finish_folder_report(
        home,
        outcome,
        &planned_sizes,
        StatsCategory::Duplicate,
        mode,
    )
}

/// Scan a folder (or `~/Downloads` when unset) for photos with quality flags.
// İptalsiz sarmalayıcı: testler çağırır; uygulama `_with` kullanır.
#[allow(dead_code)]
pub(crate) fn scan_photos_at(home: &Path, folder: &Path) -> std::io::Result<PhotoScanDto> {
    scan_photos_with(home, folder, &AtomicBool::new(false), |_| {})
}

/// `scan_photos_at` with a cancel flag and a counter of inspected entries.
pub(crate) fn scan_photos_with(
    home: &Path,
    folder: &Path,
    cancelled: &AtomicBool,
    progress: impl FnMut(usize),
) -> std::io::Result<PhotoScanDto> {
    let path = resolve_folder(home, folder);
    let root = SelectedRoot::open(&path)?;
    let mut result = photos::scan(root.clone(), cancelled, progress);
    // Iptal: sonuç yok, durum saklanmaz.
    if result.cancelled {
        return Err(super::scan_control::cancelled_error());
    }
    drop_protected_photos(&mut result, &protection_scope(home, &root));
    let photos_dto = result
        .images
        .iter()
        .map(|image| {
            let quality = image.quality.unwrap_or_default();
            PhotoDto {
                path: path
                    .join(&image.file.relative_path)
                    .to_string_lossy()
                    .into_owned(),
                width: image.dimensions.map_or(0, |(width, _)| width),
                height: image.dimensions.map_or(0, |(_, height)| height),
                size_bytes: image.file.identity.size,
                blurry: quality.blurry,
                dark: quality.dark,
                error: image.error.as_deref().map(super::describe_text),
            }
        })
        .collect();
    let files = result
        .images
        .iter()
        .map(|image| image.file.clone())
        .collect::<Vec<_>>();
    let state_id = store_state(FolderState::Photos { root, files });
    // HEIC/HEIF is never decoded: say so first, with a count, instead of dropping the files.
    let mut issues = Vec::new();
    if !result.unsupported.is_empty() {
        issues.push(format!(
            "{} HEIC/HEIF dosyası bu sürümde desteklenmediği için taranmadı; benzerlik, bulanıklık ve karanlık denetimi bu dosyalara uygulanmadı.",
            result.unsupported.len()
        ));
    }
    issues.extend(
        result
            .issues
            .iter()
            .map(|issue| super::describe_text(issue)),
    );
    Ok(PhotoScanDto {
        state_id,
        photos: photos_dto,
        similar_groups: result.similar_groups,
        issues,
    })
}

/// Move the reviewed photos to Trash.
// Mevcut testlerin çağırdığı Çöp Sepeti yolu; uygulama `_with_mode` kullanır.
#[allow(dead_code)]
pub(crate) fn clean_photos_at(
    home: &Path,
    folder: &Path,
    state_id: u64,
    selection: &[usize],
) -> std::io::Result<FolderCleanReportDto> {
    clean_photos_with_mode(home, folder, state_id, selection, DisposalMode::Trash)
}

/// İncelenen fotoğrafları seçilen biçimle temizler.
pub(crate) fn clean_photos_with_mode(
    home: &Path,
    _folder: &Path,
    state_id: u64,
    selection: &[usize],
    mode: DisposalMode,
) -> std::io::Result<FolderCleanReportDto> {
    let home_dir = scanner::open_verified_home(home)?;
    let mut backend = match peek_root(state_id) {
        Some(ref root) => SystemTrash::for_root(&home_dir, root, mode)?,
        None => {
            if mode == DisposalMode::Trash {
                scanner::trash_probe::check_trash(&home_dir)?;
            }
            SystemTrash::with_mode(mode)
        }
    };
    let FolderState::Photos { root, files } = take_state(state_id).ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, "Tarama durumu bulunamadı")
    })?
    else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "durum bir fotoğraf taraması değil",
        ));
    };
    // Geçersiz bir seçim indeksi sessizce düşürülmemeli; hiçbir dosya
    // taşınmadan tanımlı hata dönmeli (clean_duplicates ile tutarlı).
    let selected_files = selection
        .iter()
        .map(|index| {
            files.get(*index).cloned().ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "geçersiz fotoğraf indeksi",
                )
            })
        })
        .collect::<std::io::Result<Vec<_>>>()?;
    let planned_sizes = selected_files
        .iter()
        .map(|file| root.reclaimable(file))
        .collect::<Vec<_>>();
    let plan = cleanup::SelectedCleanupPlan {
        groups: vec![cleanup::SelectedCleanupGroup {
            keeper: None,
            files: selected_files,
        }],
        confirmed: true,
    };
    let cancelled = AtomicBool::new(false);
    let root = root.clone();
    let outcome =
        cleanup::move_selected_plan(&home_dir, &root, &plan, &cancelled, |_| {}, &mut backend);
    finish_folder_report(home, outcome, &planned_sizes, StatsCategory::Photo, mode)
}

/// Convert a move outcome into a DTO and record successful sizes locally.
fn finish_folder_report(
    home: &Path,
    outcome: std::io::Result<cleanup::CleanupReport>,
    planned_sizes: &[u64],
    category: StatsCategory,
    mode: DisposalMode,
) -> std::io::Result<FolderCleanReportDto> {
    let report = outcome?;
    let mut dto = FolderCleanReportDto::default();
    let mut moved_sizes = Vec::new();
    for (position, (_path, result)) in report.outcomes.iter().enumerate() {
        match result {
            Ok(()) => {
                dto.moved_count += 1;
                if let Some(size) = planned_sizes.get(position) {
                    dto.freed_bytes += size;
                    moved_sizes.push(*size);
                }
            }
            Err(error) => dto
                .issues
                .push(super::issue_line(_path, &super::describe_text(error))),
        }
    }
    super::record_stats_or_issue(
        home,
        if category == StatsCategory::Photo {
            OperationKind::Photos
        } else {
            OperationKind::Duplicates
        },
        category,
        mode,
        &moved_sizes,
        &mut dto.notes,
    );
    Ok(dto)
}

#[tauri::command(async)]
pub fn scan_duplicates(folder: Option<String>) -> Result<DuplicateScanDto, String> {
    let home = super::get_verified_home()?;
    super::scan_control::run(|cancelled, progress| {
        scan_duplicates_with(
            &home,
            Path::new(&folder.unwrap_or_default()),
            cancelled,
            progress,
        )
    })
}

#[tauri::command(async)]
pub fn clean_duplicates(
    state_id: u64,
    groups: Vec<DuplicateCleanSelection>,
    mode: Option<DisposalMode>,
) -> Result<FolderCleanReportDto, String> {
    let home = super::get_verified_home()?;
    let mode = super::resolve_mode(&home, mode);
    clean_duplicates_with_mode(&home, &home, state_id, &groups, mode)
        .map_err(|error| super::describe_error(&error))
}

#[tauri::command(async)]
pub fn scan_photos(folder: Option<String>) -> Result<PhotoScanDto, String> {
    let home = super::get_verified_home()?;
    super::scan_control::run(|cancelled, progress| {
        scan_photos_with(
            &home,
            Path::new(&folder.unwrap_or_default()),
            cancelled,
            progress,
        )
    })
}

#[tauri::command(async)]
pub fn clean_photos(
    state_id: u64,
    selection: Vec<usize>,
    mode: Option<DisposalMode>,
) -> Result<FolderCleanReportDto, String> {
    let home = super::get_verified_home()?;
    let mode = super::resolve_mode(&home, mode);
    clean_photos_with_mode(&home, &home, state_id, &selection, mode)
        .map_err(|error| super::describe_error(&error))
}

/// Native folder picker for custom scan roots (rfd, no shell-out).
#[tauri::command]
pub async fn pick_folder() -> Result<Option<String>, String> {
    let picked = rfd::AsyncFileDialog::new()
        .set_title("Klasör seç")
        .pick_folder()
        .await
        .map(|handle| handle.path().to_string_lossy().into_owned());
    Ok(picked)
}
