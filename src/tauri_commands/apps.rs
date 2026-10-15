//! Application inventory and confirmed bundle uninstall commands.

use std::{path::Path, sync::atomic::AtomicBool};

use serde::{Deserialize, Serialize};

use cap_std::fs::MetadataExt;

use crate::{
    cleanup::{self, FallbackAppTrash, SystemTrash, TrashRecycle},
    persistence::{OperationKind, StatsCategory},
    scanner::{self, apps::AppBundle, selected::SelectedRoot},
};

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppDto {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub last_modified_unix_seconds: u64,
    pub complete: bool,
    /// "System" (/Applications) veya "User" (~/Applications).
    pub source: String,
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppScanDto {
    pub apps: Vec<AppDto>,
    pub issues: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppCleanReportDto {
    pub moved_count: usize,
    pub failed_count: usize,
    pub freed_bytes: u64,
    pub issues: Vec<String>,
}

fn modified_seconds(bundle: &AppBundle) -> u64 {
    bundle
        .modified
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0)
}

/// Inventory label: `/Applications` → "System", `~/Applications` → "User".
#[derive(Clone, Debug)]
pub(crate) struct AppScanRoot {
    pub(crate) path: std::path::PathBuf,
    pub(crate) source: &'static str,
}

/// Standard scan roots: system-wide `/Applications` and per-user
/// `~/Applications`, in that order.
pub(crate) fn app_roots(home: &Path) -> Vec<AppScanRoot> {
    vec![
        AppScanRoot {
            path: std::path::PathBuf::from("/Applications"),
            source: "System",
        },
        AppScanRoot {
            path: home.join("Applications"),
            source: "User",
        },
    ]
}

/// Inventory `.app` bundles under one Applications folder (read-only).
fn scan_root_at(apps_dir: &Path, source: &str) -> std::io::Result<AppScanDto> {
    let root = SelectedRoot::open(apps_dir)?;
    let result = scanner::apps::scan(root.clone(), &AtomicBool::new(false), |_| {});
    let apps = result
        .bundles
        .iter()
        .map(|bundle| AppDto {
            name: bundle
                .relative_path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path: apps_dir
                .join(&bundle.relative_path)
                .to_string_lossy()
                .into_owned(),
            size_bytes: bundle.logical_bytes,
            last_modified_unix_seconds: modified_seconds(bundle),
            complete: bundle.complete,
            source: source.to_owned(),
        })
        .collect();
    Ok(AppScanDto {
        apps,
        issues: result.issues,
    })
}

/// Inventory every Applications root. A missing root is skipped silently;
/// any other open error propagates. When no root can be opened at all, the
/// underlying error is returned. The same `.app` name may appear once per
/// root because the absolute paths differ.
pub(crate) fn scan_apps_roots(roots: &[AppScanRoot]) -> std::io::Result<AppScanDto> {
    let mut merged = AppScanDto::default();
    let mut last_missing = None;
    let mut opened_any = false;
    for root in roots {
        match scan_root_at(&root.path, root.source) {
            Ok(part) => {
                opened_any = true;
                merged.apps.extend(part.apps);
                merged.issues.extend(part.issues);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                last_missing = Some(error);
            }
            Err(error) => return Err(error),
        }
    }
    if !opened_any {
        return Err(last_missing.unwrap_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "taranacak uygulama kökü bulunamadı",
            )
        }));
    }
    Ok(merged)
}

fn verified_home_for(home: &Path, root: &SelectedRoot) -> std::io::Result<cap_std::fs::Dir> {
    let home_dir = scanner::open_verified_home(home)?;
    let home_device = home_dir.metadata(".")?.dev();
    let trash = home_dir.symlink_metadata(".Trash")?;
    if root.device != home_device
        || trash.file_type().is_symlink()
        || !trash.is_dir()
        || trash.dev() != home_device
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "aygıtlar-arası Çöp Sepeti taşıması desteklenmiyor (yalnız analiz)",
        ));
    }
    Ok(home_dir)
}

/// Move the selected whole `.app` bundles to Trash after revalidation. The
/// selection may span every Applications root; each root is revalidated
/// against the verified home Trash pipeline before anything moves.
pub(crate) fn uninstall_apps_at(
    home: &Path,
    roots: &[AppScanRoot],
    selection: &[String],
) -> std::io::Result<AppCleanReportDto> {
    // Phase 1: match the selection against each root that exists, and
    // validate the same-device Trash pipeline before any mutation.
    let mut plans = Vec::new();
    let mut matched_any = false;
    for root_spec in roots {
        let root = match SelectedRoot::open(&root_spec.path) {
            Ok(root) => root,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        let result = scanner::apps::scan(root.clone(), &AtomicBool::new(false), |_| {});
        let bundles = result
            .bundles
            .iter()
            .filter(|bundle| {
                selection.contains(
                    &root_spec
                        .path
                        .join(&bundle.relative_path)
                        .to_string_lossy()
                        .into_owned(),
                )
            })
            .cloned()
            .collect::<Vec<_>>();
        if bundles.is_empty() {
            continue;
        }
        matched_any = true;
        let home_dir = verified_home_for(home, &root)?;
        plans.push((root, home_dir, bundles));
    }
    if !matched_any {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "kaldırılacak uygulama seçilmedi",
        ));
    }
    // Phase 2: move every matched bundle; per-bundle failures stay in the
    // report while a pipeline failure aborts with Err.
    let mut dto = AppCleanReportDto::default();
    let mut moved_sizes = Vec::new();
    for (root, home_dir, bundles) in plans {
        let plan = cleanup::AppCleanupPlan {
            bundles,
            confirmed: true,
        };
        let cancelled = AtomicBool::new(false);
        let report = cleanup::move_app_plan(
            &home_dir,
            &root,
            &plan,
            &cancelled,
            |_| {},
            // SystemTrash rename yolu korunur; macOS App Management EPERM'inde
            // native recycle (Finder) fallback'e düşer (spec madde 6).
            &mut FallbackAppTrash::new(SystemTrash::default(), TrashRecycle),
        )?;
        for (position, (_path, outcome)) in report.outcomes.iter().enumerate() {
            match outcome {
                Ok(()) => {
                    dto.moved_count += 1;
                    if let Some(bundle) = plan.bundles.get(position) {
                        dto.freed_bytes += bundle.logical_bytes;
                        moved_sizes.push(bundle.logical_bytes);
                    }
                }
                Err(error) => {
                    dto.failed_count += 1;
                    dto.issues.push(format!("{}: {error}", _path.display()));
                }
            }
        }
    }
    super::record_stats_or_issue(
        home,
        OperationKind::Application,
        StatsCategory::Application,
        &moved_sizes,
        &mut dto.issues,
    );
    Ok(dto)
}

#[tauri::command(async)]
pub fn scan_apps() -> Result<AppScanDto, String> {
    let home = super::get_verified_home()?;
    scan_apps_roots(&app_roots(&home)).map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn uninstall_apps(selection: Vec<String>) -> Result<AppCleanReportDto, String> {
    let home = super::get_verified_home()?;
    uninstall_apps_at(&home, &app_roots(&home), &selection).map_err(|error| error.to_string())
}
