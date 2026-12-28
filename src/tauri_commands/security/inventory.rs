//! Capability-relative, bounded, local observations. Never executes what a plist, profile or extension declares.
use super::engine::{Risk, SignatureVerifier, evaluate, short_label};
use cap_std::fs::{Dir, MetadataExt, OpenOptions, OpenOptionsExt};
use serde::Serialize;
use serde_json::Value;
use std::{
    io::{self, Read},
    path::{Component, Path, PathBuf},
    time::UNIX_EPOCH,
};

const ENTRY_LIMIT: usize = 8_000;
const ROW_LIMIT: usize = 2_000;
pub trait Allowed {
    fn allowed(&self, p: &Path) -> bool;
}
impl<F: Fn(&Path) -> bool> Allowed for F {
    fn allowed(&self, p: &Path) -> bool {
        self(p)
    }
}
pub struct Roots<'a> {
    pub home: &'a Path,
    pub home_dir: &'a Dir,
    pub lib: Option<&'a Dir>,
    pub systemlib: Option<&'a Dir>,
    pub scope: &'a dyn Allowed,
}
const BYTE_LIMIT: usize = 32 * 1024 * 1024;
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub group: String,
    pub name: String,
    pub risk: Risk,
    pub note: String,
    pub path: Option<String>,
    pub size_bytes: Option<u64>,
    pub modified_seconds: Option<i64>,
}
#[derive(Debug, Default, Serialize)]
pub struct Inventory {
    pub entries: Vec<Entry>,
    pub inspected: usize,
    pub skipped: usize,
    pub limited: bool,
    pub excluded: usize,
    #[serde(skip)]
    bytes: usize,
}
impl Inventory {
    fn allow(&mut self, r: &Roots<'_>, p: &Path) -> bool {
        if r.scope.allowed(p) {
            true
        } else {
            self.excluded += 1;
            false
        }
    }
    fn row(
        &mut self,
        group: &str,
        name: &str,
        risk: Risk,
        note: String,
        path: Option<&Path>,
    ) -> Option<&mut Entry> {
        if self.entries.len() >= ROW_LIMIT {
            self.limited = true;
            return None;
        }
        self.entries.push(Entry {
            group: group.into(),
            name: short_label(name),
            risk,
            note,
            path: path.and_then(Path::to_str).map(str::to_owned),
            size_bytes: None,
            modified_seconds: None,
        });
        self.entries.last_mut()
    }
    fn count(&mut self, tick: &mut impl FnMut(usize) -> bool) -> bool {
        if self.inspected >= ENTRY_LIMIT || !tick(self.inspected) {
            self.limited = true;
            return false;
        }
        self.inspected += 1;
        true
    }
    fn children(&mut self, dir: &Dir, tick: &mut impl FnMut(usize) -> bool) -> Vec<String> {
        let mut names = Vec::new();
        match dir.entries() {
            Ok(iter) => {
                for e in iter {
                    if !self.count(tick) {
                        break;
                    }
                    if let Ok(e) = e
                        && let Ok(s) = e.file_name().into_string()
                    {
                        names.push(s)
                    } else {
                        self.skipped += 1
                    }
                }
            }
            Err(_) => self.skipped += 1,
        }
        names.sort();
        names
    }
    fn optional<T>(&mut self, r: io::Result<T>) -> Option<T> {
        match r {
            Ok(v) => Some(v),
            Err(e) => {
                if e.kind() != io::ErrorKind::NotFound {
                    self.skipped += 1
                }
                None
            }
        }
    }
    fn read(&mut self, dir: &Dir, name: &str, max: usize) -> Option<(Vec<u8>, u64, i64)> {
        if self.bytes >= BYTE_LIMIT {
            self.limited = true;
            return None;
        }
        let result = (|| {
            let meta = dir.symlink_metadata(name)?;
            if !meta.is_file()
                || meta.dev() != dir.dir_metadata()?.dev()
                || meta.nlink() != 1
                || meta.len() > max as u64
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let mut opts = OpenOptions::new();
            opts.read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
            let file = dir.open_with(name, &opts)?;
            let after = file.metadata()?;
            if !after.is_file() || meta.dev() != after.dev() || meta.ino() != after.ino() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let mut data = Vec::new();
            let limit = max.min(BYTE_LIMIT - self.bytes);
            (&file).take((limit + 1) as u64).read_to_end(&mut data)?;
            self.bytes += data.len();
            if data.len() > limit {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let final_meta = file.metadata()?;
            let named = dir.symlink_metadata(name)?;
            if final_meta.len() != data.len() as u64
                || after.len() != final_meta.len()
                || after.modified().ok() != final_meta.modified().ok()
                || final_meta.dev() != named.dev()
                || final_meta.ino() != named.ino()
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let mtime = after
                .modified()
                .ok()
                .and_then(|v| v.into_std().duration_since(UNIX_EPOCH).ok())
                .and_then(|d| i64::try_from(d.as_secs()).ok())
                .unwrap_or(0);
            Ok((data, meta.len(), mtime))
        })();
        self.optional(result)
    }
}
// Each component must be an actual directory on the anchor's device and retain identity on open.
fn sub(dir: &Dir, relative: &Path) -> io::Result<Dir> {
    let mut d = dir.try_clone()?;
    let dev = dir.dir_metadata()?.dev();
    for comp in relative.components() {
        let Component::Normal(n) = comp else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        let b = d.symlink_metadata(n)?;
        if !b.is_dir() || b.dev() != dev {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let child = d.open_dir(n)?;
        let a = child.dir_metadata()?;
        if a.dev() != b.dev() || a.ino() != b.ino() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        d = child;
    }
    Ok(d)
}
fn launch(
    dir: &Dir,
    path: &Path,
    group: &str,
    b: &mut Inventory,
    v: &mut impl SignatureVerifier,
    r: &Roots<'_>,
    tick: &mut impl FnMut(usize) -> bool,
) {
    for name in b.children(dir, tick) {
        if !tick(b.inspected) {
            b.limited = true;
            break;
        }
        if !name.ends_with(".plist") {
            continue;
        }
        if !b.allow(r, &path.join(&name)) {
            continue;
        }
        let Some((data, _, _)) = b.read(dir, &name, 1024 * 1024) else {
            continue;
        };
        let Some(p) = plist::Value::from_reader(std::io::Cursor::new(data))
            .ok()
            .and_then(|v| v.into_dictionary())
        else {
            b.skipped += 1;
            continue;
        };
        let Some(label) = p
            .get("Label")
            .and_then(plist::Value::as_string)
            .filter(|s| !s.is_empty())
        else {
            b.skipped += 1;
            continue;
        };
        let program = p
            .get("Program")
            .and_then(plist::Value::as_string)
            .or_else(|| p.get("ProgramArguments")?.as_array()?.first()?.as_string());
        let a = evaluate(v, program.map(Path::new), r.home);
        let _ = b.row(group, label, a.risk, a.note, Some(&path.join(name)));
    }
}
fn shell_profiles(r: &Roots<'_>, b: &mut Inventory, tick: &mut impl FnMut(usize) -> bool) {
    let home = r.home;
    let anchor = r.home_dir;
    for n in [".zshrc", ".zprofile", ".zshenv", ".bash_profile", ".bashrc"] {
        if !b.count(tick) {
            return;
        }
        if !b.allow(r, &home.join(n)) {
            continue;
        }
        let Some((data, size, mtime)) = b.read(anchor, n, 128 * 1024) else {
            continue;
        };
        let text = String::from_utf8_lossy(&data).to_ascii_lowercase();
        let mut signals = Vec::new();
        // Only fixed indicator names leave the backend, never an excerpt or detected argument.
        for line in text.lines().map(str::trim).filter(|x| !x.starts_with('#')) {
            if line.contains("curl")
                && line.split_once('|').is_some_and(|(_, r)| {
                    matches!(
                        r.split_whitespace().next(),
                        Some("sh" | "bash" | "/bin/sh" | "/bin/bash")
                    )
                })
            {
                signals.push("kabukta çalışan indirme")
            }
            if line
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .any(|w| w == "base64")
            {
                signals.push("base64 ifadesi")
            }
            if line.contains("/tmp/") {
                signals.push("geçici klasör başvurusu")
            }
        }
        signals.sort_unstable();
        signals.dedup();
        let note = if signals.is_empty() {
            "İzlenen yerel örüntüler görülmedi.".into()
        } else {
            format!(
                "{}. Tek başına zararlı olduğu anlamına gelmez.",
                signals.join(", ")
            )
        };
        if let Some(entry) = b.row(
            "Kabuk profili",
            n,
            if signals.is_empty() {
                Risk::Info
            } else {
                Risk::Review
            },
            note,
            Some(&home.join(n)),
        ) {
            entry.size_bytes = Some(size);
            entry.modified_seconds = (mtime > 0).then_some(mtime)
        }
    }
}
fn permission_summary<'a>(values: impl Iterator<Item = &'a Value>) -> Vec<&'static str> {
    let mut result = Vec::new();
    for s in values
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(Value::as_str)
    {
        let label = match s {
            "<all_urls>" | "*://*/*" | "https://*/*" | "http://*/*" => "tüm siteler",
            "tabs" => "tabs",
            "history" => "history",
            "webRequest" => "webRequest",
            "webRequestBlocking" => "webRequestBlocking",
            "nativeMessaging" => "nativeMessaging",
            "management" => "management",
            "proxy" => "proxy",
            "cookies" => "cookies",
            "debugger" => "debugger",
            "downloads" => "downloads",
            _ => continue,
        };
        if !result.contains(&label) {
            result.push(label)
        }
    }
    result
}
fn extension(
    b: &mut Inventory,
    browser: &str,
    name: &str,
    version: &str,
    perms: Vec<&str>,
    optional: Vec<&str>,
    path: &Path,
) {
    let name = if name.starts_with("__MSG_") {
        "Yerelleştirilmiş eklenti adı"
    } else {
        name
    };
    let risk = if perms.is_empty() && optional.is_empty() {
        Risk::Info
    } else {
        Risk::Review
    };
    let mut note = if perms.is_empty() {
        format!(
            "Sürüm {} · bilinen geniş izinlerden biri listelenmedi.",
            short_label(version)
        )
    } else {
        format!(
            "Sürüm {} · istediği geniş izinler: {}.",
            short_label(version),
            perms.join(", ")
        )
    };
    if !optional.is_empty() {
        note.push_str(&format!(
            " İsteğe bağlı geniş izinler: {} (etkin oldukları doğrulanmadı).",
            optional.join(", ")
        ))
    }
    let _ = b.row(browser, name, risk, note, Some(path));
}
fn extension_title(
    b: &mut Inventory,
    r: &Roots<'_>,
    dir: &Dir,
    path: &Path,
    m: &Value,
    raw: &str,
    id: &str,
) -> String {
    let Some(key) = raw
        .strip_prefix("__MSG_")
        .and_then(|s| s.strip_suffix("__"))
    else {
        return short_label(raw);
    };
    let fallback = || format!("Eklenti · {id}");
    let locale = m
        .get("default_locale")
        .and_then(Value::as_str)
        .unwrap_or("");
    if key.is_empty()
        || key.len() > 128
        || locale.is_empty()
        || locale.len() > 24
        || !locale
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    {
        return fallback();
    }
    let relative = Path::new("_locales").join(locale);
    if !b.allow(r, &path.join(&relative).join("messages.json")) {
        return fallback();
    }
    let Some(ld) = b.optional(sub(dir, &relative)) else {
        return fallback();
    };
    let Some((data, _, _)) = b.read(&ld, "messages.json", 256 * 1024) else {
        return fallback();
    };
    serde_json::from_slice::<Value>(&data)
        .ok()
        .and_then(|messages| messages.get(key)?.get("message")?.as_str().map(short_label))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(fallback)
}
fn chromium(r: &Roots<'_>, b: &mut Inventory, tick: &mut impl FnMut(usize) -> bool) {
    let home = r.home;
    let anchor = r.home_dir;
    for (name, root) in [
        ("Chrome", "Google/Chrome"),
        ("Arc", "Arc/User Data"),
        ("Brave", "BraveSoftware/Brave-Browser"),
        ("Edge", "Microsoft Edge"),
        ("Vivaldi", "Vivaldi"),
    ] {
        let rel = Path::new("Library/Application Support").join(root);
        if !b.allow(r, &home.join(&rel)) {
            continue;
        }
        let Some(root) = b.optional(sub(anchor, &rel)) else {
            continue;
        };
        for p in b.children(&root, tick) {
            if p != "Default"
                && !p
                    .strip_prefix("Profile ")
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
            {
                continue;
            }
            if !b.allow(r, &home.join(&rel).join(&p).join("Extensions")) {
                continue;
            }
            let Some(extroot) = b.optional(sub(&root, &Path::new(&p).join("Extensions"))) else {
                continue;
            };
            for id in b.children(&extroot, tick) {
                if id.len() != 32 || !id.bytes().all(|c| (b'a'..=b'p').contains(&c)) {
                    continue;
                }
                if !b.allow(r, &home.join(&rel).join(&p).join("Extensions").join(&id)) {
                    continue;
                }
                let Some(ext) = b.optional(sub(&extroot, Path::new(&id))) else {
                    continue;
                };
                for ver in b.children(&ext, tick) {
                    if !tick(b.inspected) {
                        b.limited = true;
                        return;
                    }
                    if !b.allow(
                        r,
                        &home
                            .join(&rel)
                            .join(&p)
                            .join("Extensions")
                            .join(&id)
                            .join(&ver)
                            .join("manifest.json"),
                    ) {
                        continue;
                    }
                    let Some(dir) = b.optional(sub(&ext, Path::new(&ver))) else {
                        continue;
                    };
                    let Some((data, _, _)) = b.read(&dir, "manifest.json", 512 * 1024) else {
                        continue;
                    };
                    let Ok(m) = serde_json::from_slice::<Value>(&data) else {
                        b.skipped += 1;
                        continue;
                    };
                    let (Some(title), Some(version)) = (
                        m.get("name").and_then(Value::as_str),
                        m.get("version").and_then(Value::as_str),
                    ) else {
                        b.skipped += 1;
                        continue;
                    };
                    let path = home
                        .join(&rel)
                        .join(&p)
                        .join("Extensions")
                        .join(&id)
                        .join(&ver);
                    let title = extension_title(b, r, &dir, &path, &m, title, &id);
                    extension(
                        b,
                        name,
                        &title,
                        version,
                        permission_summary(
                            ["permissions", "host_permissions"]
                                .iter()
                                .filter_map(|k| m.get(*k)),
                        ),
                        permission_summary(
                            ["optional_permissions", "optional_host_permissions"]
                                .iter()
                                .filter_map(|k| m.get(*k)),
                        ),
                        &path,
                    );
                }
            }
        }
    }
}
fn firefox(r: &Roots<'_>, b: &mut Inventory, tick: &mut impl FnMut(usize) -> bool) {
    use std::collections::BTreeSet;
    let rel = Path::new("Library/Application Support/Firefox/Profiles");
    let base = r.home.join(rel);
    if !b.allow(r, &base) {
        return;
    }
    let Some(root) = b.optional(sub(r.home_dir, rel)) else {
        return;
    };
    for p in b.children(&root, tick) {
        let profile = base.join(&p);
        if !b.allow(r, &profile) {
            continue;
        }
        let Some(dir) = b.optional(sub(&root, Path::new(&p))) else {
            continue;
        };
        let extdir = profile.join("extensions");
        if !b.allow(r, &extdir) {
            continue;
        }
        let mut direct = BTreeSet::new();
        // Unpacked extensions: prefer the actual manifest. Packed XPI archives are not unpacked.
        if let Some(extensions) = b.optional(sub(&dir, Path::new("extensions"))) {
            for id in b.children(&extensions, tick) {
                if !tick(b.inspected) {
                    b.limited = true;
                    return;
                }
                let path = extdir.join(&id);
                if !b.allow(r, &path.join("manifest.json")) {
                    continue;
                }
                let Some(meta) = b.optional(extensions.symlink_metadata(&id)) else {
                    continue;
                };
                if !meta.is_dir() {
                    continue;
                }
                let Some(extension_dir) = b.optional(sub(&extensions, Path::new(&id))) else {
                    continue;
                };
                let Some((raw, _, _)) = b.read(&extension_dir, "manifest.json", 512 * 1024) else {
                    continue;
                };
                let Ok(m) = serde_json::from_slice::<Value>(&raw) else {
                    b.skipped += 1;
                    continue;
                };
                let (Some(name), Some(version)) = (m["name"].as_str(), m["version"].as_str())
                else {
                    b.skipped += 1;
                    continue;
                };
                let title = extension_title(b, r, &extension_dir, &path, &m, name, &id);
                extension(
                    b,
                    "Firefox",
                    &title,
                    version,
                    permission_summary([&m["permissions"], &m["host_permissions"]].into_iter()),
                    permission_summary(
                        [&m["optional_permissions"], &m["optional_host_permissions"]].into_iter(),
                    ),
                    &path,
                );
                direct.insert(id);
            }
        }
        let registry = profile.join("extensions.json");
        if !b.allow(r, &registry) {
            continue;
        }
        let Some((data, _, _)) = b.read(&dir, "extensions.json", 2 * 1024 * 1024) else {
            continue;
        };
        let Some(json) = serde_json::from_slice::<Value>(&data).ok() else {
            b.skipped += 1;
            continue;
        };
        let Some(addons) = json.get("addons").and_then(Value::as_array) else {
            b.skipped += 1;
            continue;
        };
        for a in addons {
            if !b.count(tick) {
                return;
            }
            if a["type"] != "extension" {
                continue;
            }
            let Some(id) = a["id"].as_str().filter(|s| {
                !s.is_empty()
                    && s.len() <= 255
                    && Path::new(s).file_name().and_then(|x| x.to_str()) == Some(s)
            }) else {
                b.skipped += 1;
                continue;
            };
            if direct.contains(id) {
                continue;
            }
            if !b.allow(r, &extdir.join(id)) || !b.allow(r, &extdir.join(format!("{id}.xpi"))) {
                continue;
            }
            if let Some(p) = a["path"]
                .as_str()
                .map(Path::new)
                .filter(|p| p.is_absolute())
                && !b.allow(r, p)
            {
                continue;
            }
            let (Some(title), Some(version)) =
                (a["defaultLocale"]["name"].as_str(), a["version"].as_str())
            else {
                b.skipped += 1;
                continue;
            };
            let permissions = &a["userPermissions"];
            extension(
                b,
                "Firefox · yerel kayıt",
                title,
                version,
                permission_summary(
                    [&permissions["permissions"], &permissions["origins"]].into_iter(),
                ),
                Vec::new(),
                &registry,
            );
        }
    }
}
pub fn inventory(
    r: &Roots<'_>,
    v: &mut impl SignatureVerifier,
    tick: &mut impl FnMut(usize) -> bool,
) -> Inventory {
    let Roots {
        home,
        home_dir,
        lib,
        systemlib,
        ..
    } = *r;
    let mut b = Inventory::default();
    shell_profiles(r, &mut b, tick);
    chromium(r, &mut b, tick);
    firefox(r, &mut b, tick);
    for (root, abs, subpath, group, is_plist) in [
        (
            Some(home_dir),
            home,
            "Library/LaunchAgents",
            "Kullanıcı LaunchAgents",
            true,
        ),
        (
            lib,
            Path::new("/Library"),
            "LaunchAgents",
            "Sistem LaunchAgents",
            true,
        ),
        (
            lib,
            Path::new("/Library"),
            "LaunchDaemons",
            "Sistem LaunchDaemons",
            true,
        ),
        (
            systemlib,
            Path::new("/System/Library"),
            "LaunchAgents",
            "macOS LaunchAgents",
            true,
        ),
        (
            systemlib,
            Path::new("/System/Library"),
            "LaunchDaemons",
            "macOS LaunchDaemons",
            true,
        ),
        (
            Some(home_dir),
            home,
            "Library/QuickLook",
            "Quick Look",
            false,
        ),
        (
            Some(home_dir),
            home,
            "Library/Spotlight",
            "Spotlight",
            false,
        ),
        (
            lib,
            Path::new("/Library"),
            "Security/SecurityAgentPlugins",
            "Güvenlik eklentisi",
            false,
        ),
    ] {
        let Some(root) = root else {
            b.skipped += 1;
            continue;
        };
        let rel = PathBuf::from(subpath);
        if !b.allow(r, &abs.join(&rel)) {
            continue;
        }
        let Some(dir) = b.optional(sub(root, &rel)) else {
            continue;
        };
        let path = abs.join(rel);
        if is_plist {
            launch(&dir, &path, group, &mut b, v, r, tick)
        } else {
            for n in b.children(&dir, tick) {
                if !tick(b.inspected) {
                    b.limited = true;
                    break;
                }
                if n.starts_with(".") {
                    continue;
                }
                if !b.allow(r, &path.join(&n)) {
                    continue;
                }
                let Ok(metadata) = dir.symlink_metadata(&n) else {
                    b.skipped += 1;
                    continue;
                };
                if !metadata.is_dir() && !metadata.is_file() {
                    b.skipped += 1;
                    continue;
                }
                let target = path.join(&n);
                let a = evaluate(v, Some(&target), home);
                let _ = b.row(group, &n, a.risk, a.note, Some(&target));
            }
        }
    }
    b
}
