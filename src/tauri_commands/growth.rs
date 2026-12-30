//! On-demand logical folder-size snapshots. No contents, telemetry, or cleanup commands.
use super::{disk_map::Scope, scan_control};
use crate::{
    persistence::{ExclusionRules, LocalStore},
    scanner::{
        self,
        selected::{SelectedRoot, is_package},
    },
};
use cap_std::fs::{Dir, Metadata, MetadataExt};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_ROWS: usize = 4096;
const MAX_ENTRIES: usize = 1_000_000;
const MAX_DEPTH: usize = 96;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub name: String,
    pub identity: Option<String>,
    pub bytes: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub version: u8,
    pub root: String,
    pub measured_at: u64,
    pub scope_hash: String,
    pub rows: Vec<Row>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Measurement {
    pub current: Snapshot,
    pub previous: Option<Snapshot>,
    pub missing: usize,
    pub stored: bool,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaselineStatus {
    pub measured_at: Option<u64>,
    pub can_persist: bool,
    pub unreadable: bool,
}

fn unavailable(message: &'static str) -> io::Error {
    io::Error::other(message)
}
fn identity(meta: &Metadata) -> String {
    let id = format!("{}:{}", meta.dev(), meta.ino());
    // Include the volume's birth timestamp when supported, so a recycled inode
    // does not identify a newly created folder as the previous measurement.
    meta.created()
        .ok()
        .and_then(|t| t.into_std().duration_since(UNIX_EPOCH).ok())
        .map_or_else(|| id.clone(), |t| format!("{id}:{}", t.as_nanos()))
}

fn read_saved(home: &Path) -> io::Result<Option<Snapshot>> {
    let Some(text) = LocalStore::growth_record(home)? else {
        return Ok(None);
    };
    let out: Snapshot = serde_json::from_str(&text)
        .map_err(|_| unavailable("Önceki ölçüm okunamadı; yerel ölçümü unutup tekrar deneyin."))?;
    if out.version != 1 || out.rows.len() > MAX_ROWS {
        return Err(unavailable("Önceki ölçüm bu sürümle uyumlu değil."));
    }
    Ok(Some(out))
}
fn policy(home: &Path) -> io::Result<(ExclusionRules, String, bool)> {
    let prefs = LocalStore::read_preferences(home);
    let rules = LocalStore::exclusion_rules(home);
    if prefs.issue.is_some() || rules.integrity_issue().is_some() {
        return Err(unavailable(
            "Koruma ayarları doğrulanamadı. Ölçüm yapılmadı.",
        ));
    }
    let mut paths = prefs.value.excluded_paths;
    paths.sort();
    let mut key = blake3::Hasher::new();
    for path in paths {
        key.update(path.as_bytes());
        key.update(&[0]);
    }
    Ok((
        rules,
        key.finalize().to_hex().to_string(),
        prefs.value.keep_local_statistics,
    ))
}
#[tauri::command(async)]
pub fn growth_baseline_status() -> Result<BaselineStatus, String> {
    let home = super::get_verified_home()?;
    let (_, _, can_persist) = policy(&home).map_err(|e| super::describe_error(&e))?;
    let previous = if can_persist {
        read_saved(&home)
    } else {
        Ok(None)
    };
    let unreadable = previous.is_err();
    Ok(BaselineStatus {
        measured_at: previous.ok().flatten().map(|s| s.measured_at),
        can_persist,
        unreadable,
    })
}
#[tauri::command(async)]
pub fn forget_growth_baseline() -> Result<(), String> {
    LocalStore::forget_growth_record(&super::get_verified_home()?)
        .map_err(|e| super::describe_error(&e))
}

struct Budget<'a> {
    cancel: &'a AtomicBool,
    report: &'a dyn Fn(usize),
    entries: usize,
}
impl Budget<'_> {
    fn tick(&mut self) -> io::Result<()> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(scan_control::cancelled_error());
        }
        self.entries += 1;
        if self.entries > MAX_ENTRIES {
            return Err(unavailable(
                "Ölçüm sınırı aşıldı; daha küçük bir klasör seçin.",
            ));
        }
        if self.entries == 1 || self.entries.is_multiple_of(64) {
            (self.report)(self.entries)
        }
        Ok(())
    }
}
fn same(a: &Metadata, b: &Metadata) -> bool {
    a.dev() == b.dev() && a.ino() == b.ino()
}
fn open_child(parent: &Dir, name: &std::ffi::OsStr, expected: &Metadata) -> io::Result<Dir> {
    let d = parent.open_dir(name)?;
    if !same(expected, &d.metadata(".")?) {
        return Err(unavailable("Klasör ölçüm sırasında değişti."));
    }
    Ok(d)
}
/// A failed descendant invalidates this direct child's entire total. Hard-linked names
/// are counted once within a direct child; these per-folder totals must not be summed as disk use.
fn subtree(
    dir: &Dir,
    device: u64,
    depth: usize,
    budget: &mut Budget<'_>,
    links: &mut HashSet<(u64, u64)>,
) -> io::Result<u64> {
    if depth > MAX_DEPTH {
        return Err(unavailable("Alt klasörlerin tamamı ölçülemedi."));
    }
    let mut total = 0u64;
    for entry in dir.entries()? {
        budget.tick()?;
        let name = entry?.file_name();
        if name.as_encoded_bytes().starts_with(b".") || is_package(&name) {
            continue;
        }
        let m = dir.symlink_metadata(&name)?;
        if m.is_symlink() || m.dev() != device {
            continue;
        }
        let bytes = if m.is_dir() {
            let child = open_child(dir, &name, &m)?;
            let value = subtree(&child, device, depth + 1, budget, links)?;
            if !same(&m, &dir.symlink_metadata(&name)?) {
                return Err(unavailable("Klasör ölçüm sırasında değişti."));
            }
            value
        } else if m.is_file() && (m.nlink() == 1 || links.insert((m.dev(), m.ino()))) {
            m.len()
        } else {
            0
        };
        total = total
            .checked_add(bytes)
            .ok_or_else(|| unavailable("Klasör boyutu gösterim sınırını aşıyor."))?;
    }
    Ok(total)
}
fn hashed_name(name: &str) -> String {
    blake3::hash(name.as_bytes()).to_hex().to_string()
}
fn persist(home: &Path, snapshot: &Snapshot) -> io::Result<()> {
    let mut opaque = snapshot.clone();
    for r in &mut opaque.rows {
        r.name = hashed_name(&r.name);
    }
    let text = serde_json::to_string(&opaque).map_err(io::Error::other)?;
    LocalStore::save_growth_record(home, &text)
}
fn visible_previous(mut old: Snapshot, current: &Snapshot) -> (Snapshot, usize) {
    let count = old.rows.len();
    if (old.root.as_str(), old.scope_hash.as_str())
        != (current.root.as_str(), current.scope_hash.as_str())
    {
        old.rows.clear();
        return (old, 0);
    }
    let names: HashMap<_, _> = current
        .rows
        .iter()
        .map(|r| (hashed_name(&r.name), r.name.as_str()))
        .collect();
    old.rows.retain_mut(|r| {
        if let Some(name) = names.get(&r.name) {
            r.name = (*name).to_owned();
            true
        } else {
            false
        }
    });
    let missing = count - old.rows.len();
    (old, missing)
}

/// Validate every parent from the verified home down to the opened root. A
/// same-device endpoint alone cannot detect a path that crossed and returned.
pub(crate) fn home_scope(
    home_id: (u64, u64),
    root_id: (u64, u64),
    chain: &[scanner::ChainStep],
) -> bool {
    let Some(pos) = chain.iter().position(|(id, _)| *id == home_id) else {
        return false;
    };
    let below = &chain[pos + 1..];
    !below.is_empty()
        && chain.last().map(|(id, _)| *id) == Some(root_id)
        && below.iter().all(|((dev, _), name)| {
            *dev == home_id.0 && name.as_ref().is_some_and(|n| !n.starts_with('.'))
        })
        && below[0]
            .1
            .as_ref()
            .is_some_and(|n| !n.eq_ignore_ascii_case("Library"))
}

pub(crate) fn measure_at(
    home: &Path,
    folder: &Path,
    save: bool,
    expected: Option<&str>,
    cancel: &AtomicBool,
    report: &dyn Fn(usize),
) -> io::Result<Measurement> {
    if !folder.is_absolute() {
        return Err(unavailable("Ölçmek için bir klasör seçin."));
    }
    let (rules, stamp, can_persist) = policy(home)?;
    if rules.excludes(folder) {
        return Err(unavailable("Seçilen klasör hariç tutma listesinde."));
    }
    let (_, home_chain) = scanner::open_verified_chain(home)?;
    let root = SelectedRoot::open(folder)?;
    let scope = Scope::locate(&home_chain, &root);
    let (_, chain) = scanner::open_verified_chain(folder)?;
    let home_id = home_chain
        .last()
        .map(|(id, _)| *id)
        .ok_or_else(|| unavailable("Ev klasörü doğrulanamadı."))?;
    if !matches!(scope, Scope::InsideHome(_))
        || !home_scope(home_id, (root.device, root.inode), &chain)
    {
        return Err(unavailable(
            "Ev klasörünüzün içinde, gizli, korunan veya başka bir aygıtta olmayan bir alt klasör seçin.",
        ));
    }
    let root_id = identity(&root.dir.metadata(".")?);
    let old = if !save && can_persist {
        read_saved(home)?
    } else {
        None
    };
    if !save
        && (expected.is_some_and(|id| id != root_id)
            || old.as_ref().is_some_and(|s| s.root != root_id))
    {
        return Err(unavailable(
            "Seçilen klasörün kimliği ilk ölçümle eşleşmiyor; karşılaştırma yapılmadı.",
        ));
    }
    if !save && old.as_ref().is_some_and(|s| s.scope_hash != stamp) {
        return Err(unavailable(
            "Koruma kapsamı değişti; yeni bir ilk ölçüm kaydedin.",
        ));
    }
    let mut rows = Vec::new();
    let mut budget = Budget {
        cancel,
        report,
        entries: 0,
    };
    for entry in root.dir.entries()? {
        budget.tick()?;
        let name = entry?.file_name();
        if name.as_encoded_bytes().starts_with(b".") || is_package(&name) {
            continue;
        }
        let Some(text) = name.to_str() else {
            return Err(unavailable(
                "Bir klasör adı güvenle gösterilemedi; ölçüm tamamlanmadı.",
            ));
        };
        if scope.is_protected(&[text.to_owned()])
            || rules.protects_selection(&root.path.join(&name))
        {
            continue;
        }
        let row = match root.dir.symlink_metadata(&name) {
            Ok(m) if m.is_dir() && !m.is_symlink() && m.dev() == root.device => {
                let bytes = open_child(&root.dir, &name, &m).and_then(|d| {
                    let sum = subtree(&d, root.device, 0, &mut budget, &mut HashSet::new())?;
                    if !same(&m, &root.dir.symlink_metadata(&name)?) {
                        return Err(unavailable("Klasör ölçüm sırasında değişti."));
                    }
                    Ok(sum)
                });
                if budget.entries > MAX_ENTRIES {
                    return Err(unavailable(
                        "Ölçüm sınırı aşıldı; daha küçük bir klasör seçin.",
                    ));
                }
                Row {
                    name: text.to_owned(),
                    identity: Some(identity(&m)),
                    bytes: bytes.ok().map(|b| b.to_string()),
                }
            }
            Ok(_) => continue,
            Err(_) => Row {
                name: text.to_owned(),
                identity: None,
                bytes: None,
            },
        };
        rows.push(row);
        if rows.len() > MAX_ROWS {
            return Err(unavailable(
                "Çok fazla alt klasör var; daha küçük bir klasör seçin.",
            ));
        }
    }
    // Re-open the path, not just the retained handle, before allowing a comparison/save.
    let end = SelectedRoot::open(folder)?;
    if end.device != root.device || end.inode != root.inode {
        return Err(unavailable("Klasör ölçüm sırasında değişti."));
    }
    let (_, now_stamp, still_allowed) = policy(home)?;
    if now_stamp != stamp || can_persist != still_allowed {
        return Err(unavailable(
            "Koruma ayarları değişti; ölçümü yeniden başlatın.",
        ));
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(scan_control::cancelled_error());
    }
    let measured_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_secs();
    let current = Snapshot {
        version: 1,
        root: root_id,
        measured_at,
        scope_hash: stamp,
        rows,
    };
    let (previous, missing) = old
        .map(|s| visible_previous(s, &current))
        .map_or((None, 0), |(s, n)| (Some(s), n));
    if save && can_persist {
        persist(home, &current)?
    }
    Ok(Measurement {
        current,
        previous,
        missing,
        stored: save && can_persist,
    })
}
#[tauri::command(async)]
pub fn measure_folder_growth(
    folder: String,
    save_baseline: bool,
    expected_root: Option<String>,
) -> Result<Measurement, String> {
    let home = super::get_verified_home()?;
    scan_control::run(|cancel, report| {
        measure_at(
            &home,
            &PathBuf::from(folder),
            save_baseline,
            expected_root.as_deref(),
            cancel,
            report,
        )
    })
}
