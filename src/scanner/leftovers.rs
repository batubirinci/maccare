//! Leftovers an application keeps under the user's `~/Library`: the
//! home-folder subset of CCleaner's AppUninstaller location list. Read-only;
//! moving goes through `cleanup::SystemTrash::move_leftover`.
// Only the Tauri app commands use this; egui-only test crates include the scanner without them.
#![allow(dead_code)]

use std::{
    ffi::{OsStr, OsString},
    io,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::SystemTime,
};

use cap_std::fs::{Dir, MetadataExt};
use icu_normalizer::ComposingNormalizer;

use super::open_components;
#[path = "bundle_identity.rs"]
mod bundle_identity;
use bundle_identity::normalize_bundle_id;

const MAX_INFO_PLIST_BYTES: u64 = 1024 * 1024;

/// Names too generic to identify one app; these only match by bundle id.
const NAME_BLOCKLIST: &[&str] = &[
    "mobilesync",
    "crashreporter",
    "addressbook",
    "clouddocs",
    "cloudkit",
    "knowledge",
    "google",
    "adobe",
    "jetbrains",
    "microsoft",
    "mozilla",
    "apple",
    "icloud",
    "safari",
    "mail",
    "notes",
    "photos",
    "music",
    "steam",
    "zoom",
];

#[derive(Clone, Copy, Debug)]
enum Rule {
    BundleId,
    BundleOrName,
    PlistExact,
    PlistPrefix,
    GroupSuffix,
    SavedState,
    BinaryCookies,
}

type Location = (&'static [&'static str], &'static str, Rule);

const LOCATIONS: &[Location] = &[
    (
        &["Library", "Application Support"],
        "Destek dosyaları",
        Rule::BundleOrName,
    ),
    (&["Library", "Caches"], "Önbellekler", Rule::BundleId),
    (&["Library", "Preferences"], "Tercihler", Rule::PlistExact),
    (&["Library", "Containers"], "Kapsayıcılar", Rule::BundleId),
    (
        &["Library", "Group Containers"],
        "Paylaşılan dosyalar",
        Rule::GroupSuffix,
    ),
    (
        &["Library", "Application Scripts"],
        "Betikler",
        Rule::BundleId,
    ),
    (
        &["Library", "Saved Application State"],
        "Pencere durumu",
        Rule::SavedState,
    ),
    (&["Library", "HTTPStorages"], "Ağ önbelleği", Rule::BundleId),
    (&["Library", "WebKit"], "Web verileri", Rule::BundleId),
    (&["Library", "Cookies"], "Çerezler", Rule::BinaryCookies),
    (&["Library", "Logs"], "Günlükler", Rule::BundleOrName),
    (
        &["Library", "LaunchAgents"],
        "Başlatılan hizmetler",
        Rule::PlistPrefix,
    ),
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppIdentity {
    pub bundle_id: String,
    pub name: String,
    /// Bundle ids of helper apps under `Contents/Library/LoginItems`; CCleaner
    /// (`CommonAppScout.getPrivateLoginItems`) matches these as well.
    pub helper_ids: Vec<String>,
}

impl AppIdentity {
    /// Normalized own and helper ids, each once. Empty when the app's own id is Apple's or
    /// malformed: nothing is matched for such an app, not even by name.
    pub(crate) fn ids(&self) -> Vec<String> {
        let Some(own) = normalize_bundle_id(&self.bundle_id) else {
            return Vec::new();
        };
        let mut ids: Vec<String> = self
            .helper_ids
            .iter()
            .filter_map(|id| normalize_bundle_id(id))
            .chain([own])
            .collect();
        ids.sort();
        ids.dedup();
        ids
    }
}

const MAX_HELPERS: usize = 16;

#[derive(Clone, Debug)]
pub struct Leftover {
    /// Weak evidence only; an ID/path-identified row is never marked name-only.
    pub by_name: bool,
    pub location: &'static [&'static str],
    pub name: OsString,
    pub category: &'static str,
    pub device: u64,
    pub inode: u64,
    pub modified: SystemTime,
    pub is_dir: bool,
    pub bytes: u64,
}

impl Leftover {
    pub fn display_path(&self) -> String {
        location_path(Path::new("~"), self.location, &self.name)
            .display()
            .to_string()
    }
}

/// location consists only of fixed scanner components, name is the original directory entry.
pub(crate) fn location_path(root: &Path, location: &[&str], name: &OsStr) -> PathBuf {
    let mut path = root.to_owned();
    path.extend(location.iter());
    path.push(name);
    path
}

/// Read the bundle id, display name and embedded login-item helper ids.
pub fn read_identity(app: &Dir) -> io::Result<AppIdentity> {
    let (bundle_id, name) = read_info(app)?;
    Ok(AppIdentity {
        bundle_id,
        name,
        helper_ids: read_helper_ids(app),
    })
}

/// `(CFBundleIdentifier, display name)` from `<bundle>/Contents/Info.plist`.
fn read_info(bundle: &Dir) -> io::Result<(String, String)> {
    let contents = bundle.open_dir("Contents")?;
    let dictionary = read_plist_dictionary(&contents, std::ffi::OsStr::new("Info.plist"))?;
    let text = |key: &str| {
        dictionary
            .get(key)
            .and_then(plist::Value::as_string)
            .map(str::to_owned)
    };
    Ok((
        text("CFBundleIdentifier").ok_or_else(|| invalid("CFBundleIdentifier yok"))?,
        text("CFBundleDisplayName")
            .or_else(|| text("CFBundleName"))
            .unwrap_or_default(),
    ))
}

/// A bounded, non-symlink plist file parsed into its root dictionary.
pub(crate) fn read_plist_dictionary(
    directory: &Dir,
    name: &std::ffi::OsStr,
) -> io::Result<plist::Dictionary> {
    use cap_std::fs::{OpenOptions, OpenOptionsExt};
    let stamp = |m: &cap_std::fs::Metadata| (m.dev(), m.ino(), m.ctime(), m.ctime_nsec(), m.len());
    let meta = directory.symlink_metadata(name)?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(invalid("plist gerçek bir dosya değil"));
    }
    if meta.len() > MAX_INFO_PLIST_BYTES {
        return Err(invalid("plist çok büyük"));
    }
    // Sınırlı okuma bellekte tutulur: ikili (bplist) biçim sonluğu dosya sonundan okur ve
    // `Take` sarmalayıcısı `End` aramasını sınıra göre yapıp sonluğu bulamıyordu.
    let mut bytes = Vec::new();
    let mut options = OpenOptions::new();
    options
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    let handle = directory.open_with(name, &options)?;
    let opened = handle.metadata()?;
    if !opened.is_file() || stamp(&opened) != stamp(&meta) {
        return Err(invalid("plist kimliği değişti"));
    }
    let mut limited = io::Read::take(handle.into_std(), MAX_INFO_PLIST_BYTES + 1);
    io::Read::read_to_end(&mut limited, &mut bytes)?;
    if stamp(&directory.symlink_metadata(name)?) != stamp(&opened) {
        return Err(invalid("plist okuma sırasında değişti"));
    }
    if bytes.len() as u64 > MAX_INFO_PLIST_BYTES {
        return Err(invalid("plist çok büyük"));
    }
    plist::Value::from_reader(io::Cursor::new(bytes))
        .map_err(|error| invalid(&error.to_string()))?
        .into_dictionary()
        .ok_or_else(|| invalid("plist sözlük değil"))
}

/// Bundle ids of `Contents/Library/LoginItems/*.app` helpers inside the
/// selected bundle. Unreadable or symlinked helpers are skipped.
fn read_helper_ids(app: &Dir) -> Vec<String> {
    let Ok(Some(login_items)) = open_components(app, &["Contents", "Library", "LoginItems"]) else {
        return Vec::new();
    };
    let Ok(entries) = login_items.read_dir(".") else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            if Path::new(&name).extension()? != "app" {
                return None;
            }
            let meta = login_items.symlink_metadata(&name).ok()?;
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return None;
            }
            read_info(&login_items.open_dir(&name).ok()?)
                .ok()
                .map(|(bundle_id, _)| bundle_id)
        })
        .take(MAX_HELPERS)
        .collect()
}

/// Apple-owned entries are never leftovers, whatever rule matched them.
fn is_apple_entry(entry: &str) -> bool {
    entry.starts_with("com.apple.") || entry.contains(".com.apple.")
}

/// Human names only: canonical spelling and Unicode lowercase, never transliteration,
/// compatibility folding, whitespace stripping, or identifier normalization.
fn display_name_key(raw: &str) -> Option<String> {
    if raw.is_ascii() {
        return Some(raw.to_ascii_lowercase());
    }
    // A non-ASCII symbol that lowercases to plain ASCII is not evidence of ownership.
    if raw
        .chars()
        .any(|c| !c.is_ascii() && c.to_lowercase().all(|v| v.is_ascii()))
    {
        return None;
    }
    let nfc = ComposingNormalizer::new_nfc();
    Some(
        nfc.normalize(&nfc.normalize(raw).to_lowercase())
            .into_owned(),
    )
}

/// `display_name_key` of a name that can stand for one app: 4+ characters, not a vendor's or a
/// common word.
pub(crate) fn distinct_name_key(raw: &str) -> Option<String> {
    display_name_key(raw).filter(|key| {
        ComposingNormalizer::new_nfc()
            .normalize(raw)
            .chars()
            .count()
            >= 4
            && !NAME_BLOCKLIST.contains(&key.as_str())
    })
}

/// List leftovers for `identity`, whose bundle lives at `app_path`. Apple and
/// malformed bundle ids yield nothing; helper ids follow the same rules.
pub fn find(
    home: &Dir,
    identity: &AppIdentity,
    app_path: &Path,
    allowed: &dyn Fn(&[&str], &OsStr) -> bool,
) -> (Vec<Leftover>, Vec<String>) {
    let display_name = distinct_name_key(&identity.name);
    let mut found = Vec::new();
    let mut issues = Vec::new();
    let ids = identity.ids();
    if ids.is_empty() {
        return (found, issues);
    }
    for &(location, category, rule) in LOCATIONS {
        let directory = match open_components(home, location) {
            Ok(Some(directory)) => directory,
            Ok(None) => continue,
            Err(error) => {
                issues.push(format!("~/{}: {error}", location.join("/")));
                continue;
            }
        };
        let Ok(device) = directory.metadata(".").map(|meta| meta.dev()) else {
            continue;
        };
        let entries = match directory.read_dir(".") {
            Ok(entries) => entries,
            Err(error) => {
                issues.push(format!("~/{}: {error}", location.join("/")));
                continue;
            }
        };
        // An exact display-name match is weaker than a bundle id. If this volume
        // contains more than one matching spelling (or listing was incomplete), offer none by name.
        let mut name_hits = 0usize;
        let mut name_item = None;
        let mut complete = true;
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    complete = false;
                    issues.push(format!("~/{}: {error}", location.join("/")));
                    continue;
                }
            };
            let file_name = entry.file_name();
            let lowered = file_name.to_string_lossy().to_ascii_lowercase();
            let by_name = matches!(rule, Rule::BundleOrName)
                && display_name.as_ref().is_some_and(|key| {
                    file_name.to_str().and_then(display_name_key).as_ref() == Some(key)
                });
            if by_name {
                name_hits += 1;
            }
            if !allowed(location, &file_name) {
                continue;
            }
            let identified = ids.iter().any(|id| matches_bundle_id(rule, &lowered, id))
                || (matches!(rule, Rule::PlistPrefix)
                    && lowered.ends_with(".plist")
                    && launch_agent_runs_from(&directory, &file_name, app_path));
            if is_apple_entry(&lowered) || !(identified || by_name) {
                continue;
            }
            let Ok(meta) = directory.symlink_metadata(&file_name) else {
                continue;
            };
            if meta.file_type().is_symlink() || meta.dev() != device {
                continue;
            }
            let Ok(modified) = meta.modified().map(|time| time.into_std()) else {
                continue;
            };
            let bytes = if meta.is_dir() {
                let Ok(child) = directory.open_dir(&file_name) else {
                    continue;
                };
                match child.metadata(".") {
                    Ok(opened) if opened.dev() == meta.dev() && opened.ino() == meta.ino() => {}
                    _ => continue,
                }
                super::apps::estimate(child, device, &AtomicBool::new(false), &mut 0, &mut |_| {}).0
            } else {
                meta.len()
            };
            let item = Leftover {
                by_name: !identified,
                location,
                name: file_name,
                category,
                device: meta.dev(),
                inode: meta.ino(),
                modified,
                is_dir: meta.is_dir(),
                bytes,
            };
            if identified {
                found.push(item);
            } else {
                name_item = Some(item);
            }
        }
        if complete && name_hits == 1 {
            found.extend(name_item);
        }
    }
    (found, issues)
}

/// CCleaner ties a launchd job to an app by where its program lives, not by
/// the plist's name: `Program` / `ProgramArguments[0]` inside `app_path`.
fn launch_agent_runs_from(directory: &Dir, name: &std::ffi::OsStr, app_path: &Path) -> bool {
    let Ok(dictionary) = read_plist_dictionary(directory, name) else {
        return false;
    };
    let program = dictionary
        .get("Program")
        .and_then(plist::Value::as_string)
        .or_else(|| {
            dictionary
                .get("ProgramArguments")
                .and_then(plist::Value::as_array)
                .and_then(|arguments| arguments.first())
                .and_then(plist::Value::as_string)
        });
    program.is_some_and(|program| {
        let program = Path::new(program);
        !program
            .components()
            .any(|part| part == std::path::Component::ParentDir)
            && program.starts_with(app_path)
    })
}

fn matches_bundle_id(rule: Rule, entry: &str, bundle_id: &str) -> bool {
    match rule {
        Rule::BundleId | Rule::BundleOrName => entry == bundle_id,
        Rule::PlistExact => entry == format!("{bundle_id}.plist"),
        Rule::PlistPrefix => {
            entry.starts_with(&format!("{bundle_id}.")) && entry.ends_with(".plist")
        }
        Rule::GroupSuffix => entry == bundle_id || entry.ends_with(&format!(".{bundle_id}")),
        Rule::SavedState => entry == format!("{bundle_id}.savedstate"),
        Rule::BinaryCookies => entry == format!("{bundle_id}.binarycookies"),
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}
