//! Atıl geliştirici proje derleme klasörleri tarayıcısı (`node_modules`, `target`, `.next`, `.venv`).
//!
//! Salt okunur ve yetenek-göreli (`cap_std`) yürür; sembolik bağları, farklı aygıtları ve
//! korunan ev ağaçlarını asla izlemez, uygulama paketinin içinde proje aramaz (yalnız tarihine
//! bakar). Ad tek başına kanıt değildir: klasörü oluşturan aracın işaret dosyası aranır.
//! Atıllığa projedeki en yeni dosya karar verir, proje bir git deposundaysa bütün depo;
//! eksiksiz okunamayan proje atıl sayılmaz.

use std::{
    io,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::{Duration, SystemTime},
};

use cap_std::fs::Dir;

use super::{
    open_components, open_listed,
    roots::SafetyTier,
    selected::{SelectedRoot, is_package},
    tree::{Activity, Content, Listed, TreeReader, modified},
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

/// Taranmakta olan klasör. Alt klasörler adla bekler, sırası gelen açılır (bkz. `tree`).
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
        tree: TreeReader {
            device: root.device,
            root_name: root
                .path
                .file_name()
                .map_or_else(|| "Projeler".into(), |name| name.to_string_lossy().into()),
            date_of: modified,
            cancelled,
            on_progress,
            inspected: 0,
            issues: Vec::new(),
        },
        is_protected,
    };
    let mut artifacts = Vec::new();
    let mut stack = vec![walk.enter(dir, start.to_vec(), false, false)];
    while let Some(folder) = stack.last_mut() {
        if walk.tree.is_cancelled() {
            break;
        }
        if let Some(next) = folder.waiting.pop() {
            match open_listed(&folder.dir, &next.name, next.device, next.inode) {
                Ok(dir) => {
                    let (in_repository, in_project) = (folder.in_repository, folder.in_project);
                    stack.push(walk.enter(dir, next.segments, in_repository, in_project));
                }
                Err(error) => walk.tree.fail(&mut folder.activity, &next.segments, &error),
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
                    let name = walk.tree.label(&done.segments);
                    walk.tree
                        .issues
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

    (walk.tree.on_progress)(walk.tree.inspected);
    let was_cancelled = walk.tree.is_cancelled();
    if was_cancelled {
        artifacts.clear();
    } else {
        artifacts.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    }
    Ok(DevProjectScan {
        artifacts,
        issues: walk.tree.issues,
        cancelled: was_cancelled,
        inspected: walk.tree.inspected,
    })
}

struct Walk<'a, B, P> {
    tree: TreeReader<'a, P>,
    is_protected: B,
}

impl<B: FnMut(&[String]) -> bool, P: FnMut(usize)> Walk<'_, B, P> {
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
        for folder in self.tree.list(&dir, &segments, &mut activity, |_| {}) {
            if (self.is_protected)(&folder.segments) {
                continue;
            }
            let name = folder.segments.last().map_or("", String::as_str);
            if name == ".git" {
                is_repository = true;
                match git_activity(&dir) {
                    Ok(newest) => activity.newest = activity.newest.max(newest),
                    Err(error) => self.tree.fail(&mut activity, &folder.segments, &error),
                }
                continue;
            }
            let kind = DevArtifactKind::from_dir_name(name);
            match kind.map(|kind| (kind, kind.is_marked(&dir))) {
                Some((kind, Ok(true))) => build_folders.push((folder, kind)),
                Some((_, Err(error))) => self.tree.fail(&mut activity, &folder.segments, &error),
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
        let project_name = segments.last().unwrap_or(&self.tree.root_name).clone();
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
            activity.add(self.tree.read_tree(&dir, &folder).activity);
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
        let mut content = self.tree.read_tree(parent, folder);
        let mut unknown_entries = Vec::new();
        if kind == DevArtifactKind::CargoTarget {
            match open_listed(parent, &folder.name, folder.device, folder.inode)
                .and_then(|target| not_made_by_cargo(&target))
            {
                Ok(names) => unknown_entries = names,
                Err(error) => self
                    .tree
                    .fail(&mut content.activity, &folder.segments, &error),
            }
        }
        (content, unknown_entries)
    }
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
