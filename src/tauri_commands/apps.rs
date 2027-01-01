//! Application inventory and confirmed bundle uninstall commands.

use std::{path::Path, sync::atomic::AtomicBool};

use serde::{Deserialize, Serialize};

use cap_std::fs::MetadataExt;

use crate::{
    cleanup::{self, FallbackAppTrash, SystemTrash, TrashRecycle},
    model::DisposalMode,
    persistence::{ExclusionRules, LocalStore, OperationKind, StatsCategory},
    scanner::{self, apps::AppBundle, orphans::SystemLinks, selected::SelectedRoot},
};

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppDto {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub last_modified_unix_seconds: u64,
    pub complete: bool,
    /// Ayarlar'daki büyük uygulama eşiğine ulaşıyor mu (eşik 0 ise hiçbiri işaretlenmez).
    pub large: bool,
    /// "Shared" (/Applications, tüm kullanıcılar) veya "User" (~/Applications).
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
    /// Dosya hatası olmayan bildirimler (ör. istatistik kaydedilemedi). `issues` yalnız dosya
    /// hatalarıdır: arayüz bunları "N öğe taşınamadı" diye sayar.
    #[serde(default)]
    pub notes: Vec<String>,
}

fn modified_seconds(bundle: &AppBundle) -> u64 {
    bundle
        .modified
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0)
}

/// Inventory label: `/Applications` → "Shared", `~/Applications` → "User".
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
            source: "Shared",
        },
        AppScanRoot {
            path: home.join("Applications"),
            source: "User",
        },
    ]
}

/// Inventory `.app` bundles under one Applications folder (read-only).
fn scan_root_at(
    apps_dir: &Path,
    source: &str,
    cancelled: &AtomicBool,
    progress: impl FnMut(usize),
) -> std::io::Result<(AppScanDto, usize)> {
    let root = SelectedRoot::open(apps_dir)?;
    let result = scanner::apps::scan(root.clone(), cancelled, progress);
    if result.cancelled {
        return Err(super::scan_control::cancelled_error());
    }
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
            large: false,
            source: source.to_owned(),
        })
        .collect();
    Ok((
        AppScanDto {
            apps,
            // Çekirdek ham işletim sistemi hatası ve İngilizce sabit taşır: kullanıcıya Türkçe gider.
            issues: result
                .issues
                .iter()
                .map(|issue| super::describe_text(issue))
                .collect(),
        },
        result.inspected,
    ))
}

/// Inventory every Applications root. A missing root is skipped silently;
/// any other open error propagates. When no root can be opened at all, the
/// underlying error is returned. The same `.app` name may appear once per
/// root because the absolute paths differ.
// İptalsiz sarmalayıcı: testler çağırır; uygulama `_with` kullanır.
#[allow(dead_code)]
pub(crate) fn scan_apps_roots(roots: &[AppScanRoot]) -> std::io::Result<AppScanDto> {
    scan_apps_roots_with(roots, &AtomicBool::new(false), |_| {})
}

/// `scan_apps_roots` with a cancel flag and a counter of inspected entries.
pub(crate) fn scan_apps_roots_with(
    roots: &[AppScanRoot],
    cancelled: &AtomicBool,
    mut progress: impl FnMut(usize),
) -> std::io::Result<AppScanDto> {
    let mut merged = AppScanDto::default();
    let mut last_missing = None;
    let mut opened_any = false;
    let mut base = 0;
    for root in roots {
        match scan_root_at(&root.path, root.source, cancelled, |inspected| {
            progress(base + inspected)
        }) {
            Ok((part, inspected)) => {
                base += inspected;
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

/// Kalıcı biçim Çöp'e dokunmaz: `.Trash` yalnız `Trash` biçiminde denetlenir;
/// aynı disk şartı her biçimde geçerlidir.
fn verified_home_for(
    home: &Path,
    root: &SelectedRoot,
    mode: DisposalMode,
) -> std::io::Result<cap_std::fs::Dir> {
    let home_dir = scanner::open_verified_home(home)?;
    let home_device = home_dir.metadata(".")?.dev();
    let trash_ok = mode != DisposalMode::Trash || {
        let trash = home_dir.symlink_metadata(".Trash")?;
        !trash.file_type().is_symlink() && trash.is_dir() && trash.dev() == home_device
    };
    if root.device != home_device {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "Uygulama başka bir diskte; yalnız analiz",
        ));
    }
    if !trash_ok {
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
// Mevcut testlerin çağırdığı Çöp Sepeti yolu; uygulama `_with_mode` kullanır.
#[allow(dead_code)]
pub(crate) fn uninstall_apps_at(
    home: &Path,
    roots: &[AppScanRoot],
    selection: &[String],
) -> std::io::Result<AppCleanReportDto> {
    uninstall_apps_with_mode(home, roots, selection, DisposalMode::Trash)
}

/// `uninstall_apps_at` gövdesi; kalıcı biçimde Finder geri dönüşümüne düşülmez
/// (Çöp'e düşmek kullanıcının seçimini çiğner), hata olduğu gibi raporlanır.
pub(crate) fn uninstall_apps_with_mode(
    home: &Path,
    roots: &[AppScanRoot],
    selection: &[String],
    mode: DisposalMode,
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
        let home_dir = verified_home_for(home, &root, mode)?;
        plans.push((root, root_spec.path.clone(), home_dir, bundles));
    }
    if !matched_any {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "kaldırılacak uygulama seçilmedi",
        ));
    }
    // One all-root preflight. Every requested bundle is checked before the first move.
    let rules = LocalStore::exclusion_rules(home);
    for path in selection {
        rules.require_app(Path::new(path))?;
    }
    let mut total_planned = 0;
    for (root, _, _, bundles) in &plans {
        for bundle in bundles {
            rules.require_app(&root.path.join(&bundle.relative_path))?;
        }
        total_planned += bundles.len();
    }
    let check = |app: &Path| LocalStore::exclusion_rules(home).require_app(app);
    // Phase 2: move every matched bundle; per-bundle failures stay in the
    // report while a pipeline failure aborts with Err.
    let mut dto = AppCleanReportDto::default();
    let mut moved_sizes = Vec::new();
    let mut moved_paths = Vec::new();
    for (root, root_path, home_dir, bundles) in plans {
        let plan = cleanup::AppCleanupPlan {
            bundles,
            confirmed: true,
        };
        let cancelled = AtomicBool::new(false);
        let report = if mode == DisposalMode::Trash {
            cleanup::move_app_plan_with_policy(
                &home_dir,
                &root,
                &plan,
                &cancelled,
                |_| {},
                &check,
                // SystemTrash rename yolu korunur; macOS App Management EPERM'inde
                // native recycle (Finder) fallback'e düşer (spec madde 6).
                &mut FallbackAppTrash::new(SystemTrash::default(), TrashRecycle),
            )
        } else {
            cleanup::move_app_plan_with_policy(
                &home_dir,
                &root,
                &plan,
                &cancelled,
                |_| {},
                &check,
                &mut SystemTrash::with_mode(mode),
            )
        };
        let report = match report {
            Ok(report) => report,
            Err(error) if dto.moved_count + dto.failed_count > 0 => {
                // Another root may already have finished. Preserve its result; do not start more work.
                dto.failed_count = total_planned - dto.moved_count;
                dto.issues.push(super::issue_line(
                    &root_path,
                    &super::describe_error(&error),
                ));
                break;
            }
            Err(error) => return Err(error),
        };
        for (position, (_path, outcome)) in report.outcomes.iter().enumerate() {
            match outcome {
                Ok(()) => {
                    dto.moved_count += 1;
                    if let Some(bundle) = plan.bundles.get(position) {
                        dto.freed_bytes += bundle.logical_bytes;
                        moved_sizes.push(bundle.logical_bytes);
                        moved_paths.push(root_path.join(&bundle.relative_path));
                    }
                }
                Err(error) => {
                    dto.failed_count += 1;
                    dto.issues
                        .push(super::issue_line(_path, &super::describe_text(error)));
                }
            }
        }
    }
    let operation = super::record_operation_or_issue(
        home,
        OperationKind::Application,
        mode,
        &[(StatsCategory::Application, &moved_sizes)],
        None,
        &mut dto.notes,
    );
    // "Kaldır" tek eylemdir: ardından gelen kalıntı temizliği bu işleme katılır.
    if let Ok(mut last) = LAST_UNINSTALL.lock() {
        *last = operation.map(|id| (moved_paths, id));
    }
    Ok(dto)
}

/// App paths of the most recent uninstall and the operation number it was recorded under.
// ponytail: tek global yuva, arayüz bir seferde bir kaldırmayı yürütür.
static LAST_UNINSTALL: std::sync::Mutex<Option<(Vec<std::path::PathBuf>, u64)>> =
    std::sync::Mutex::new(None);

/// `scan_apps_roots_with` plus the "Büyük" mark from the saved `large_app_bytes`
/// (unreadable preferences: the 1 GiB default).
pub(crate) fn scan_apps_at(
    home: &Path,
    roots: &[AppScanRoot],
    cancelled: &AtomicBool,
    progress: impl FnMut(usize),
) -> std::io::Result<AppScanDto> {
    let mut scan = scan_apps_roots_with(roots, cancelled, progress)?;
    let threshold = crate::persistence::LocalStore::read_preferences(home)
        .value
        .large_app_bytes;
    if threshold > 0 {
        for app in &mut scan.apps {
            app.large = app.size_bytes >= threshold;
        }
    }
    Ok(scan)
}

#[tauri::command(async)]
pub fn scan_apps() -> Result<AppScanDto, String> {
    let home = super::get_verified_home()?;
    super::scan_control::run(|cancelled, progress| {
        scan_apps_at(&home, &app_roots(&home), cancelled, progress)
    })
}

#[tauri::command(async)]
pub fn uninstall_apps(
    selection: Vec<String>,
    mode: Option<DisposalMode>,
) -> Result<AppCleanReportDto, String> {
    let home = super::get_verified_home()?;
    let mode = super::resolve_mode(&home, mode);
    uninstall_apps_with_mode(&home, &app_roots(&home), &selection, mode)
        .map_err(|error| super::describe_error(&error))
}

#[path = "name_ownership.rs"]
mod name_ownership;

/// One reviewed leftover scan plus the identity of the app it belongs to.
struct LeftoverState {
    state_id: u64,
    home: std::path::PathBuf,
    app_root: std::path::PathBuf,
    app_relative: std::path::PathBuf,
    app_device: u64,
    app_inode: u64,
    /// Roots searched for another installed copy of the same bundle id.
    roots: Vec<AppScanRoot>,
    /// Includes read-only ownership roots that cannot be selected for uninstall.
    name_roots: Vec<AppScanRoot>,
    links: SystemLinks,
    bundle_id: String,
    items: Vec<scanner::leftovers::Leftover>,
}

impl LeftoverState {
    /// True while the scanned bundle (same dev+ino) is still at its path.
    /// Unreadable roots fail closed with Err.
    fn app_still_present(&self) -> std::io::Result<bool> {
        let root = match SelectedRoot::open(&self.app_root) {
            Ok(root) => root,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error),
        };
        match root.dir.symlink_metadata(&self.app_relative) {
            Ok(meta) => Ok(!meta.file_type().is_symlink()
                && meta.is_dir()
                && meta.dev() == self.app_device
                && meta.ino() == self.app_inode),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }
}

/// A bundle with the same `CFBundleIdentifier` (case-insensitive) that is still
/// installed in one of `roots`, other than `skip` (root path, bundle name). A
/// missing root is skipped, any other open error fails closed.
fn other_installed_copy(
    roots: &[AppScanRoot],
    bundle_id: &str,
    skip: Option<(&Path, &Path)>,
) -> std::io::Result<Option<std::path::PathBuf>> {
    for scan_root in roots {
        let root = match SelectedRoot::open(&scan_root.path) {
            Ok(root) => root,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        for entry in root.dir.read_dir(".")?.flatten() {
            let name = entry.file_name();
            let is_app = Path::new(&name)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("app"));
            if !is_app || skip == Some((scan_root.path.as_path(), Path::new(&name))) {
                continue;
            }
            let Ok(meta) = root.dir.symlink_metadata(&name) else {
                continue;
            };
            if meta.file_type().is_symlink() || !meta.is_dir() {
                continue;
            }
            let Ok(identity) = root
                .dir
                .open_dir(&name)
                .and_then(|dir| scanner::leftovers::read_identity(&dir))
            else {
                continue;
            };
            if identity.bundle_id.eq_ignore_ascii_case(bundle_id) {
                return Ok(Some(scan_root.path.join(&name)));
            }
        }
    }
    Ok(None)
}

/// One-shot leftover review slot: scan stores, clean takes.
// ponytail: single global slot, the UI reviews one uninstall at a time.
static LEFTOVERS: std::sync::Mutex<Option<LeftoverState>> = std::sync::Mutex::new(None);

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LeftoverDto {
    pub index: usize,
    pub category: String,
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LeftoverScanDto {
    pub state_id: u64,
    pub app_name: String,
    pub items: Vec<LeftoverDto>,
    pub total_bytes: u64,
    pub issues: Vec<String>,
}

fn invalid_input(message: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, message.to_owned())
}

/// The legacy uninstall flow shares the same whole-selection protection as app reset.
fn leftover_rules(home: &Path, app: &Path) -> std::io::Result<ExclusionRules> {
    let rules = LocalStore::exclusion_rules(home);
    rules.require_app(app)?;
    Ok(rules)
}

fn leftover_allowed(
    rules: &ExclusionRules,
    home: &Path,
    location: &[&str],
    name: &std::ffi::OsStr,
) -> bool {
    rules.is_empty()
        || !rules.protects_selection(&scanner::leftovers::location_path(home, location, name))
}

fn require_leftover(
    rules: &ExclusionRules,
    home: &Path,
    item: &scanner::leftovers::Leftover,
) -> std::io::Result<()> {
    if leftover_allowed(rules, home, item.location, &item.name) {
        Ok(())
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Seçilen kalıntı artık hariç tutuluyor.",
        ))
    }
}

/// Read the app's Info.plist while it is still in place and list its
/// `~/Library` leftovers for review. Only a direct `.app` child of a known
/// Applications root is accepted.
#[allow(dead_code)]
pub(crate) fn scan_app_leftovers_at(
    home: &Path,
    roots: &[AppScanRoot],
    app_path: &str,
) -> std::io::Result<LeftoverScanDto> {
    scan_app_leftovers_in(home, roots, roots, &SystemLinks::native(), app_path)
}

pub(crate) fn scan_app_leftovers_in(
    home: &Path,
    roots: &[AppScanRoot],
    name_roots: &[AppScanRoot],
    links: &SystemLinks,
    app_path: &str,
) -> std::io::Result<LeftoverScanDto> {
    let (root_path, relative) = roots
        .iter()
        .find_map(|root| {
            let relative = Path::new(app_path).strip_prefix(&root.path).ok()?;
            let is_app = relative.components().count() == 1
                && relative
                    .extension()
                    .is_some_and(|extension| extension == "app");
            is_app.then(|| (root.path.clone(), relative.to_path_buf()))
        })
        .ok_or_else(|| invalid_input("uygulama bilinen bir Uygulamalar klasöründe değil"))?;
    let root = SelectedRoot::open(&root_path)?;
    let meta = root.dir.symlink_metadata(&relative)?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(invalid_input("uygulama gerçek bir paket değil"));
    }
    let app = root_path.join(&relative);
    let rules = leftover_rules(home, &app)?;
    let identity = scanner::leftovers::read_identity(&root.dir.open_dir(&relative)?)?;
    let home_dir = scanner::open_verified_home(home)?;
    let (mut items, mut issues) =
        scanner::leftovers::find(&home_dir, &identity, &app, &|loc, name| {
            leftover_allowed(&rules, home, loc, name)
        });
    let mut omitted = false;
    items.retain(|row| {
        let ok = name_ownership::require(
            name_roots,
            links,
            Some(&app),
            &identity.bundle_id,
            &home_dir,
            row,
        )
        .is_ok();
        omitted |= !ok;
        ok
    });
    if omitted {
        issues.push(
            "Sahibi tek bir uygulama olarak doğrulanamayan ad eşleşmeleri listelenmedi.".into(),
        );
    }
    if let Ok(Some(other)) =
        other_installed_copy(roots, &identity.bundle_id, Some((&root_path, &relative)))
    {
        issues.push(format!(
            "Aynı paket kimliğine sahip başka bir kopya kurulu: {}. Bu kopya kaldırılana kadar kalıntılar silinmez.",
            other.display()
        ));
    }
    let state_id = super::next_state_id();
    let dto = LeftoverScanDto {
        state_id,
        app_name: identity.name.clone(),
        total_bytes: items.iter().map(|item| item.bytes).sum(),
        items: items
            .iter()
            .enumerate()
            .map(|(index, item)| LeftoverDto {
                index,
                category: item.category.to_owned(),
                path: item.display_path(),
                size_bytes: item.bytes,
            })
            .collect(),
        issues,
    };
    *LEFTOVERS
        .lock()
        .map_err(|_| std::io::Error::other("tarama durumu okunamadı; yeniden tarayın"))? =
        Some(LeftoverState {
            state_id,
            home: home.to_path_buf(),
            app_root: root_path,
            app_relative: relative,
            app_device: meta.dev(),
            app_inode: meta.ino(),
            roots: roots.to_vec(),
            name_roots: name_roots.to_vec(),
            links: links.clone(),
            bundle_id: identity.bundle_id,
            items,
        });
    Ok(dto)
}

/// Move the reviewed leftovers at `indexes` to the same-device Trash. While
/// the scanned app is still in place this fails and keeps the scan state;
/// past that check the state is consumed, even when `indexes` is rejected
/// (out of range or duplicated) or a move fails.
// Mevcut testlerin çağırdığı Çöp Sepeti yolu; uygulama `_with_mode` kullanır.
#[allow(dead_code)]
pub(crate) fn clean_app_leftovers_at(
    state_id: u64,
    indexes: &[usize],
) -> std::io::Result<AppCleanReportDto> {
    clean_app_leftovers_with_mode(state_id, indexes, Some(DisposalMode::Trash))
}

/// `clean_app_leftovers_at` gövdesi; biçim kalıntı başına aynı doğrulamadan geçer.
/// Biçim gelmezse varsayılan, taramanın kendi ev klasörünün tercihlerinden
/// okunur (HOME çevresine bakılmaz; Hızlı Temizlik ile aynı).
pub(crate) fn clean_app_leftovers_with_mode(
    state_id: u64,
    indexes: &[usize],
    mode: Option<DisposalMode>,
) -> std::io::Result<AppCleanReportDto> {
    let mut guard = LEFTOVERS
        .lock()
        .map_err(|_| std::io::Error::other("tarama durumu okunamadı; yeniden tarayın"))?;
    let state = match guard.as_ref() {
        Some(state) if state.state_id == state_id => state,
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Kalıntı taraması bulunamadı",
            ));
        }
    };
    if state.app_still_present()? {
        return Err(invalid_input(
            "Uygulama hâlâ yerinde; önce uygulamayı kaldırın",
        ));
    }
    // Aynı kimlikli başka kopya kuruluysa kalıntılar onun verisidir: reddet, taramayı koru.
    if let Some(other) = other_installed_copy(&state.roots, &state.bundle_id, None)? {
        return Err(invalid_input(&format!(
            "Aynı paket kimliğine sahip başka bir kopya hâlâ kurulu ({}); kalıntılar silinmedi, o kopyayı kaldırdıktan sonra tekrar deneyin",
            other.display()
        )));
    }
    let app_path = state.app_root.join(&state.app_relative);
    let LeftoverState {
        home,
        items,
        name_roots,
        links,
        bundle_id,
        ..
    } = guard.take().expect("az önce doğrulandı");
    // Bu uygulamanın kaldırması en son kaldırmaysa kalıntı temizliği o işleme katılır.
    let join = LAST_UNINSTALL.lock().ok().and_then(|last| {
        last.as_ref()
            .filter(|(paths, _)| paths.contains(&app_path))
            .map(|(_, id)| *id)
    });
    drop(guard);
    let mode = super::resolve_mode(&home, mode);
    let mut seen = std::collections::HashSet::new();
    if indexes
        .iter()
        .any(|&index| index >= items.len() || !seen.insert(index))
    {
        return Err(invalid_input("geçersiz veya yinelenen kalıntı indeksi"));
    }
    // Reject the entire selection before touching any row, even if the protected row is last.
    let rules = leftover_rules(&home, &app_path)?;
    let home_dir = scanner::open_verified_home(&home)?;
    for &index in indexes {
        require_leftover(&rules, &home, &items[index])?;
        name_ownership::require(
            &name_roots,
            &links,
            None,
            &bundle_id,
            &home_dir,
            &items[index],
        )?;
    }
    if mode == DisposalMode::Trash {
        scanner::trash_probe::check_trash(&home_dir)?;
    }
    let mut trash = SystemTrash::with_mode(mode);
    let mut dto = AppCleanReportDto::default();
    let mut sizes = Vec::new();
    for (position, &index) in indexes.iter().enumerate() {
        let item = &items[index];
        // Settings may have changed again since the batch preflight. Stop remaining work on doubt.
        if let Err(error) = leftover_rules(&home, &app_path)
            .and_then(|current| require_leftover(&current, &home, item))
            .and_then(|()| {
                name_ownership::require(&name_roots, &links, None, &bundle_id, &home_dir, item)
            })
        {
            dto.failed_count += indexes.len() - position;
            dto.issues.push(super::issue_line(
                Path::new(&item.display_path()),
                &super::describe_error(&error),
            ));
            break;
        }
        match trash.move_leftover(&home_dir, item) {
            Ok(()) => {
                dto.moved_count += 1;
                dto.freed_bytes += item.bytes;
                sizes.push(item.bytes);
            }
            Err(error) => {
                dto.failed_count += 1;
                dto.issues.push(super::issue_line(
                    Path::new(&item.display_path()),
                    &super::describe_error(&error),
                ));
            }
        }
    }
    super::record_operation_or_issue(
        &home,
        OperationKind::Application,
        mode,
        &[(StatsCategory::Application, &sizes)],
        join,
        &mut dto.notes,
    );
    Ok(dto)
}

#[tauri::command(async)]
pub fn scan_app_leftovers(app_path: String) -> Result<LeftoverScanDto, String> {
    let home = super::get_verified_home()?;
    let roots = app_roots(&home);
    let mut owners = roots.clone();
    owners.push(AppScanRoot {
        path: "/System/Applications".into(),
        source: "System",
    });
    scan_app_leftovers_in(&home, &roots, &owners, &SystemLinks::native(), &app_path)
        .map_err(|error| super::describe_error(&error))
}

#[tauri::command(async)]
pub fn clean_app_leftovers(
    state_id: u64,
    indexes: Vec<usize>,
    mode: Option<DisposalMode>,
) -> Result<AppCleanReportDto, String> {
    clean_app_leftovers_with_mode(state_id, &indexes, mode)
        .map_err(|error| super::describe_error(&error))
}
