//! Atıl geliştirici proje derleme klasörleri tarayıcısı (`node_modules`, `target`, `.next`, `.venv`).
//!
//! Salt okunur ve yetenek-göreli (`cap_std`) yürür; sembolik bağları, farklı aygıtları,
//! uygulama paketlerini ve korunan ev ağaçlarını asla izlemez.

use std::{
    collections::HashSet,
    io,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, SystemTime},
};

use cap_std::fs::{Dir, MetadataExt};

use super::{
    held_bytes,
    roots::SafetyTier,
    selected::{SelectedRoot, is_package},
};

const MAX_SCAN_DEPTH: usize = 6;
const DAY_SECS: u64 = 24 * 60 * 60;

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
}

#[derive(Clone, Debug)]
pub struct StaleDevArtifact {
    pub relative_path: PathBuf,
    pub segments: Vec<String>,
    pub project_name: String,
    pub kind: DevArtifactKind,
    pub size_bytes: u64,
    pub file_count: u64,
    pub inactive_days: u64,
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

/// Kullanıcının seçtiği proje üst klasöründe en az `minimum_age` süredir değişmemiş
/// derleme klasörlerini (`node_modules`, `target`, `.next`, `.venv`) bulur.
pub fn scan_stale_projects(
    root: &SelectedRoot,
    minimum_age: Duration,
    now: SystemTime,
    cancelled: &AtomicBool,
    mut is_protected: impl FnMut(&[String]) -> bool,
    mut on_progress: impl FnMut(usize),
) -> io::Result<DevProjectScan> {
    root.revalidate_identity()?;
    let mut artifacts = Vec::new();
    let mut issues = Vec::new();
    let mut inspected = 0usize;

    let root_dir = root.dir.try_clone()?;
    let root_name = root
        .path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Projeler")
        .to_owned();

    let mut stack: Vec<(Dir, Vec<String>, usize)> = vec![(root_dir, Vec::new(), 0)];
    while let Some((dir, segments, depth)) = stack.pop() {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        let entries = match dir.read_dir(".") {
            Ok(entries) => entries,
            Err(err) => {
                let label = if segments.is_empty() {
                    root_name.clone()
                } else {
                    segments.join("/")
                };
                issues.push(format!("{label}: {err}"));
                continue;
            }
        };

        // Bir dizindeki doğrudan kaynak dosyalarının (ve `src` altındaki bir seviye dosyaların)
        // en güncel değişiklik zamanını hesapla ki aktif projelerin eski `node_modules` klasörleri
        // yanlışlıkla "atıl" sayılmasın.
        let mut sibling_latest: Option<SystemTime> = None;
        let mut candidate_dirs = Vec::new();
        let mut subdirs = Vec::new();

        for entry in entries {
            if cancelled.load(Ordering::Relaxed) {
                break;
            }
            let entry = match entry {
                Ok(e) => e,
                Err(err) => {
                    issues.push(err.to_string());
                    continue;
                }
            };
            inspected += 1;
            if inspected.is_multiple_of(64) {
                on_progress(inspected);
            }
            let name = entry.file_name();
            let name_str = name.to_string_lossy().into_owned();
            if name_str == ".DS_Store" || name_str == ".git" {
                continue;
            }
            let meta = match dir.symlink_metadata(&name) {
                Ok(m) => m,
                Err(err) => {
                    let mut p = segments.clone();
                    p.push(name_str);
                    issues.push(format!("{}: {err}", p.join("/")));
                    continue;
                }
            };
            if meta.file_type().is_symlink() || meta.dev() != root.device {
                continue;
            }
            if meta.is_file() {
                if let Ok(modified) = meta.modified() {
                    let m = modified.into_std();
                    sibling_latest = Some(sibling_latest.map_or(m, |prev| prev.max(m)));
                }
                continue;
            }
            if !meta.is_dir() {
                continue;
            }

            let mut child_segments = segments.clone();
            child_segments.push(name_str.clone());
            if is_protected(&child_segments) {
                continue;
            }

            if let Some(kind) = DevArtifactKind::from_dir_name(&name_str) {
                candidate_dirs.push((name, child_segments, kind, meta.dev(), meta.ino()));
                continue;
            }

            // `.next` ve `.venv` dışındaki gizli dizinlere ve uygulama paketlerine inme.
            if name_str.starts_with('.') || is_package(&name) {
                continue;
            }
            if depth < MAX_SCAN_DEPTH {
                subdirs.push((name, child_segments, meta.dev(), meta.ino()));
            }
        }

        // Eğer bu klasörde aday derleme klasörü varsa, `src` gibi alt klasörlerin
        // doğrudan dosyalarının en güncel mtime'ına da bak (aktif proje tespiti).
        if !candidate_dirs.is_empty() {
            for (sub_name, _, dev, ino) in &subdirs {
                if let Ok(sub) = open_verified_subdir(&dir, sub_name, *dev, *ino)
                    && let Some(recent) = latest_shallow_file_mtime(&sub, root.device)
                {
                    sibling_latest = Some(sibling_latest.map_or(recent, |prev| prev.max(recent)));
                }
            }
        }

        let project_name = segments
            .last()
            .cloned()
            .unwrap_or_else(|| root_name.clone());

        for (name, child_segments, kind, dev, ino) in candidate_dirs {
            if cancelled.load(Ordering::Relaxed) {
                break;
            }
            let Ok(artifact_dir) = open_verified_subdir(&dir, &name, dev, ino) else {
                continue;
            };
            let Some(measure) = measure_artifact_dir(
                &artifact_dir,
                root.device,
                cancelled,
                &mut inspected,
                &mut on_progress,
            ) else {
                continue;
            };
            let latest = match (measure.latest_mtime, sibling_latest) {
                (Some(a), Some(b)) => a.max(b),
                (Some(a), None) => a,
                (None, Some(b)) => b,
                (None, None) => {
                    // Boş klasörün kendi mtime'ını yedek olarak kullan.
                    match artifact_dir.metadata(".").and_then(|m| m.modified()) {
                        Ok(m) => m.into_std(),
                        Err(_) => continue,
                    }
                }
            };
            let Ok(age) = now.duration_since(latest) else {
                continue;
            };
            if age < minimum_age {
                continue;
            }
            let relative_path: PathBuf = child_segments.iter().collect();
            artifacts.push(StaleDevArtifact {
                relative_path,
                segments: child_segments,
                project_name: project_name.clone(),
                kind,
                size_bytes: measure.size_bytes,
                file_count: measure.file_count,
                inactive_days: age.as_secs() / DAY_SECS,
                device: dev,
                inode: ino,
            });
        }

        for (name, child_segments, dev, ino) in subdirs {
            if cancelled.load(Ordering::Relaxed) {
                break;
            }
            match open_verified_subdir(&dir, &name, dev, ino) {
                Ok(child) => stack.push((child, child_segments, depth + 1)),
                Err(err) => issues.push(format!("{}: {err}", child_segments.join("/"))),
            }
        }
    }

    on_progress(inspected);
    let was_cancelled = cancelled.load(Ordering::Relaxed);
    if was_cancelled {
        artifacts.clear();
    } else {
        artifacts.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    }

    Ok(DevProjectScan {
        artifacts,
        issues,
        cancelled: was_cancelled,
        inspected,
    })
}

fn open_verified_subdir(
    parent: &Dir,
    name: &std::ffi::OsStr,
    dev: u64,
    ino: u64,
) -> io::Result<Dir> {
    let opened = parent.open_dir(name)?;
    let after = opened.metadata(".")?;
    if after.dev() != dev || after.ino() != ino {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "selected file parent changed",
        ));
    }
    Ok(opened)
}

fn latest_shallow_file_mtime(dir: &Dir, expected_dev: u64) -> Option<SystemTime> {
    let entries = dir.read_dir(".").ok()?;
    let mut latest: Option<SystemTime> = None;
    for entry in entries.flatten().take(128) {
        let name = entry.file_name();
        let Ok(meta) = dir.symlink_metadata(&name) else {
            continue;
        };
        if meta.file_type().is_symlink() || meta.dev() != expected_dev || !meta.is_file() {
            continue;
        }
        if let Ok(m) = meta.modified() {
            let m = m.into_std();
            latest = Some(latest.map_or(m, |prev| prev.max(m)));
        }
    }
    latest
}

struct DirMeasure {
    size_bytes: u64,
    file_count: u64,
    latest_mtime: Option<SystemTime>,
}

fn measure_artifact_dir(
    root_dir: &Dir,
    expected_dev: u64,
    cancelled: &AtomicBool,
    inspected: &mut usize,
    on_progress: &mut impl FnMut(usize),
) -> Option<DirMeasure> {
    let Ok(start) = root_dir.try_clone() else {
        return None;
    };
    let mut stack = vec![start];
    let mut seen_inodes = HashSet::<(u64, u64)>::new();
    let mut size_bytes = 0u64;
    let mut file_count = 0u64;
    let mut latest_mtime: Option<SystemTime> = None;

    while let Some(dir) = stack.pop() {
        if cancelled.load(Ordering::Relaxed) {
            return None;
        }
        let Ok(entries) = dir.read_dir(".") else {
            continue;
        };
        for entry in entries.flatten() {
            if cancelled.load(Ordering::Relaxed) {
                return None;
            }
            *inspected += 1;
            if (*inspected).is_multiple_of(256) {
                on_progress(*inspected);
            }
            let name = entry.file_name();
            let Ok(meta) = dir.symlink_metadata(&name) else {
                continue;
            };
            if meta.file_type().is_symlink() || meta.dev() != expected_dev {
                continue;
            }
            if meta.is_dir() {
                if let Ok(child) = open_verified_subdir(&dir, &name, meta.dev(), meta.ino()) {
                    stack.push(child);
                }
                continue;
            }
            if !meta.is_file() {
                continue;
            }
            file_count += 1;
            if let Ok(m) = meta.modified() {
                let m = m.into_std();
                latest_mtime = Some(latest_mtime.map_or(m, |prev| prev.max(m)));
            }
            if meta.nlink() <= 1 || seen_inodes.insert((meta.dev(), meta.ino())) {
                size_bytes = size_bytes.saturating_add(held_bytes(&meta));
            }
        }
    }

    Some(DirMeasure {
        size_bytes,
        file_count,
        latest_mtime,
    })
}
