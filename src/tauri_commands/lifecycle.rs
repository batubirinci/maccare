//! App reset/orphan review. The preview is read-only; explicit, single-use
//! confirmation can only move the reviewed entries to the user's Trash.
use super::apps::{AppCleanReportDto, LeftoverDto, LeftoverScanDto};
use crate::{
    cleanup::SystemTrash,
    model::DisposalMode,
    persistence::{LocalStore, OperationKind, StatsCategory},
    scanner::{
        self,
        leftovers::Leftover,
        orphans::{self, Mode, Review, Roots, SystemLinks},
    },
};
use cap_std::fs::{Dir, MetadataExt};
use std::{
    io,
    path::{Path, PathBuf},
    sync::{Mutex, atomic::AtomicBool},
};

struct State {
    id: u64,
    home: PathBuf,
    home_key: (u64, u64),
    mode: Mode,
    review: Review,
}
static ACTIVE: Mutex<Option<State>> = Mutex::new(None);
fn stale() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "Önizleme geçerli değil; yeniden tarayın.",
    )
}
fn application_roots(home: &Path) -> [PathBuf; 3] {
    [
        PathBuf::from("/Applications"),
        home.join("Applications"),
        PathBuf::from("/System/Applications"),
    ]
}
pub(crate) struct Context<'a> {
    pub(crate) home: &'a Path,
    pub(crate) roots: [PathBuf; 3],
    pub(crate) links: SystemLinks,
    pub(crate) activity: &'a dyn Fn(&Path) -> orphans::Activity,
}
impl<'a> Context<'a> {
    fn native(home: &'a Path) -> Self {
        Self {
            home,
            roots: application_roots(home),
            links: SystemLinks::native(),
            activity: &orphans::process_activity,
        }
    }
    fn inventory_roots(&self) -> io::Result<Roots> {
        let open = |path: &PathBuf| {
            scanner::open_verified_home(path)
                .map(|dir| (path.clone(), dir))
                .map_err(|e| {
                    io::Error::new(
                        e.kind(),
                        format!(
                            "{} okunamadı; eksik envanterle işlem yapılmaz.",
                            path.display()
                        ),
                    )
                })
        };
        let [shared, user, system] = &self.roots;
        Ok(Roots {
            shared: open(shared)?,
            user: match open(user) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                opened => Some(opened?),
            },
            system: open(system)?,
            links: self.links.clone(),
        })
    }
    fn build(
        &self,
        mode: &Mode,
        cancel: &AtomicBool,
        progress: &dyn Fn(usize),
    ) -> io::Result<(Dir, Review)> {
        let dir = scanner::open_verified_home(self.home)?;
        let rules = LocalStore::exclusion_rules(self.home);
        if let Mode::Reset(p) = mode
            && rules.protects_selection(p)
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Bu uygulama hariç tutuluyor.",
            ));
        }
        let review = orphans::preview(
            &dir,
            &self.inventory_roots()?,
            mode.clone(),
            cancel,
            progress,
            &|rel| rules.protects_selection(&self.home.join(rel)),
            self.activity,
        )?;
        Ok((dir, review))
    }
}
fn preview(mode: Mode, guide_id: Option<u64>) -> Result<LeftoverScanDto, String> {
    let home = super::get_verified_home()?;
    super::scan_control::run_scoped(guide_id, |c, p| {
        preview_at(&Context::native(&home), mode, c, p)
    })
}
pub(crate) fn preview_at(
    context: &Context,
    mode: Mode,
    cancelled: &AtomicBool,
    progress: &dyn Fn(usize),
) -> io::Result<LeftoverScanDto> {
    // A failed replacement scan invalidates its predecessor, not just the visible list.
    *ACTIVE.lock().map_err(|_| stale())? = None;
    let (dir, review) = context.build(&mode, cancelled, progress)?;
    if cancelled.load(std::sync::atomic::Ordering::Relaxed) {
        return Err(super::scan_control::cancelled_error());
    }
    let state_id = super::next_state_id();
    let key = dir.dir_metadata()?;
    let app_name = review
        .target
        .as_ref()
        .and_then(|a| a.path.file_stem())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Sahipsiz kalıntı adayları".to_owned());
    let dto = LeftoverScanDto {
        state_id,
        app_name,
        items: review
            .items
            .iter()
            .enumerate()
            .map(|(index, i)| LeftoverDto {
                index,
                category: i.category.to_owned(),
                path: format!("~/{}", i.relative().display()),
                size_bytes: i.bytes,
            })
            .collect(),
        total_bytes: review
            .items
            .iter()
            .fold(0u64, |a, i| a.saturating_add(i.bytes)),
        issues: review.issues.clone(),
    };
    *ACTIVE.lock().map_err(|_| stale())? = Some(State {
        id: state_id,
        home: context.home.to_path_buf(),
        home_key: (key.dev(), key.ino()),
        mode,
        review,
    });
    Ok(dto)
}
#[tauri::command(async)]
pub fn scan_orphan_leftovers(guide_id: Option<u64>) -> Result<LeftoverScanDto, String> {
    preview(Mode::Orphans, guide_id)
}
#[tauri::command(async)]
pub fn preview_app_reset(app_path: String) -> Result<LeftoverScanDto, String> {
    preview(Mode::Reset(app_path.into()), None)
}

fn take(id: u64) -> io::Result<State> {
    let mut slot = ACTIVE.lock().map_err(|_| stale())?;
    if slot.as_ref().is_none_or(|s| s.id != id) {
        return Err(stale());
    }
    slot.take().ok_or_else(stale)
}
#[tauri::command(async)]
pub fn trash_lifecycle_selection(
    state_id: u64,
    indexes: Vec<usize>,
    confirmed: bool,
    flow: String,
) -> Result<AppCleanReportDto, String> {
    let home = super::get_verified_home()?;
    super::scan_control::run(|c, p| {
        trash_at(
            &Context::native(&home),
            state_id,
            &indexes,
            &flow,
            confirmed,
            c,
            p,
        )
    })
}
pub(crate) fn trash_at(
    context: &Context,
    state_id: u64,
    indexes: &[usize],
    flow: &str,
    confirmed: bool,
    cancel: &AtomicBool,
    progress: &dyn Fn(usize),
) -> io::Result<AppCleanReportDto> {
    if !confirmed {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "İşlem için açık onay gerekiyor.",
        ));
    }
    let state = take(state_id)?;
    if state.home != context.home
        || flow
            != match &state.mode {
                Mode::Orphans => "orphans",
                Mode::Reset(_) => "reset",
            }
    {
        return Err(stale());
    }
    let (dir, fresh) = context.build(&state.mode, cancel, progress)?;
    let m = dir.dir_metadata()?;
    if (m.dev(), m.ino()) != state.home_key {
        return Err(stale());
    }
    let selected = orphans::selected(&state.review, &fresh, indexes)?;
    scanner::trash_probe::check_trash(&dir)?;
    let mut trash = SystemTrash::with_mode(DisposalMode::Trash);
    let mut report = AppCleanReportDto::default();
    let mut sizes = vec![];
    for (n, item) in selected.iter().enumerate() {
        let result = (|| {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return Err(super::scan_control::cancelled_error());
            }
            orphans::verify_owner(
                &context.inventory_roots()?,
                &fresh,
                item,
                cancel,
                context.activity,
            )?;
            let rules = LocalStore::exclusion_rules(&state.home);
            if fresh
                .target
                .as_ref()
                .is_some_and(|t| rules.protects_selection(&t.path))
            {
                return Err(stale());
            }
            if rules.protects_selection(&state.home.join(item.relative())) {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Seçilen yol artık hariç tutuluyor.",
                ));
            }
            trash.move_leftover(
                &dir,
                &Leftover {
                    by_name: false, // Phase 5A uses independent bundle-ID ownership checks.
                    location: item.location,
                    name: item.name.clone(),
                    category: item.category,
                    device: item.device,
                    inode: item.inode,
                    modified: item.modified,
                    is_dir: item.is_dir,
                    bytes: item.bytes,
                },
            )
        })();
        match result {
            Ok(()) => {
                report.moved_count += 1;
                report.freed_bytes = report.freed_bytes.saturating_add(item.bytes);
                sizes.push(item.bytes);
            }
            Err(e) => {
                report.failed_count = selected.len() - n;
                report.issues.push(format!(
                    "~/{}: {} Kalan öğelere dokunulmadı.",
                    item.relative().display(),
                    super::describe_error(&e)
                ));
                break;
            }
        }
    }
    super::record_operation_or_issue(
        &state.home,
        OperationKind::Application,
        DisposalMode::Trash,
        &[(StatsCategory::Application, &sizes)],
        None,
        &mut report.notes,
    );
    Ok(report)
}
