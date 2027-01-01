//! Phase 5A: read-only app inventory and narrowly scoped cleanup previews.
//! Never materializes a cleanup from a webview path. A caller can only consume a
//! previously reviewed index after comparing this snapshot with a fresh scan.
#![allow(dead_code)] // scanner-only test binaries do not include Tauri callers.
use cap_std::fs::{Dir, Metadata, MetadataExt, OpenOptions, OpenOptionsExt};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    ffi::{OsStr, OsString},
    io::{self, Read},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::SystemTime,
};

const MAX_ENTRIES: usize = 500_000;
const MAX_DEPTH: usize = 64;
const PLIST_LIMIT: u64 = 1024 * 1024;
const VENDORS: &[&str] = &[
    "com.apple",
    "group.com.apple",
    "com.microsoft",
    "com.adobe",
    "com.google",
    "com.jetbrains",
    "org.mozilla",
    "com.oracle",
    "com.docker",
    "org.virtualbox",
    "com.vmware",
    "com.parallels",
    "com.crowdstrike",
    "com.jamfsoftware",
    "com.fortinet",
    "com.sentinelone",
];
const LOCATIONS: &[(&[&str], &str)] = &[
    (&["Library", "Application Support"], "Destek dosyaları"),
    (&["Library", "Caches"], "Önbellekler"),
    (&["Library", "Preferences"], "Tercihler"),
    (&["Library", "Saved Application State"], "Pencere durumu"),
    (&["Library", "Containers"], "Kapsayıcılar"),
    (&["Library", "HTTPStorages"], "Ağ önbelleği"),
    (&["Library", "Logs"], "Günlükler"),
];
fn invalid(s: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s.to_owned())
}
fn blocked(s: &str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, s.to_owned())
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Orphans,
    Reset(PathBuf),
}
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Activity {
    Running,
    Stopped,
    Unknown,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub id: String,
    pub path: PathBuf,
    pub dev: u64,
    pub ino: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub location: &'static [&'static str],
    pub category: &'static str,
    pub name: OsString,
    pub device: u64,
    pub inode: u64,
    pub modified: SystemTime,
    pub is_dir: bool,
    pub bytes: u64,
}
impl Item {
    pub fn relative(&self) -> PathBuf {
        let mut p: PathBuf = self.location.iter().collect();
        p.push(&self.name);
        p
    }
}
#[derive(Clone, Debug)]
pub struct Review {
    pub target: Option<App>,
    pub items: Vec<Item>,
    pub issues: Vec<String>,
}
/// Apple'ın kendi uygulama bağlantıları: güncel macOS'te `/Applications/Safari.app`in sahibi root,
/// hedefi `/System` altındadır. Yalnız bunlar atlanır: hedef Apple'ındır, kaldırılmaz ve
/// kalıntısı sunulmaz. Başka her bağlantı bir sahibi gizleyebilir, envanteri eksik bırakır.
/// Testler sahibi ve ağacı kendileri verir.
#[derive(Clone, Debug)]
pub struct SystemLinks {
    pub owner: u32,
    pub tree: PathBuf,
}
impl SystemLinks {
    pub fn native() -> Self {
        Self {
            owner: 0,
            tree: PathBuf::from("/System"),
        }
    }
    /// `link`in üst klasörü doğrulanmış, `metadata`sı bağlantının kendisinindir (`lstat`).
    pub fn contains(&self, link: &Path, metadata: &Metadata) -> bool {
        metadata.file_type().is_symlink()
            && metadata.uid() == self.owner
            && link.file_name().is_some_and(app_name)
            && std::fs::canonicalize(link).is_ok_and(|target| {
                // `/System/Volumes/Data` kullanıcı verisinin bölümüdür, Apple'ın ağacı değil.
                target.starts_with(&self.tree)
                    && !target.starts_with(self.tree.join("Volumes/Data"))
            })
    }
}
/// Envanterin kökleri; her biri çağıran tarafından bağlantı izlenmeden açılır. `user` yoksa
/// `~/Applications` klasörü yoktur: macOS onu kendisi oluşturmaz.
pub struct Roots {
    pub shared: (PathBuf, Dir),
    pub user: Option<(PathBuf, Dir)>,
    pub system: (PathBuf, Dir),
    pub links: SystemLinks,
}
struct Budget<'a> {
    n: usize,
    cancel: &'a AtomicBool,
    progress: &'a dyn Fn(usize),
}
impl Budget<'_> {
    fn step(&mut self, depth: usize) -> io::Result<()> {
        self.n += 1;
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Tarama iptal edildi.",
            ));
        }
        if self.n > MAX_ENTRIES || depth > MAX_DEPTH {
            return Err(invalid(
                "Güvenli tarama sınırına ulaşıldı; işlem yapılmadı.",
            ));
        }
        if self.n == 1 || self.n.is_multiple_of(128) {
            (self.progress)(self.n);
        }
        Ok(())
    }
}
fn open_child(d: &Dir, n: &OsStr) -> io::Result<Dir> {
    let parent_dev = d.dir_metadata()?.dev();
    let before = d.symlink_metadata(n)?;
    if !before.is_dir() || before.dev() != parent_dev {
        return Err(invalid("Farklı aygıt veya gerçek olmayan klasör."));
    }
    let child = d.open_dir(n)?;
    let now = child.dir_metadata()?;
    if (now.dev(), now.ino()) != (before.dev(), before.ino()) {
        return Err(invalid("Klasör kimliği değişti."));
    }
    Ok(child)
}
fn optional_path(d: &Dir, parts: &[&str]) -> io::Result<Option<Dir>> {
    let mut dir = d.try_clone()?;
    for p in parts {
        match open_child(&dir, p.as_ref()) {
            Ok(k) => dir = k,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        }
    }
    Ok(Some(dir))
}
fn bundle_id(app: &Dir) -> io::Result<String> {
    let contents = open_child(app, "Contents".as_ref())?;
    let before = contents.symlink_metadata("Info.plist")?;
    if !before.is_file()
        || before.dev() != contents.dir_metadata()?.dev()
        || before.len() > PLIST_LIMIT
    {
        return Err(invalid("Paketin Info.plist dosyası doğrulanamadı."));
    }
    let mut opts = OpenOptions::new();
    opts.read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    let mut f = contents.open_with("Info.plist", &opts)?;
    let after = f.metadata()?;
    if !after.is_file() || (after.dev(), after.ino()) != (before.dev(), before.ino()) {
        return Err(invalid("Info.plist kimliği değişti."));
    }
    let mut bytes = vec![];
    (&mut f).take(PLIST_LIMIT + 1).read_to_end(&mut bytes)?;
    let final_entry = contents.symlink_metadata("Info.plist")?;
    if !final_entry.is_file()
        || (
            after.dev(),
            after.ino(),
            after.ctime(),
            after.ctime_nsec(),
            after.len(),
        ) != (
            final_entry.dev(),
            final_entry.ino(),
            final_entry.ctime(),
            final_entry.ctime_nsec(),
            final_entry.len(),
        )
    {
        return Err(invalid("Okuma sırasında Info.plist değişti."));
    }
    if bytes.len() as u64 > PLIST_LIMIT {
        return Err(invalid("Info.plist çok büyük."));
    }
    let v = plist::Value::from_reader(io::Cursor::new(bytes))
        .map_err(|_| invalid("Info.plist okunamadı."))?;
    let id = v
        .as_dictionary()
        .and_then(|d| d.get("CFBundleIdentifier"))
        .and_then(plist::Value::as_string)
        .filter(|s| !s.is_empty() && s.len() <= 255 && s.trim() == *s)
        .ok_or_else(|| invalid("CFBundleIdentifier doğrulanamadı."))?;
    Ok(id.to_ascii_lowercase())
}
fn app_name(n: &OsStr) -> bool {
    Path::new(n)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("app"))
}
#[derive(Default)]
struct Inventory {
    ids: BTreeSet<String>,
    owners: HashMap<String, usize>,
    apps: Vec<App>,
}
fn inventory_walk(
    d: &Dir,
    path: &Path,
    depth: usize,
    helpers: bool,
    links: &SystemLinks,
    out: &mut Inventory,
    b: &mut Budget,
) -> io::Result<()> {
    let before = d.dir_metadata()?;
    for e in d.entries()? {
        b.step(depth)?;
        let n = e?.file_name();
        let meta = d.symlink_metadata(&n)?;
        if links.contains(&path.join(&n), &meta) {
            continue;
        }
        if app_name(&n) {
            let child = open_child(d, &n)?;
            let id = bundle_id(&child)?;
            *out.owners.entry(id.clone()).or_default() += 1;
            out.ids.insert(id.clone());
            let p = path.join(&n);
            if !helpers {
                out.apps.push(App {
                    id,
                    path: p.clone(),
                    dev: meta.dev(),
                    ino: meta.ino(),
                });
            }
            if let Some(h) = optional_path(&child, &["Contents", "Library", "LoginItems"])? {
                inventory_walk(
                    &h,
                    &p.join("Contents/Library/LoginItems"),
                    depth + 1,
                    true,
                    links,
                    out,
                    b,
                )?;
            }
        } else if meta.is_dir() {
            let sub = open_child(d, &n)?;
            inventory_walk(&sub, &path.join(&n), depth + 1, helpers, links, out, b)?;
        } else if meta.file_type().is_symlink() {
            // Unknown directory links could conceal an application's owner. Do not follow them.
            // A regular non-.app link cannot establish completeness either.
            return Err(invalid(
                "Uygulama envanterinde doğrulanamayan bir bağlantı var.",
            ));
        }
    }
    let after = d.dir_metadata()?;
    if before.modified()? != after.modified()?
        || before.ctime() != after.ctime()
        || before.ctime_nsec() != after.ctime_nsec()
    {
        return Err(invalid(
            "Uygulama envanteri tarama sırasında değişti; yeniden tarayın.",
        ));
    }
    Ok(())
}
fn valid_id(id: &str) -> bool {
    id.len() <= 255
        && id.split('.').count() >= 3
        && id.split('.').all(|p| {
            !p.is_empty()
                && p.len() <= 63
                && p.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
                && p.as_bytes()[0].is_ascii_alphanumeric()
                && p.as_bytes()[p.len() - 1].is_ascii_alphanumeric()
        })
        && id.as_bytes()[0].is_ascii_alphabetic()
}
fn under(id: &str, base: &str) -> bool {
    id == base || id.strip_prefix(base).is_some_and(|r| r.starts_with('.'))
}
fn system_id(id: &str) -> bool {
    under(id, "com.apple") || under(id, "group.com.apple")
}
fn eligible(id: &str, inv: &Inventory, target: Option<&App>) -> bool {
    if !valid_id(id) || system_id(id) {
        return false;
    }
    if let Some(t) = target {
        return id == t.id;
    }
    if VENDORS.iter().any(|v| under(id, v))
        || inv.ids.contains(id)
        || id
            .match_indices('.')
            .any(|(n, _)| inv.ids.contains(&id[..n]))
    {
        return false;
    }
    let prefix = format!("{id}.");
    inv.ids
        .range(prefix.clone()..)
        .next()
        .is_none_or(|next| !next.starts_with(&prefix))
}
fn size(d: &Dir, device: u64, b: &mut Budget, depth: usize) -> io::Result<u64> {
    let mut total = 0u64;
    for entry in d.entries()? {
        b.step(depth)?;
        let n = entry?.file_name();
        let m = d.symlink_metadata(&n)?;
        if m.dev() != device {
            return Err(invalid("Alt klasörde farklı aygıt."));
        }
        if m.is_dir() {
            total = total.saturating_add(size(&open_child(d, &n)?, device, b, depth + 1)?);
        } else if m.is_file() && m.nlink() == 1 {
            total = total.saturating_add(m.len().min(m.blocks().saturating_mul(512)));
        }
    }
    Ok(total)
}
fn identify(
    roots: &Roots,
    mode: &Mode,
    budget: &mut Budget,
    activity: &dyn Fn(&Path) -> Activity,
) -> io::Result<(Inventory, Option<App>)> {
    let mut inv = Inventory::default();
    let mut root_ids = HashSet::new();
    for (p, d) in [
        Some(&roots.shared),
        roots.user.as_ref(),
        Some(&roots.system),
    ]
    .into_iter()
    .flatten()
    {
        let m = d.dir_metadata()?;
        if !root_ids.insert((m.dev(), m.ino())) {
            return Err(invalid("Yinelenen uygulama kökü."));
        }
        inventory_walk(d, p, 0, false, &roots.links, &mut inv, budget).map_err(|e| {
            io::Error::new(
                e.kind(),
                format!("{}: envanter eksik; işlem yapılmadı ({e})", p.display()),
            )
        })?;
    }
    let target = match mode {
        Mode::Orphans => None,
        Mode::Reset(p) => {
            let app = inv
                .apps
                .iter()
                .find(|a| a.path == *p)
                .ok_or_else(|| invalid("Seçilen paket kurulu uygulama envanterinde değil."))?;
            // System Applications are inventory evidence, never reset targets.
            if app.path.starts_with(&roots.system.0)
                || !valid_id(&app.id)
                || system_id(&app.id)
                || inv.owners.get(&app.id) != Some(&1)
            {
                return Err(blocked(
                    "Paket kimliği benzersiz değil veya sistem tarafından korunuyor.",
                ));
            }
            stopped(activity(&app.path))?;
            Some(app.clone())
        }
    };
    Ok((inv, target))
}
fn id_for<'a>(category: &str, lower: &'a str) -> Option<&'a str> {
    match category {
        "Preferences" => lower.strip_suffix(".plist"),
        "Saved Application State" => lower.strip_suffix(".savedstate"),
        _ => Some(lower),
    }
}
/// Recheck ownership after the potentially long size scan, and again for each individual move.
/// This does not imply an OS lock against a launch or installation immediately after verification.
pub fn verify_owner(
    roots: &Roots,
    review: &Review,
    item: &Item,
    cancel: &AtomicBool,
    activity: &dyn Fn(&Path) -> Activity,
) -> io::Result<()> {
    let mode = review
        .target
        .as_ref()
        .map_or(Mode::Orphans, |a| Mode::Reset(a.path.clone()));
    let mut b = Budget {
        n: 0,
        cancel,
        progress: &|_| {},
    };
    let (inv, target) = identify(roots, &mode, &mut b, activity)?;
    let lower = item
        .name
        .to_str()
        .ok_or_else(|| invalid("Öğe adı okunamadı."))?
        .to_ascii_lowercase();
    let id =
        id_for(item.location[1], &lower).ok_or_else(|| invalid("Öğe adı artık kapsamda değil."))?;
    if target != review.target || !eligible(id, &inv, target.as_ref()) {
        return Err(invalid("Öğenin sahibi değişti; yeniden tarayın."));
    }
    Ok(())
}
pub fn preview(
    home: &Dir,
    roots: &Roots,
    mode: Mode,
    cancel: &AtomicBool,
    progress: &dyn Fn(usize),
    excluded: &dyn Fn(&Path) -> bool,
    activity: &dyn Fn(&Path) -> Activity,
) -> io::Result<Review> {
    let mut budget = Budget {
        n: 0,
        cancel,
        progress,
    };
    let (inv, target) = identify(roots, &mode, &mut budget, activity)?;
    let mut items = vec![];
    let mut issues = vec![];
    for &(location, category) in LOCATIONS {
        let key = location[1];
        if target.is_some() && !matches!(key, "Caches" | "Preferences" | "Saved Application State")
        {
            continue;
        }
        let Some(d) = optional_path(home, location)? else {
            continue;
        };
        let device = d.dir_metadata()?.dev();
        for e in d.entries()? {
            budget.step(0)?;
            let n = e?.file_name();
            let Some(lower) = n.to_str().map(str::to_ascii_lowercase) else {
                continue;
            };
            let Some(id) = id_for(key, &lower) else {
                continue;
            };
            if !eligible(id, &inv, target.as_ref()) {
                continue;
            }
            let rel: PathBuf = location.iter().collect();
            if excluded(&rel.join(&n)) {
                continue;
            }
            let m = d.symlink_metadata(&n)?;
            if m.dev() != device
                || if key == "Preferences" {
                    !m.is_file() || m.nlink() != 1
                } else {
                    !m.is_dir()
                }
            {
                continue;
            }
            let bytes = if m.is_dir() {
                match size(&open_child(&d, &n)?, device, &mut budget, 0) {
                    Ok(v) => v,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted || budget.n > MAX_ENTRIES => {
                        return Err(e);
                    }
                    Err(_) => {
                        issues.push(format!(
                            "~/{}/{}: eksiksiz doğrulanamadı; atlandı.",
                            rel.display(),
                            n.to_string_lossy()
                        ));
                        continue;
                    }
                }
            } else {
                m.len().min(m.blocks().saturating_mul(512))
            };
            items.push(Item {
                location,
                category,
                name: n,
                device,
                inode: m.ino(),
                modified: m.modified()?.into_std(),
                is_dir: m.is_dir(),
                bytes,
            });
        }
    }
    items.sort_by_cached_key(Item::relative);
    Ok(Review {
        target,
        items,
        issues,
    })
}
pub fn stopped(a: Activity) -> io::Result<()> {
    match a {
        Activity::Stopped => Ok(()),
        Activity::Running => Err(blocked("Uygulama çalışıyor. Önce uygulamayı kapatın.")),
        Activity::Unknown => Err(blocked(
            "Uygulamanın kapalı olduğu doğrulanamadı; işlem yapılmadı.",
        )),
    }
}
pub fn selected<'a>(old: &'a Review, new: &Review, indexes: &[usize]) -> io::Result<Vec<&'a Item>> {
    if old.target != new.target || indexes.is_empty() {
        return Err(invalid("İnceleme değişti veya seçim boş; yeniden tarayın."));
    }
    let mut seen = HashSet::new();
    let fresh: HashMap<PathBuf, &Item> = new.items.iter().map(|i| (i.relative(), i)).collect();
    indexes
        .iter()
        .map(|i| {
            let item = old
                .items
                .get(*i)
                .ok_or_else(|| invalid("Geçersiz seçim."))?;
            if !seen.insert(*i) || fresh.get(&item.relative()).copied() != Some(item) {
                return Err(invalid("Seçim değişti veya yinelendi; yeniden tarayın."));
            }
            Ok(item)
        })
        .collect()
}

// Path components rather than substring: a sibling named Editor.app-old is not the app.
// A relocated copy with the same .app name is intentionally treated as active, not a safe reset.
fn process_in_app(exe: &Path, app: &Path) -> bool {
    exe.starts_with(app)
        || app.file_name().is_some_and(|leaf| {
            exe.ancestors()
                .any(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(leaf)))
        })
}
pub fn process_activity(target: &Path) -> Activity {
    use sysinfo::{
        ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System, UpdateKind, get_current_pid,
    };
    let mut sys = System::new();
    let opts = ProcessRefreshKind::nothing()
        .with_exe(UpdateKind::Always)
        .with_user(UpdateKind::Always);
    if sys.refresh_processes_specifics(ProcessesToUpdate::All, true, opts) == 0 {
        return Activity::Unknown;
    }
    let uid = get_current_pid()
        .ok()
        .and_then(|id| sys.process(id))
        .and_then(|p| p.user_id());
    if uid.is_none() {
        return Activity::Unknown;
    }
    assess_processes(
        target,
        sys.processes()
            .values()
            .filter(|p| p.status() != ProcessStatus::Zombie)
            .map(|p| {
                (
                    p.exe(),
                    p.user_id().is_none() || p.user_id() == uid || p.effective_user_id() == uid,
                )
            }),
    )
}
/// Missing executable information for an unknown/current-user process is not evidence of absence.
pub fn assess_processes<'a>(
    target: &Path,
    processes: impl IntoIterator<Item = (Option<&'a Path>, bool)>,
) -> Activity {
    let mut uncertain = false;
    for (exe, requires_evidence) in processes {
        match exe {
            Some(p) if p.is_absolute() && process_in_app(p, target) => return Activity::Running,
            Some(p) if p.is_absolute() => (),
            _ if requires_evidence => uncertain = true,
            _ => (),
        }
    }
    if uncertain {
        Activity::Unknown
    } else {
        Activity::Stopped
    }
}
