//! Atıl geliştirici proje derleme klasörleri (`node_modules`, `target`, `.next`, `.venv`)
//! için Tauri IPC komutları.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, atomic::AtomicBool},
    time::{Duration, SystemTime},
};

use serde::{Deserialize, Serialize};

use super::{disk_map::Scope, quick::CleanReportDto};
use crate::{
    cleanup::SystemTrash,
    model::DisposalMode,
    persistence::{ExclusionRules, LocalStore, OperationKind, StatsCategory},
    scanner::{
        self,
        dev_projects::{self, DevProjectScan, StaleDevArtifact},
        selected::SelectedRoot,
    },
};

const KEEP_STATES: usize = 4;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaleDevProjectDto {
    pub segments: Vec<String>,
    pub display_path: String,
    pub project_name: String,
    pub artifact_kind: String,
    pub safety_tier: String,
    pub safety_label: String,
    pub size_bytes: u64,
    pub file_count: u64,
    pub inactive_days: u64,
    /// `target` içinde Cargo'nun oluşturmadığı klasör ve dosyalar; temizlenirse onlar da gider.
    pub unknown_entries: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DevProjectsScanDto {
    pub state_id: u64,
    pub root_path: String,
    pub minimum_age_days: u32,
    pub total_bytes: u64,
    pub items: Vec<StaleDevProjectDto>,
    pub issues: Vec<String>,
}

struct DevProjectState {
    home_path: PathBuf,
    root: SelectedRoot,
    scope: Scope,
    minimum_age: Duration,
    artifacts: Vec<StaleDevArtifact>,
}

static STATES: Mutex<Option<HashMap<u64, DevProjectState>>> = Mutex::new(None);

fn store_state(state: DevProjectState) -> u64 {
    let id = super::next_state_id();
    if let Ok(mut guard) = STATES.lock() {
        let map = guard.get_or_insert_with(HashMap::new);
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

fn root_is_in_protected_tree(scope: &Scope) -> bool {
    match scope {
        Scope::InsideHome(prefix) => {
            !prefix.is_empty()
                && (scanner::disk_map::is_protected(true, prefix)
                    || prefix[0].eq_ignore_ascii_case("library")
                    || prefix[0].starts_with('.'))
        }
        Scope::Unknown => true,
        Scope::AboveHome(_) | Scope::Outside => false,
    }
}

/// Taranmayan ve sunulmayan yollar: korunan ev ağaçları ve kullanıcının hariç tuttukları.
fn is_skipped(
    scope: &Scope,
    excluded: &ExclusionRules,
    root: &SelectedRoot,
    segments: &[String],
) -> bool {
    if scope.is_protected(segments) {
        return true;
    }
    if excluded.is_empty() {
        return false;
    }
    let path = segments
        .iter()
        .fold(root.path.clone(), |path, part| path.join(part));
    let artifact = segments
        .last()
        .and_then(|name| dev_projects::DevArtifactKind::from_dir_name(name))
        .is_some();
    if artifact {
        excluded.protects_selection(&path)
    } else {
        excluded.excludes(&path)
    }
}

/// Taramadan sonra projeye dokunulmuşsa `artifact` neden temizlenmez; `fresh`, aynı projenin
/// taşımadan hemen önceki taramasıdır.
fn changed_since_scan(
    artifact: &StaleDevArtifact,
    fresh: &std::io::Result<DevProjectScan>,
) -> Option<String> {
    let scan = match fresh {
        Ok(scan) => scan,
        Err(error) => return Some(super::describe_error(error)),
    };
    let Some(now) = scan.artifacts.iter().find(|item| {
        item.segments == artifact.segments
            && (item.device, item.inode) == (artifact.device, artifact.inode)
    }) else {
        return Some(
            "proje taramadan sonra kullanılmış ya da değişmiş; dokunulmadı, yeniden tarayın".into(),
        );
    };
    let added: Vec<&str> = now
        .unknown_entries
        .iter()
        .filter(|name| !artifact.unknown_entries.contains(name))
        .map(String::as_str)
        .collect();
    (!added.is_empty()).then(|| {
        format!(
            "taramadan sonra yeni içerik eklenmiş ({}); dokunulmadı, yeniden tarayın",
            added.join(", ")
        )
    })
}

#[allow(dead_code)]
pub(crate) fn scan_dev_projects_at(
    home: &Path,
    root_path: &Path,
    minimum_age_days: u32,
    now: SystemTime,
) -> Result<DevProjectsScanDto, String> {
    scan_dev_projects_with(
        home,
        root_path,
        minimum_age_days,
        now,
        &AtomicBool::new(false),
        |_| {},
    )
    .map_err(|error| super::describe_error(&error))
}

fn scan_dev_projects_with(
    home: &Path,
    root_path: &Path,
    minimum_age_days: u32,
    now: SystemTime,
    cancelled: &AtomicBool,
    progress: impl FnMut(usize),
) -> std::io::Result<DevProjectsScanDto> {
    let (_, home_chain) = scanner::open_verified_chain(home)?;
    let root = SelectedRoot::open(root_path)?;
    let scope = Scope::locate(&home_chain, &root);
    if root_is_in_protected_tree(&scope) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Seçilen klasör korunan sistem veya kullanıcı verileri içinde; proje taraması yapılamaz.",
        ));
    }

    let excluded = LocalStore::exclusion_rules(home);
    if excluded.excludes(root_path) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            excluded
                .integrity_issue()
                .unwrap_or("Seçilen klasör hariç tutma listesinde; taranmadı."),
        ));
    }

    let minimum_age = Duration::from_secs(u64::from(minimum_age_days) * 24 * 60 * 60);
    let scan = dev_projects::scan_stale_projects(
        &root,
        &[],
        minimum_age,
        now,
        cancelled,
        |segments| is_skipped(&scope, &excluded, &root, segments),
        progress,
    )?;
    if scan.cancelled {
        return Err(super::scan_control::cancelled_error());
    }

    let total_bytes = scan
        .artifacts
        .iter()
        .fold(0u64, |acc, item| acc.saturating_add(item.size_bytes));
    let items = scan
        .artifacts
        .iter()
        .map(|item| StaleDevProjectDto {
            segments: item.segments.clone(),
            display_path: item.segments.join("/"),
            project_name: item.project_name.clone(),
            artifact_kind: item.kind.label().to_owned(),
            safety_tier: item.kind.safety_tier().key().to_owned(),
            safety_label: item.kind.safety_tier().label().to_owned(),
            size_bytes: item.size_bytes,
            file_count: item.file_count,
            inactive_days: item.inactive_days,
            unknown_entries: item.unknown_entries.clone(),
        })
        .collect();
    let issues = scan
        .issues
        .iter()
        .map(|issue| super::describe_text(issue))
        .collect();

    let state_id = store_state(DevProjectState {
        home_path: home.to_path_buf(),
        root,
        scope,
        minimum_age,
        artifacts: scan.artifacts,
    });

    Ok(DevProjectsScanDto {
        state_id,
        root_path: root_path.display().to_string(),
        minimum_age_days,
        total_bytes,
        items,
        issues,
    })
}

pub(crate) fn clean_dev_projects_at(
    state_id: u64,
    paths: Vec<Vec<String>>,
    mode: Option<DisposalMode>,
) -> Result<CleanReportDto, String> {
    let (home_path, home_dir, root, scope, minimum_age, selected, mode) = {
        let mut guard = STATES
            .lock()
            .map_err(|_| "Tarama durumu okunamadı; yeniden tarayın.".to_string())?;
        let map = guard
            .as_mut()
            .ok_or_else(|| "Önce proje klasörü taraması yapılmalıdır.".to_string())?;
        let state = map
            .get_mut(&state_id)
            .ok_or_else(|| "Proje taraması güncel değil; klasörü yeniden tarayın.".to_string())?;

        if root_is_in_protected_tree(&state.scope) {
            return Err("Korunan klasörler temizlenemez.".to_string());
        }

        let home_path = state.home_path.clone();
        let mode = super::resolve_mode(&home_path, mode);
        let home_dir = scanner::open_verified_home(&home_path)
            .map_err(|e| format!("Kullanıcı klasörü açılamadı: {}", super::describe_error(&e)))?;

        // Ön kontrol: harici disk veya Çöp Sepeti uygunluğu doğrulanmadan durum tüketilmez.
        SystemTrash::for_root(&home_dir, &state.root, mode)
            .map_err(|e| super::describe_error(&e))?;

        let mut chosen = Vec::new();
        let mut remaining = Vec::new();
        for artifact in std::mem::take(&mut state.artifacts) {
            if paths.contains(&artifact.segments) {
                chosen.push(artifact);
            } else {
                remaining.push(artifact);
            }
        }
        state.artifacts = remaining;

        (
            home_path,
            home_dir,
            state.root.clone(),
            state.scope.clone(),
            state.minimum_age,
            chosen,
            mode,
        )
    };

    let mut trash =
        SystemTrash::for_root(&home_dir, &root, mode).map_err(|e| super::describe_error(&e))?;
    let mut moved_count = 0usize;
    let mut failed_count = 0usize;
    let mut freed_bytes = 0u64;
    let mut issues = Vec::new();
    let mut notes = Vec::new();
    let mut recorded_sizes = Vec::new();

    let excluded = LocalStore::exclusion_rules(&home_path);
    // Yaş onay beklerken eskir: her proje, ilk klasörü taşınmadan hemen önce yeniden taranır.
    let mut rechecked: HashMap<&[String], std::io::Result<DevProjectScan>> = HashMap::new();
    for artifact in &selected {
        let abs_path = root.path.join(&artifact.relative_path);
        if scope.is_protected(&artifact.segments) || excluded.protects_selection(&abs_path) {
            failed_count += 1;
            issues.push(super::issue_line(
                &artifact.relative_path,
                excluded
                    .integrity_issue()
                    .unwrap_or("korunan veya hariç tutulan klasör temizlenemez"),
            ));
            continue;
        }
        let fresh = rechecked.entry(&artifact.activity_root).or_insert_with(|| {
            dev_projects::scan_stale_projects(
                &root,
                &artifact.activity_root,
                minimum_age,
                SystemTime::now(),
                &AtomicBool::new(false),
                |segments| is_skipped(&scope, &excluded, &root, segments),
                |_| {},
            )
        });
        if let Some(reason) = changed_since_scan(artifact, fresh) {
            failed_count += 1;
            issues.push(super::issue_line(&artifact.relative_path, &reason));
            continue;
        }
        match trash.move_directory(
            &home_dir,
            &root,
            &artifact.relative_path,
            artifact.device,
            artifact.inode,
        ) {
            Ok(()) => {
                moved_count += 1;
                freed_bytes = freed_bytes.saturating_add(artifact.size_bytes);
                recorded_sizes.push(artifact.size_bytes);
            }
            Err(err) => {
                failed_count += 1;
                issues.push(super::issue_line(
                    &artifact.relative_path,
                    &super::describe_error(&err),
                ));
            }
        }
    }

    super::record_stats_or_issue(
        &home_path,
        OperationKind::QuickClean,
        StatsCategory::Development,
        mode,
        &recorded_sizes,
        &mut notes,
    );

    Ok(CleanReportDto {
        moved_count,
        failed_count,
        cancelled_count: 0,
        freed_bytes,
        issues,
        notes,
    })
}

#[tauri::command]
pub async fn scan_dev_projects(
    path: String,
    guide_id: Option<u64>,
) -> Result<DevProjectsScanDto, String> {
    let home = super::get_verified_home()?;
    let target = PathBuf::from(&path);
    if !target.is_absolute() {
        return Err("Geçerli bir klasör yolu seçin.".to_string());
    }
    let min_days = LocalStore::read_preferences(&home)
        .value
        .clutter_minimum_age_days;
    super::scan_control::run_scoped(guide_id, |cancelled, progress| {
        scan_dev_projects_with(
            &home,
            &target,
            min_days,
            SystemTime::now(),
            cancelled,
            progress,
        )
    })
}

#[tauri::command]
pub async fn clean_dev_projects(
    state_id: u64,
    paths: Vec<Vec<String>>,
    mode: Option<DisposalMode>,
) -> Result<CleanReportDto, String> {
    clean_dev_projects_at(state_id, paths, mode)
}
