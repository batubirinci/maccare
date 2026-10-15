//! Leftovers an application keeps under the user's `~/Library`: the
//! home-folder subset of CCleaner's AppUninstaller location list. Read-only;
//! moving goes through `cleanup::SystemTrash::move_leftover`.
// Only the Tauri app commands use this; egui-only test crates include the scanner without them.
#![allow(dead_code)]

use std::{ffi::OsString, io, path::PathBuf, sync::atomic::AtomicBool, time::SystemTime};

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
}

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

/// Read the bundle id and display name from `<app>/Contents/Info.plist`.
pub fn read_identity(app: &Dir) -> io::Result<AppIdentity> {
    let contents = app.open_dir("Contents")?;
    let meta = contents.symlink_metadata("Info.plist")?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(invalid("Info.plist gerçek bir dosya değil"));
    }
    if meta.len() > MAX_INFO_PLIST_BYTES {
        return Err(invalid("Info.plist çok büyük"));
    }
    let file = io::Read::take(
        contents.open("Info.plist")?.into_std(),
        MAX_INFO_PLIST_BYTES,
    );
    let value = plist::Value::from_reader(io::BufReader::new(file))
        .map_err(|error| invalid(&error.to_string()))?;
    let dictionary = value
        .as_dictionary()
        .ok_or_else(|| invalid("Info.plist sözlük değil"))?;
    let text = |key: &str| {
        dictionary
            .get(key)
            .and_then(plist::Value::as_string)
            .map(str::to_owned)
    };
    Ok(AppIdentity {
        bundle_id: text("CFBundleIdentifier").ok_or_else(|| invalid("CFBundleIdentifier yok"))?,
        name: text("CFBundleDisplayName")
            .or_else(|| text("CFBundleName"))
            .unwrap_or_default(),
    })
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

/// List leftovers for `identity`. Apple and malformed bundle ids yield nothing.
pub fn find(home: &Dir, identity: &AppIdentity) -> (Vec<Leftover>, Vec<String>) {
    let bundle_id = identity.bundle_id.to_lowercase();
    let name = identity.name.to_lowercase();
    let mut found = Vec::new();
    let mut issues = Vec::new();
    if !is_matchable_bundle_id(&bundle_id) {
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
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let lowered = file_name.to_string_lossy().to_lowercase();
            if is_apple_entry(&lowered) || !matches(rule, &lowered, &bundle_id, &name) {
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
