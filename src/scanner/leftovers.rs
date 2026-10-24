//! Leftovers an application keeps under the user's `~/Library`: the
//! home-folder subset of CCleaner's AppUninstaller location list. Read-only;
//! moving goes through `cleanup::SystemTrash::move_leftover`.
// Only the Tauri app commands use this; egui-only test crates include the scanner without them.
#![allow(dead_code)]

use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::SystemTime,
};

use cap_std::fs::{Dir, MetadataExt};

use super::open_components;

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

const MAX_HELPERS: usize = 16;

#[derive(Clone, Debug)]
pub struct Leftover {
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
        let mut path = PathBuf::from("~");
        path.extend(self.location.iter());
        path.push(&self.name);
        path.display().to_string()
    }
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
fn read_plist_dictionary(directory: &Dir, name: &std::ffi::OsStr) -> io::Result<plist::Dictionary> {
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
    let mut limited = io::Read::take(directory.open(name)?.into_std(), MAX_INFO_PLIST_BYTES + 1);
    io::Read::read_to_end(&mut limited, &mut bytes)?;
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

/// A reverse-DNS id worth matching on: ASCII `[A-Za-z0-9.-]`, 2+ non-empty
/// dot segments, 5+ characters, and not Apple's.
fn is_matchable_bundle_id(bundle_id: &str) -> bool {
    bundle_id.len() >= 5
        && bundle_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-')
        && bundle_id.split('.').count() >= 2
        && bundle_id.split('.').all(|segment| !segment.is_empty())
        && bundle_id != "com.apple"
        && !bundle_id.starts_with("com.apple.")
}

/// Apple-owned entries are never leftovers, whatever rule matched them.
fn is_apple_entry(entry: &str) -> bool {
    entry.starts_with("com.apple.") || entry.contains(".com.apple.")
}

/// List leftovers for `identity`, whose bundle lives at `app_path`. Apple and
/// malformed bundle ids yield nothing; helper ids follow the same rules.
pub fn find(home: &Dir, identity: &AppIdentity, app_path: &Path) -> (Vec<Leftover>, Vec<String>) {
    let bundle_id = identity.bundle_id.to_lowercase();
    let name = identity.name.to_lowercase();
    let mut found = Vec::new();
    let mut issues = Vec::new();
    if !is_matchable_bundle_id(&bundle_id) {
        return (found, issues);
    }
    let mut ids: Vec<String> = identity
        .helper_ids
        .iter()
        .map(|id| id.to_lowercase())
        .filter(|id| is_matchable_bundle_id(id))
        .chain(std::iter::once(bundle_id))
        .collect();
    ids.sort();
    ids.dedup();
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
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let lowered = file_name.to_string_lossy().to_lowercase();
            let matched = ids.iter().any(|id| matches(rule, &lowered, id, &name))
                || (matches!(rule, Rule::PlistPrefix)
                    && lowered.ends_with(".plist")
                    && launch_agent_runs_from(&directory, &file_name, app_path));
            if is_apple_entry(&lowered) || !matched {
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
            found.push(Leftover {
                location,
                name: file_name,
                category,
                device: meta.dev(),
                inode: meta.ino(),
                modified,
                is_dir: meta.is_dir(),
                bytes,
            });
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

fn matches(rule: Rule, entry: &str, bundle_id: &str, name: &str) -> bool {
    match rule {
        Rule::BundleId => entry == bundle_id,
        Rule::BundleOrName => {
            entry == bundle_id
                || (name.chars().count() >= 4 && entry == name && !NAME_BLOCKLIST.contains(&name))
        }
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
