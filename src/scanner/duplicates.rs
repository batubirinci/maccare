use std::{
    collections::HashMap,
    io::{self, Read},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use super::selected::{SelectedFile, SelectedRoot, walk};

/// Coarse file type buckets used by the duplicates filter chips.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileKindGroup {
    Document,
    Image,
    Audio,
    Video,
    Other,
}

impl FileKindGroup {
    pub fn from_extension(extension: &str) -> Self {
        match extension.to_ascii_lowercase().as_str() {
            "pdf" | "doc" | "docx" | "txt" | "md" | "rtf" | "odt" | "pages" => Self::Document,
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tiff" | "tif" | "heic" => {
                Self::Image
            }
            "mp3" | "wav" | "aac" | "flac" | "m4a" | "ogg" => Self::Audio,
            "mp4" | "mov" | "mkv" | "avi" | "webm" | "m4v" => Self::Video,
            _ => Self::Other,
        }
    }

    pub fn of_path(path: &Path) -> Self {
        path.extension()
            .and_then(|extension| extension.to_str())
            .map_or(Self::Other, Self::from_extension)
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Document => "Belge",
            Self::Image => "Resim",
            Self::Audio => "Müzik",
            Self::Video => "Video",
            Self::Other => "Diğer",
        }
    }
}

/// User preferences applied while scanning for duplicates.
#[derive(Clone, Copy, Debug, Default)]
pub struct DuplicateOptions {
    pub minimum_bytes: u64,
    pub ignore_hidden: bool,
}

/// Mark the newest copy of each group as the keeper and select the rest.
pub fn protect_newest(groups: &mut [DuplicateGroup]) {
    protect_by_mtime(groups, true)
}

/// Mark the oldest copy of each group as the keeper and select the rest.
pub fn protect_oldest(groups: &mut [DuplicateGroup]) {
    protect_by_mtime(groups, false)
}

fn protect_by_mtime(groups: &mut [DuplicateGroup], keep_newest: bool) {
    for group in groups.iter_mut() {
        if group.files.is_empty() {
            continue;
        }
        let mut keeper = 0;
        for index in 1..group.files.len() {
            let newer =
                group.files[index].identity.modified > group.files[keeper].identity.modified;
            if newer == keep_newest {
                keeper = index;
            }
        }
        group.selected = vec![true; group.files.len()];
        group.selected[keeper] = false;
        group.keep = Some(keeper);
    }
}

#[derive(Clone, Debug)]
pub struct DuplicateGroup {
    pub files: Vec<SelectedFile>,
    pub keep: Option<usize>,
    pub selected: Vec<bool>,
}

#[derive(Clone, Debug)]
pub struct DuplicateResult {
    pub root: SelectedRoot,
    pub groups: Vec<DuplicateGroup>,
    pub issues: Vec<String>,
    pub inspected: usize,
    pub cancelled: bool,
}

impl DuplicateResult {
    /// Return only explicitly selected copies from groups with a distinct keeper.
    pub fn reviewed_files(&self) -> io::Result<Vec<&SelectedFile>> {
        let mut files = Vec::new();
        for group in &self.groups {
            if !group.selected.iter().any(|selected| *selected) {
                continue;
            }
            let keep = group.keep.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "choose a copy to keep")
            })?;
            if keep >= group.files.len()
                || group.selected.get(keep) == Some(&true)
                || group.selected.len() != group.files.len()
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "invalid duplicate selection",
                ));
            }
            files.extend(
                group
                    .files
                    .iter()
                    .zip(&group.selected)
                    .filter_map(|(file, selected)| selected.then_some(file)),
            );
        }
        Ok(files)
    }
}

/// Hash same-size files with bounded streaming reads and group exact digest matches.
pub fn scan(
    root: SelectedRoot,
    options: &DuplicateOptions,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(usize),
) -> DuplicateResult {
    let walked = walk(&root, cancelled, &mut progress);
    let mut by_size: HashMap<u64, Vec<SelectedFile>> = HashMap::new();
    for file in walked.files {
        if file.identity.size < options.minimum_bytes {
            continue;
        }
        if options.ignore_hidden
            && file.relative_path.components().any(|component| {
                component
                    .as_os_str()
                    .to_str()
                    .is_some_and(|name| name.starts_with('.'))
            })
        {
            continue;
        }
        by_size.entry(file.identity.size).or_default().push(file);
    }
    let mut issues = walked.issues;
    let mut by_hash: HashMap<(u64, blake3::Hash), Vec<SelectedFile>> = HashMap::new();
    let mut inspected = walked.inspected;
    for (size, mut files) in by_size {
        // Aynı inode'a giden sabit bağlantılar tek veridir: biri ötekinin kopyası sayılmaz ve ikinci
        // kez özetlenmez (silmek yer açmaz). Yol sırasındaki ilki temsilcidir.
        files.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
        let mut seen = std::collections::HashSet::new();
        files.retain(|file| seen.insert((file.identity.device, file.identity.inode)));
        if files.len() < 2 {
            continue;
        }
        for file in files {
            if cancelled.load(Ordering::Relaxed) {
                break;
            }
            inspected += 1;
            if inspected.is_multiple_of(64) {
                progress(inspected);
            }
            match hash_file(&root, &file, cancelled) {
                Ok(hash) => by_hash.entry((size, hash)).or_default().push(file),
                Err(error)
                    if error.kind() == io::ErrorKind::Interrupted
                        && cancelled.load(Ordering::Relaxed) =>
                {
                    break;
                }
                Err(error) => issues.push(format!("{}: {error}", file.relative_path.display())),
            }
        }
    }
    let mut groups = by_hash
        .into_values()
        .filter(|files| files.len() > 1)
        .map(|mut files| {
            files.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
            let selected = vec![false; files.len()];
            DuplicateGroup {
                files,
                keep: None,
                selected,
            }
        })
        .collect::<Vec<_>>();
    groups.sort_by(|a, b| a.files[0].relative_path.cmp(&b.files[0].relative_path));
    let was_cancelled = cancelled.load(Ordering::Relaxed);
    if was_cancelled {
        groups.clear();
    }
    DuplicateResult {
        root,
        groups,
        issues,
        inspected,
        cancelled: was_cancelled,
    }
}

fn hash_file(
    root: &SelectedRoot,
    file: &SelectedFile,
    cancelled: &AtomicBool,
) -> io::Result<blake3::Hash> {
    let mut opened = root.open_file(file)?;
    let hash = hash_stream(&mut opened, cancelled)?;
    let after = opened.metadata()?;
    if after.len() != file.identity.size || after.modified()?.into_std() != file.identity.modified {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file changed while hashing",
        ));
    }
    Ok(hash)
}

fn hash_stream(reader: &mut impl Read, cancelled: &AtomicBool) -> io::Result<blake3::Hash> {
    let mut hasher = blake3::Hasher::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "duplicate scan cancelled",
            ));
        }
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            return Ok(hasher.finalize());
        }
        hasher.update(&buffer[..count]);
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{self, Read},
        sync::atomic::{AtomicBool, Ordering},
    };

    struct CancelAfterFirstChunk<'a> {
        file: cap_std::fs::File,
        cancelled: &'a AtomicBool,
        read_once: bool,
    }

    impl Read for CancelAfterFirstChunk<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let count = self.file.read(buffer)?;
            if count > 0 && !self.read_once {
                self.read_once = true;
                self.cancelled.store(true, Ordering::Relaxed);
            }
            Ok(count)
        }
    }

    #[test]
    fn hashing_stops_between_chunks_when_scan_is_cancelled() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("large"), vec![42_u8; 256 * 1024]).unwrap();
        let root = super::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
        let file = &super::walk(&root, &AtomicBool::new(false), |_| {}).files[0];
        let cancelled = AtomicBool::new(false);
        let mut reader = CancelAfterFirstChunk {
            file: root.open_file(file).unwrap(),
            cancelled: &cancelled,
            read_once: false,
        };
        let error = super::hash_stream(&mut reader, &cancelled).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    }
}
