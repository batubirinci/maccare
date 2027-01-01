//! Reject-only evidence for a legacy leftover matched solely by an app's human name.
//! Never use this broader, canonical caseless comparison to *select* a leftover.
use super::AppScanRoot;
use crate::scanner::{self, leftovers::Leftover, orphans::SystemLinks, selected::SelectedRoot};
use cap_std::fs::{Dir, Metadata, MetadataExt};
use icu_casemap::CaseMapper;
use icu_normalizer::DecomposingNormalizer;
use std::{ffi::OsStr, io, path::Path};

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "Kalıntının tek bir uygulamaya ait olduğu doğrulanamadı; adla eşleşen öğeye dokunulmadı.",
    )
}

fn key(text: &str) -> String {
    let nfd = DecomposingNormalizer::new_nfd();
    nfd.normalize(&CaseMapper::new().fold_string(&nfd.normalize(text)))
        .into_owned()
}

fn stamp(meta: &Metadata) -> (u64, u64, i64, i64, u64) {
    (
        meta.dev(),
        meta.ino(),
        meta.ctime(),
        meta.ctime_nsec(),
        meta.len(),
    )
}

fn open_child(parent: &Dir, name: &OsStr, meta: &Metadata, device: u64) -> io::Result<Dir> {
    if !meta.is_dir() || meta.dev() != device {
        return Err(refused());
    }
    let held = parent.open_dir(name)?;
    if stamp(meta) != stamp(&held.dir_metadata()?) {
        return Err(refused());
    }
    Ok(held)
}

struct Census<'a> {
    skip: Option<&'a Path>,
    links: &'a SystemLinks,
    owner_id: &'a str,
    name: String,
    visited: usize,
}

impl Census<'_> {
    fn walk(&mut self, dir: &Dir, path: &Path, depth: usize) -> io::Result<()> {
        if depth > 24 {
            return Err(refused());
        }
        let before = dir.dir_metadata()?;
        for entry in dir.entries()? {
            self.visited += 1;
            if self.visited > 16_384 {
                return Err(refused());
            }
            let name = entry?.file_name();
            let p = path.join(&name);
            let meta = dir.symlink_metadata(&name)?;
            if meta.file_type().is_symlink() {
                // Apple's own link (Safari) is no other owner, unless it carries the leftover's name.
                let other_name = p
                    .file_stem()
                    .and_then(OsStr::to_str)
                    .is_some_and(|stem| key(stem) != self.name);
                if other_name && self.links.contains(&p, &meta) {
                    continue;
                }
                return Err(refused());
            }
            let app = p
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("app"));
            if !app && !meta.is_dir() {
                continue;
            }
            let child = open_child(dir, &name, &meta, before.dev())?;
            if app {
                // The preview may skip its own installed app only. Execution never skips a path.
                if self.skip != Some(p.as_path()) {
                    let contents =
                        scanner::open_components(&child, &["Contents"])?.ok_or_else(refused)?;
                    let info = contents.symlink_metadata("Info.plist")?;
                    if !info.is_file() || info.dev() != before.dev() {
                        return Err(refused());
                    }
                    let dict = scanner::leftovers::read_plist_dictionary(
                        &contents,
                        "Info.plist".as_ref(),
                    )?;
                    let id = dict
                        .get("CFBundleIdentifier")
                        .and_then(plist::Value::as_string)
                        .ok_or_else(refused)?;
                    let valid_id = (5..=255).contains(&id.len())
                        && id.contains('.')
                        && id.split('.').all(|part| {
                            !part.is_empty()
                                && part
                                    .bytes()
                                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                        });
                    let mut known_label = false;
                    for field in ["CFBundleDisplayName", "CFBundleName"] {
                        if let Some(value) = dict.get(field) {
                            let label = value
                                .as_string()
                                .filter(|s| !s.is_empty())
                                .ok_or_else(refused)?;
                            if key(label) == self.name {
                                return Err(refused());
                            }
                            known_label = true;
                        }
                    }
                    if !valid_id
                        || !known_label
                        || id.eq_ignore_ascii_case(self.owner_id)
                        || key(id) == self.name
                        || stamp(&info) != stamp(&contents.symlink_metadata("Info.plist")?)
                    {
                        return Err(refused());
                    }
                    if let Some(helpers) =
                        scanner::open_components(&child, &["Contents", "Library", "LoginItems"])?
                    {
                        self.walk(&helpers, &p.join("Contents/Library/LoginItems"), depth + 1)?;
                    }
                }
            } else {
                self.walk(&child, &p, depth + 1)?;
            }
            if stamp(&meta) != stamp(&dir.symlink_metadata(&name)?) {
                return Err(refused());
            }
        }
        if stamp(&before) != stamp(&dir.dir_metadata()?) {
            return Err(refused());
        }
        Ok(())
    }
}

/// Must hold at preview, for the whole batch before any operation, and again for each weak row.
pub(super) fn require(
    roots: &[AppScanRoot],
    links: &SystemLinks,
    skip: Option<&Path>,
    id: &str,
    home: &Dir,
    item: &Leftover,
) -> io::Result<()> {
    if !item.by_name {
        return Ok(());
    }
    let text = item.name.to_str().ok_or_else(refused)?;
    let mut census = Census {
        skip,
        links,
        owner_id: id,
        name: key(text),
        visited: 0,
    };
    for spec in roots {
        let root = match SelectedRoot::open(&spec.path) {
            Ok(r) => r,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => return Err(refused()),
        };
        census
            .walk(&root.dir, &spec.path, 0)
            .map_err(|_| refused())?;
        let current = SelectedRoot::open(&spec.path).map_err(|_| refused())?;
        if (root.device, root.inode) != (current.device, current.inode) {
            return Err(refused());
        }
    }
    // A second equivalent spelling could have appeared since preview even without a new app.
    let verified = (|| -> io::Result<bool> {
        let parent = scanner::open_components(home, item.location)?.ok_or_else(refused)?;
        let before = parent.dir_metadata()?;
        let mut matches = 0;
        for (position, entry) in parent.entries()?.enumerate() {
            if position >= 16_384 {
                return Err(refused());
            }
            let name = entry?.file_name();
            if name.to_str().is_some_and(|s| key(s) == census.name) {
                let meta = parent.symlink_metadata(&name)?;
                if (meta.dev(), meta.ino()) != (item.device, item.inode) {
                    return Ok(false);
                }
                matches += 1;
                if matches > 1 {
                    return Ok(false);
                }
            }
        }
        Ok(matches == 1 && stamp(&before) == stamp(&parent.dir_metadata()?))
    })();
    if matches!(verified, Ok(true)) {
        Ok(())
    } else {
        Err(refused())
    }
}
