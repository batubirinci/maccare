//! `~/Library/Caches` klasör klasör: her üst klasör bir satırdır ve kimin olduğu adından anlaşılır.
//! Yüklü uygulamanın ve Apple'ın klasöründen yalnız eski dosyalar gider (`scanner::scan`). Bilinen
//! aracın ve tanınmayan klasörün içinden dosya seçilmez: klasör bütün olarak, yalnız içindeki hiçbir
//! şey son günlerde değişmediyse sunulur. Yalnız ad kanıttır, o yüzden tanınmayan klasör arayüzde
//! işaretsiz gelir.

use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
    rc::Rc,
    sync::atomic::AtomicBool,
    time::{Duration, SystemTime},
};

use cap_std::fs::{Dir, MetadataExt};

use super::{
    leftovers::{self, AppIdentity},
    open_listed, open_root, open_verified_home,
    roots::RootKind,
    selected::SelectedRoot,
    tree::{Listed, TreeReader, modified_or_placed},
};

/// Klasör dışındaki dosyaların satırı; hiçbir klasörün adı olamaz.
pub const LOOSE: &str = ".";

/// Önbelleğini boş bulunca kendisi yeniden dolduran araçlar, macOS'teki satır anahtarıyla. İkisi de
/// aracın kendi belgesinden ya da kaynak kodundan doğrulandı. Bilerek dışarıda kalanlar: içeriği
/// yalnız bir kurulum komutuyla dönen (`ms-playwright`, `Cypress`, `helm`) ya da önbellekten fazlasını
/// tutan klasörler (`deno`: komut geçmişi, `gopls`: hata raporları, `ccache`: kendi ayar dosyası,
/// `Coursier`: kurulu JVM'ler, `org.R-project.R`: projelerin bağlandığı paketler).
const TOOLS: [(&str, &str); 13] = [
    ("CocoaPods", "CocoaPods"),
    ("Mozilla.sccache", "sccache"),
    ("electron", "Electron"),
    ("electron-builder", "electron-builder"),
    ("go-build", "Go"),
    ("golangci-lint", "golangci-lint"),
    ("next-swc", "Next.js"),
    ("node-gyp", "node-gyp"),
    ("org.carthage.CarthageKit", "Carthage"),
    ("org.swift.swiftpm", "Swift Package Manager"),
    ("pypoetry/artifacts", "Poetry"),
    ("pypoetry/cache", "Poetry"),
    ("typescript", "TypeScript"),
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Owner {
    App(String),
    Apple,
    Tool(&'static str),
    Unknown,
}

impl Owner {
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::App(name) => Some(name),
            Self::Apple => Some("Apple"),
            Self::Tool(name) => Some(name),
            Self::Unknown => None,
        }
    }

    /// Uygulama klasörünü sürekli kullanır: bütünü değil, eski dosyaları gider.
    const fn is_cleaned_by_file(&self) -> bool {
        matches!(self, Self::App(_) | Self::Apple)
    }
}

/// Yüklü uygulamaların kimlikleri ve adları. Yalnız olumlu kanıttır: okunamayan bir uygulama ya da
/// klasör burada görünmez, önbelleği de işaretsiz gelir; tarama bunun için durmaz.
#[derive(Default)]
pub struct InstalledApps {
    /// `(kimlik ya da ad, görünen ad)`
    ids: Vec<(String, String)>,
    names: Vec<(String, String)>,
}

/// `/Applications/Setapp/X.app` ve `/Applications/Üretici/Ürün/X.app` da yüklüdür.
const MAX_APP_DEPTH: usize = 2;

impl InstalledApps {
    pub fn read(folders: &[PathBuf]) -> Self {
        let mut apps = Self::default();
        for folder in folders {
            if let Ok(folder) = open_verified_home(folder) {
                // Okunamayan klasör olumlu kanıt vermez; sonucu değiştirmez.
                let _ = apps.collect(&folder, 0);
            }
        }
        apps
    }

    fn collect(&mut self, folder: &Dir, depth: usize) -> io::Result<()> {
        let device = folder.metadata(".")?.dev();
        for entry in folder.entries()?.flatten() {
            let name = entry.file_name();
            let Ok(metadata) = folder.symlink_metadata(&name) else {
                continue;
            };
            if !metadata.is_dir() || metadata.dev() != device {
                continue;
            }
            let Ok(child) = open_listed(folder, &name, metadata.dev(), metadata.ino()) else {
                continue;
            };
            let path = Path::new(&name);
            if path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
            {
                if let (Ok(identity), Some(stem)) =
                    (leftovers::read_identity(&child), path.file_stem())
                {
                    self.add(&identity, &stem.to_string_lossy());
                }
            } else if depth < MAX_APP_DEPTH {
                let _ = self.collect(&child, depth + 1);
            }
        }
        Ok(())
    }

    fn add(&mut self, identity: &AppIdentity, file_name: &str) {
        let ids = identity.ids();
        // Apple'ın uygulaması önbelleğini `com.apple.…` altında tutar; adı kanıt değildir.
        if ids.is_empty() {
            return;
        }
        let label = if identity.name.is_empty() {
            file_name
        } else {
            &identity.name
        };
        self.ids
            .extend(ids.into_iter().map(|id| (id, label.to_owned())));
        for name in [&identity.name, file_name] {
            if let Some(key) = leftovers::distinct_name_key(name) {
                self.names.push((key, label.to_owned()));
            }
        }
    }

    fn owner(&self, key: &str) -> Owner {
        let folder = key.rsplit('/').next().unwrap_or(key);
        let id = folder.to_ascii_lowercase();
        // `<kimlik>.ShipIt` gibi yardımcı klasörler de uygulamanındır.
        let under = |base: &str| {
            id.strip_prefix(base)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        };
        if let Some((_, app)) = self
            .ids
            .iter()
            .filter(|(base, _)| under(base))
            .max_by_key(|(base, _)| base.len())
        {
            return Owner::App(app.clone());
        }
        if under("com.apple") {
            return Owner::Apple;
        }
        if let Some((_, tool)) = TOOLS
            .iter()
            .find(|(path, _)| path.eq_ignore_ascii_case(key))
        {
            return Owner::Tool(tool);
        }
        let key = leftovers::distinct_name_key(folder);
        match self
            .names
            .iter()
            .find(|(name, _)| Some(name) == key.as_ref())
        {
            Some((_, app)) => Owner::App(app.clone()),
            None => Owner::Unknown,
        }
    }
}

/// Bütün olarak temizlenen bir klasör ve taramadaki içeriği.
#[derive(Clone, Debug)]
pub struct WholeFolder {
    pub key: String,
    pub owner: Owner,
    pub relative_path: PathBuf,
    pub device: u64,
    pub inode: u64,
    pub size_bytes: u64,
    pub file_count: u64,
    pub newest: SystemTime,
    pub unchanged_days: u64,
}

#[derive(Debug, Default)]
pub struct CacheFolders {
    /// Dosya dosya temizlenenler: satır anahtarı → sahibi.
    pub by_file: HashMap<String, Owner>,
    pub whole: Vec<WholeFolder>,
    /// Bütün olarak ele alınan ama yakınlarda değiştiği için sunulmayan satırlar.
    pub recent: Vec<String>,
    /// `scanner::scan`in girmeyeceği klasörler: bütün olarak ele alınanların hepsi, sunulmayanlar da.
    pub not_by_file: HashSet<PathBuf>,
    pub issues: Vec<String>,
    pub inspected: usize,
}

/// Önbellek klasörlerini sahipleriyle listeler; bütün olarak ele alınanlardan, içine en az
/// `minimum_age` süredir dosya konmamış ve hiçbir dosyası değişmemiş olanları ölçer.
pub fn scan(
    home: &Path,
    apps: &InstalledApps,
    minimum_age: Duration,
    now: SystemTime,
    cancelled: &AtomicBool,
    on_progress: impl FnMut(usize),
) -> CacheFolders {
    let mut found = CacheFolders::default();
    // Açılamayan ev ya da önbellek klasörünü `scanner::scan` zaten bildirir.
    let Ok(Some(caches)) =
        open_verified_home(home).and_then(|home| open_root(&home, RootKind::Caches))
    else {
        return found;
    };
    let Ok(metadata) = caches.metadata(".") else {
        return found;
    };
    let mut reader = TreeReader {
        device: metadata.dev(),
        root_name: RootKind::Caches.label().to_owned(),
        date_of: modified_or_placed,
        cancelled,
        on_progress,
        inspected: 0,
        issues: Vec::new(),
    };
    for (parent, folder) in folders(&caches) {
        if reader.is_cancelled() {
            break;
        }
        let key = folder.segments.join("/");
        let owner = apps.owner(&key);
        if owner.is_cleaned_by_file() {
            found.by_file.insert(key, owner);
            continue;
        }
        let relative_path: PathBuf = folder.segments.iter().collect();
        found.not_by_file.insert(relative_path.clone());
        let content = reader.read_tree(parent.as_deref().unwrap_or(&caches), &folder);
        // Eksik okunan klasör sunulmaz; tek satır yeter, ilk neden adıyla yazılır.
        if let Some(problem) = reader.issues.drain(..).next() {
            found.issues.push(format!("{problem}; {key} listelenmedi"));
            continue;
        }
        let Some(newest) = content.activity.newest else {
            continue;
        };
        let age = now.duration_since(newest).unwrap_or_default();
        if age < minimum_age {
            found.recent.push(key);
            continue;
        }
        found.whole.push(WholeFolder {
            key,
            owner,
            relative_path,
            device: folder.device,
            inode: folder.inode,
            size_bytes: content.size_bytes,
            file_count: content.file_count,
            newest,
            unchanged_days: age.as_secs() / (24 * 60 * 60),
        });
    }
    found.inspected = reader.inspected;
    found
}

/// İçeriği taramadaki gibiyse klasörle geri gelecek alan, değilse `None`. Taşımadan hemen önce
/// sorulur: araya giren her dosya, eski tarihli bile olsa, klasörü kullanıcının gördüğü klasör
/// olmaktan çıkarır.
pub fn reclaimable_if_unchanged(
    root: &SelectedRoot,
    folder: &WholeFolder,
) -> io::Result<Option<u64>> {
    let (parent, name) = root.open_parent_of(&folder.relative_path)?;
    let metadata = parent.symlink_metadata(&name)?;
    if !metadata.is_dir() || (metadata.dev(), metadata.ino()) != (folder.device, folder.inode) {
        return Ok(None);
    }
    let mut reader = TreeReader {
        device: root.device,
        root_name: folder.key.clone(),
        date_of: modified_or_placed,
        cancelled: &AtomicBool::new(false),
        on_progress: |_| {},
        inspected: 0,
        issues: Vec::new(),
    };
    let content = reader.read_tree(
        &parent,
        &Listed {
            name,
            segments: vec![folder.key.clone()],
            device: folder.device,
            inode: folder.inode,
        },
    );
    let unchanged = content.activity.complete
        && content.activity.newest == Some(folder.newest)
        && (content.size_bytes, content.file_count) == (folder.size_bytes, folder.file_count);
    Ok(unchanged.then(|| content.reclaimable_bytes()))
}

/// Dosyanın satırı: bulunduğu üst klasör, ona girmeyen dosyalarda `LOOSE`.
pub fn row_of(file: &Path) -> String {
    let mut key = String::new();
    let mut folders = file.parent().into_iter().flat_map(Path::components);
    loop {
        let Some(folder) = folders.next() else {
            return LOOSE.to_owned();
        };
        if !key.is_empty() {
            key.push('/');
        }
        key.push_str(&folder.as_os_str().to_string_lossy());
        if !holds_other_screens(&key) {
            return key;
        }
    }
}

/// Satır olacak klasörler: üst klasörler, ama içinde başka bir ekranın ya da hiç dokunulmayan bir
/// önbelleğin durduğu klasör (`Google`, `pypoetry`) yerine onun alt klasörleri. Alt klasörler üst
/// klasörün tek tutamacını paylaşır.
fn folders(caches: &Dir) -> Vec<(Option<Rc<Dir>>, Listed)> {
    let mut rows = Vec::new();
    for folder in real_folders(caches, None) {
        let key = folder.segments.join("/");
        if is_left_out(&key) {
            continue;
        }
        if !holds_other_screens(&key) {
            rows.push((None, folder));
            continue;
        }
        let Ok(parent) = open_listed(caches, &folder.name, folder.device, folder.inode) else {
            continue;
        };
        let parent = Rc::new(parent);
        for child in real_folders(&parent, Some(&key)) {
            if !is_left_out(&child.segments.join("/")) {
                rows.push((Some(Rc::clone(&parent)), child));
            }
        }
    }
    rows
}

/// Bağlantı, başka aygıt ve uygulama paketi satır olmaz; `scanner::scan` da onlara girmez.
fn real_folders(dir: &Dir, parent: Option<&str>) -> Vec<Listed> {
    let Ok((entries, device)) = dir
        .entries()
        .and_then(|entries| Ok((entries, dir.metadata(".")?.dev())))
    else {
        return Vec::new();
    };
    let mut found: Vec<Listed> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let metadata = dir.symlink_metadata(&name).ok()?;
            if !metadata.is_dir() || metadata.dev() != device || super::is_app_package(dir, &name) {
                return None;
            }
            Some(Listed {
                segments: parent
                    .map(str::to_owned)
                    .into_iter()
                    .chain([name.to_string_lossy().into_owned()])
                    .collect(),
                name,
                device: metadata.dev(),
                inode: metadata.ino(),
            })
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

fn is_left_out(key: &str) -> bool {
    RootKind::Caches
        .excluded_dirs()
        .iter()
        .any(|excluded| excluded.eq_ignore_ascii_case(key))
}

fn holds_other_screens(key: &str) -> bool {
    RootKind::Caches.excluded_dirs().iter().any(|excluded| {
        excluded
            .split_once('/')
            .is_some_and(|(parent, _)| parent.eq_ignore_ascii_case(key))
    })
}
