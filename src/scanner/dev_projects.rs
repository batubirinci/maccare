//! Atıl geliştirici proje derleme klasörleri tarayıcısı (`node_modules`, `target`, `.next`, `.venv`).
//!
//! Salt okunur ve yetenek-göreli (`cap_std`) yürür; sembolik bağları, farklı aygıtları ve
//! korunan ev ağaçlarını asla izlemez, uygulama paketinin içinde proje aramaz (yalnız tarihine
//! bakar). Ad tek başına kanıt değildir: klasörü oluşturan aracın işaret dosyası aranır.
//! Atıllığa projedeki en yeni dosya karar verir, proje bir git deposundaysa bütün depo;
//! eksiksiz okunamayan proje atıl sayılmaz.

use std::{
    collections::HashSet,
    ffi::{OsStr, OsString},
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, SystemTime},
};

use cap_std::fs::{Dir, Metadata, MetadataExt};

use super::{
    held_bytes, open_components, open_listed,
    roots::SafetyTier,
    selected::{SelectedRoot, is_package},
};

/// Proje ararken inilen derinlik. Bir projenin ya da deponun içinde sınır yoktur: son
/// değişiklik en derindeki dosyada olabilir.
const MAX_SCAN_DEPTH: usize = 6;
const DAY_SECS: u64 = 24 * 60 * 60;
/// Cargo'nun `target` içinde oluşturduğu klasörler (doc.rust-lang.org/cargo/reference/build-cache.html).
/// Özel profil ve `--target` klasörlerinin adı önceden bilinmez; onlar `.cargo-lock`tan tanınır.
const CARGO_FOLDERS: [&str; 7] = [
    "debug",
    "release",
    "doc",
    "package",
    "tmp",
    "cargo-timings",
    ".metabuild",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DevArtifactKind {
    NodeModules,
    CargoTarget,
    NextBuild,
    PythonVenv,
}

impl DevArtifactKind {
    pub fn from_dir_name(name: &str) -> Option<Self> {
        match name {
            "node_modules" => Some(Self::NodeModules),
            "target" => Some(Self::CargoTarget),
            ".next" => Some(Self::NextBuild),
            ".venv" => Some(Self::PythonVenv),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::NodeModules => "node_modules",
            Self::CargoTarget => "Rust target",
            Self::NextBuild => "Next.js .next",
            Self::PythonVenv => "Python .venv",
        }
    }

    pub const fn safety_tier(self) -> SafetyTier {
        SafetyTier::Review
    }

    /// Klasörü gerçekten bu aracın oluşturduğunu gösteren dosyalar (üst klasöre göre).
    const fn markers(self) -> &'static [&'static str] {
        match self {
            Self::NodeModules | Self::NextBuild => &["package.json"],
            Self::CargoTarget => &["Cargo.toml", "target/CACHEDIR.TAG"],
            Self::PythonVenv => &[".venv/pyvenv.cfg"],
        }
    }

    /// İşaret normal bir dosya olmalı: aynı adlı klasör ya da bağlantı kanıt değildir.
    fn is_marked(self, parent: &Dir) -> io::Result<bool> {
        for marker in self.markers() {
            match parent.symlink_metadata(marker) {
                Ok(metadata) if metadata.is_file() => return Ok(true),
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        Ok(false)
    }
}

#[derive(Clone, Debug)]
pub struct StaleDevArtifact {
    pub relative_path: PathBuf,
    pub segments: Vec<String>,
    /// Atıllığına karar veren klasör: içinde bulunduğu depo, yoksa projesi.
    pub activity_root: Vec<String>,
    pub project_name: String,
    pub kind: DevArtifactKind,
    pub size_bytes: u64,
    pub file_count: u64,
    pub inactive_days: u64,
    /// `target` içinde Cargo'nun oluşturmadığı klasör ve dosyalar; temizlenirse onlar da gider.
    pub unknown_entries: Vec<String>,
    pub device: u64,
    pub inode: u64,
}

#[derive(Clone, Debug)]
pub struct DevProjectScan {
    pub artifacts: Vec<StaleDevArtifact>,
    pub issues: Vec<String>,
    pub cancelled: bool,
    pub inspected: usize,
}

/// Bir ağacın en yeni dosyası; `complete` değilse ağaçta okunamayan bir yer vardır.
#[derive(Clone, Copy)]
struct Activity {
    newest: Option<SystemTime>,
    complete: bool,
}

impl Activity {
    const NONE: Self = Self {
        newest: None,
        complete: true,
    };

    fn add(&mut self, other: Self) {
        self.newest = self.newest.max(other.newest);
        self.complete &= other.complete;
    }
}

/// Listelenmiş ama henüz açılmamış bir alt klasör.
struct Listed {
    name: OsString,
    segments: Vec<String>,
    device: u64,
    inode: u64,
}

/// Taranmakta olan klasör. Alt klasörler adla bekler, sırası gelen açılır: yalnız kökten buraya
/// inen zincir açıktır. Bekleyen her kardeşi açık tutmak launchd'nin 256 dosyalık sınırını dolduruyordu.
struct Folder {
    dir: Dir,
    segments: Vec<String>,
    waiting: Vec<Listed>,
    is_repository: bool,
    in_repository: bool,
    /// Bir projenin ya da deponun içinde: etkinliği için her dosyaya bakılır.
    in_project: bool,
    found: Vec<StaleDevArtifact>,
    activity: Activity,
}

/// Seçilen kökün `start` altındaki bölümünde (tarama: boş; temizlemeden önceki yeniden denetim:
/// projenin kendisi) en az `minimum_age` süredir kullanılmayan derleme klasörlerini bulur.
pub fn scan_stale_projects(
    root: &SelectedRoot,
    start: &[String],
    minimum_age: Duration,
    now: SystemTime,
    cancelled: &AtomicBool,
    is_protected: impl FnMut(&[String]) -> bool,
    on_progress: impl FnMut(usize),
) -> io::Result<DevProjectScan> {
    root.revalidate_identity()?;
    let names: Vec<&str> = start.iter().map(String::as_str).collect();
    let dir = open_components(&root.dir, &names)?
        .ok_or_else(|| io::Error::from_raw_os_error(libc::ENOENT))?;
    let mut walk = Walk {
        device: root.device,
        root_name: root
            .path
            .file_name()
            .map_or_else(|| "Projeler".into(), |name| name.to_string_lossy().into()),
        cancelled,
        is_protected,
        on_progress,
        inspected: 0,
        issues: Vec::new(),
    };
    let mut artifacts = Vec::new();
    let mut stack = vec![walk.enter(dir, start.to_vec(), false, false)];
    while let Some(folder) = stack.last_mut() {
        if walk.is_cancelled() {
            break;
        }
        if let Some(next) = folder.waiting.pop() {
            match open_listed(&folder.dir, &next.name, next.device, next.inode) {
                Ok(dir) => {
                    let (in_repository, in_project) = (folder.in_repository, folder.in_project);
                    stack.push(walk.enter(dir, next.segments, in_repository, in_project));
                }
                Err(error) => walk.fail(&mut folder.activity, &next.segments, &error),
            }
            continue;
        }
        // Alt klasörler bitti: klasörün etkinliği artık belli.
        let Some(mut done) = stack.pop() else { break };
        if done.is_repository || !done.in_repository {
            let found = std::mem::take(&mut done.found);
            let age = done
                .activity
                .newest
                .map(|newest| now.duration_since(newest).unwrap_or_default());
            if let Some(age) = age.filter(|age| !found.is_empty() && *age >= minimum_age) {
                if done.activity.complete {
                    artifacts.extend(found.into_iter().map(|artifact| StaleDevArtifact {
                        activity_root: done.segments.clone(),
                        inactive_days: age.as_secs() / DAY_SECS,
                        ..artifact
                    }));
                } else {
                    let name = walk.label(&done.segments);
                    walk.issues
                        .push(format!("{name}: eksiksiz okunamadı; atıl sayılmadı"));
                }
            }
        }
        if let Some(parent) = stack.last_mut() {
            // Depo içindeki projelere bütün depo birlikte karar verir.
            parent.found.append(&mut done.found);
            parent.activity.add(done.activity);
        }
    }

    (walk.on_progress)(walk.inspected);
    let was_cancelled = walk.is_cancelled();
    if was_cancelled {
        artifacts.clear();
    } else {
        artifacts.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    }
    Ok(DevProjectScan {
        artifacts,
        issues: walk.issues,
        cancelled: was_cancelled,
        inspected: walk.inspected,
    })
}

struct Walk<'a, B, P> {
    device: u64,
    root_name: String,
    cancelled: &'a AtomicBool,
    is_protected: B,
    on_progress: P,
    inspected: usize,
    issues: Vec<String>,
}

impl<B: FnMut(&[String]) -> bool, P: FnMut(usize)> Walk<'_, B, P> {
    fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    fn label(&self, segments: &[String]) -> String {
        if segments.is_empty() {
            self.root_name.clone()
        } else {
            segments.join("/")
        }
    }

    /// Okunamayan yer sessizce atlanmaz: adıyla bildirilir ve ağaç eksik sayılır.
    fn fail(&mut self, activity: &mut Activity, segments: &[String], error: &io::Error) {
        activity.complete = false;
        let name = self.label(segments);
        self.issues.push(format!("{name}: {error}"));
    }

    /// Bir klasörün normal dosyalarını sayar, gerçek alt klasörlerini döndürür.
    fn list(
        &mut self,
        dir: &Dir,
        segments: &[String],
        activity: &mut Activity,
        mut on_file: impl FnMut(&Metadata),
    ) -> Vec<Listed> {
        let mut folders = Vec::new();
        let entries = match dir.read_dir(".") {
            Ok(entries) => entries,
            Err(error) => {
                self.fail(activity, segments, &error);
                return folders;
            }
        };
        for entry in entries {
            if self.is_cancelled() {
                break;
            }
            let name = match entry {
                Ok(entry) => entry.file_name(),
                Err(error) => {
                    self.fail(activity, segments, &error);
                    continue;
                }
            };
            self.inspected += 1;
            if self.inspected.is_multiple_of(64) {
                (self.on_progress)(self.inspected);
            }
            let metadata = match dir.symlink_metadata(&name) {
                Ok(metadata) => metadata,
                Err(error) => {
                    self.fail(activity, &below(segments, &name), &error);
                    continue;
                }
            };
            if metadata.file_type().is_symlink() || metadata.dev() != self.device {
                continue;
            }
            if metadata.is_dir() {
                folders.push(Listed {
                    segments: below(segments, &name),
                    name,
                    device: metadata.dev(),
                    inode: metadata.ino(),
                });
            } else if metadata.is_file() {
                // Finder bu dosyayı klasöre yalnız bakılınca da yazar; kullanım sayılmaz.
                if name != ".DS_Store" {
                    activity.newest = activity.newest.max(modified(&metadata));
                }
                on_file(&metadata);
            }
        }
        folders
    }

    /// Bir klasörü okur: derleme klasörlerini ve etkinliklerini ölçer, kalanları sıraya koyar.
    fn enter(
        &mut self,
        dir: Dir,
        segments: Vec<String>,
        in_repository: bool,
        in_project: bool,
    ) -> Folder {
        let mut activity = Activity::NONE;
        let mut is_repository = false;
        let mut build_folders = Vec::new();
        // İçinde proje aranmayan, yalnız etkinliği sayılan klasörler.
        let mut counted_only = Vec::new();
        let mut waiting = Vec::new();
        for folder in self.list(&dir, &segments, &mut activity, |_| {}) {
            if (self.is_protected)(&folder.segments) {
                continue;
            }
            let name = folder.segments.last().map_or("", String::as_str);
            if name == ".git" {
                is_repository = true;
                match git_activity(&dir) {
                    Ok(newest) => activity.newest = activity.newest.max(newest),
                    Err(error) => self.fail(&mut activity, &folder.segments, &error),
                }
                continue;
            }
            let kind = DevArtifactKind::from_dir_name(name);
            match kind.map(|kind| (kind, kind.is_marked(&dir))) {
                Some((kind, Ok(true))) => build_folders.push((folder, kind)),
                Some((_, Err(error))) => self.fail(&mut activity, &folder.segments, &error),
                // İşaretsiz `node_modules` içindeki her paketin kendi `package.json`u vardır.
                Some((DevArtifactKind::NodeModules, Ok(false))) => counted_only.push(folder),
                _ if name.starts_with('.') || is_package(&folder.name) => counted_only.push(folder),
                _ => waiting.push(folder),
            }
        }

        let in_project = in_project || is_repository || !build_folders.is_empty();
        if !in_project {
            counted_only.clear();
            if segments.len() >= MAX_SCAN_DEPTH {
                waiting.clear();
            }
        }
        let project_name = segments.last().unwrap_or(&self.root_name).clone();
        let mut found = Vec::new();
        for (folder, kind) in build_folders {
            let (content, unknown_entries) = self.measure(&dir, &folder, kind);
            activity.add(content.activity);
            found.push(StaleDevArtifact {
                relative_path: folder.segments.iter().collect(),
                segments: folder.segments,
                activity_root: Vec::new(),
                project_name: project_name.clone(),
                kind,
                size_bytes: content.size_bytes,
                file_count: content.file_count,
                inactive_days: 0,
                unknown_entries,
                device: folder.device,
                inode: folder.inode,
            });
        }
        for folder in counted_only {
            activity.add(self.read_tree(&dir, &folder).activity);
        }
        Folder {
            dir,
            segments,
            waiting,
            is_repository,
            in_repository: in_repository || is_repository,
            in_project,
            found,
            activity,
        }
    }

    fn measure(
        &mut self,
        parent: &Dir,
        folder: &Listed,
        kind: DevArtifactKind,
    ) -> (Content, Vec<String>) {
        let mut content = self.read_tree(parent, folder);
        let mut unknown_entries = Vec::new();
        if kind == DevArtifactKind::CargoTarget {
            match open_listed(parent, &folder.name, folder.device, folder.inode)
                .and_then(|target| not_made_by_cargo(&target))
            {
                Ok(names) => unknown_entries = names,
                Err(error) => self.fail(&mut content.activity, &folder.segments, &error),
            }
        }
        (content, unknown_entries)
    }

    /// Bir alt ağacın bütün dosyaları.
    fn read_tree(&mut self, parent: &Dir, folder: &Listed) -> Content {
        let mut content = Content {
            size_bytes: 0,
            file_count: 0,
            counted_links: HashSet::new(),
            activity: Activity::NONE,
        };
        let mut stack = Vec::from_iter(self.read_folder(parent, folder, &mut content));
        while let Some((dir, waiting)) = stack.last_mut() {
            if self.is_cancelled() {
                break;
            }
            match waiting.pop() {
                Some(next) => {
                    let opened = self.read_folder(dir, &next, &mut content);
                    stack.extend(opened);
                }
                None => {
                    stack.pop();
                }
            }
        }
        content
    }

    fn read_folder(
        &mut self,
        parent: &Dir,
        folder: &Listed,
        content: &mut Content,
    ) -> Option<(Dir, Vec<Listed>)> {
        match open_listed(parent, &folder.name, folder.device, folder.inode) {
            Ok(dir) => {
                let waiting =
                    self.list(&dir, &folder.segments, &mut content.activity, |metadata| {
                        content.file_count += 1;
                        // Sabit bağlantının verisi ağaçta bir kez sayılır.
                        if metadata.nlink() <= 1 || content.counted_links.insert(metadata.ino()) {
                            content.size_bytes =
                                content.size_bytes.saturating_add(held_bytes(metadata));
                        }
                    });
                Some((dir, waiting))
            }
            Err(error) => {
                self.fail(&mut content.activity, &folder.segments, &error);
                None
            }
        }
    }
}

struct Content {
    size_bytes: u64,
    file_count: u64,
    counted_links: HashSet<u64>,
    activity: Activity,
}

fn below(segments: &[String], name: &OsStr) -> Vec<String> {
    let mut path = segments.to_vec();
    path.push(name.to_string_lossy().into_owned());
    path
}

fn modified(metadata: &Metadata) -> Option<SystemTime> {
    metadata.modified().ok().map(|time| time.into_std())
}

/// Deponun son kullanımı: `git add`, `status`, `commit`, `checkout` bu iki dosyayı yazar. Kalanı
/// sayılmaz; arka plandaki bir `git fetch` de `FETCH_HEAD` ve nesne yazar.
fn git_activity(repository: &Dir) -> io::Result<Option<SystemTime>> {
    let mut newest = None;
    for (folder, file) in [(&[".git"][..], "index"), (&[".git", "logs"][..], "HEAD")] {
        let Some(dir) = open_components(repository, folder)? else {
            continue;
        };
        match dir.symlink_metadata(file) {
            Ok(metadata) => newest = newest.max(modified(&metadata)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(newest)
}

/// `target` içinde Cargo'nun oluşturmadığı klasör ve dosyaların adları. Cargo'nun kendi dosyaları
/// gizlidir (`.rustc_info.json`), `CACHEDIR.TAG` dışında; bağlantının hedefine zaten dokunulmaz.
fn not_made_by_cargo(target: &Dir) -> io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in target.entries()? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = entry.file_type()?;
        let known = if kind.is_dir() {
            CARGO_FOLDERS.contains(&name.as_str()) || is_cargo_build(&entry.open_dir()?)?
        } else {
            !kind.is_file() || name.starts_with('.') || name == "CACHEDIR.TAG"
        };
        if !known {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

/// Profil klasörü `.cargo-lock` taşır; `--target` klasöründe onu alttaki profil klasörü taşır.
fn is_cargo_build(folder: &Dir) -> io::Result<bool> {
    for entry in folder.entries()? {
        let entry = entry?;
        let name = entry.file_name();
        let is_lock = |path: &Path| {
            folder
                .symlink_metadata(path)
                .is_ok_and(|metadata| metadata.is_file())
        };
        if (name == ".cargo-lock" && is_lock(Path::new(&name)))
            || (entry.file_type()?.is_dir() && is_lock(&Path::new(&name).join(".cargo-lock")))
        {
            return Ok(true);
        }
    }
    Ok(false)
}
