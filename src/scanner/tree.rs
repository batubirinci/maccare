//! Bir klasör ağacını bütün olarak okur: boyutu, dosya sayısı ve en yeni değişikliği. Salt okunur ve
//! yetenek-görelidir; sembolik bağları ve başka aygıtları izlemez. Yalnız kökten bakılan yere inen
//! zincir açıktır: bekleyen her kardeşi açık tutmak launchd'nin 256 dosyalık sınırını dolduruyordu.

use std::{
    collections::{HashMap, hash_map::Entry},
    ffi::{OsStr, OsString},
    io,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, SystemTime},
};

use cap_std::fs::{Dir, Metadata, MetadataExt};

use super::{held_bytes, open_listed};

/// Bir ağacın en yeni dosyası; `complete` değilse ağaçta okunamayan bir yer vardır.
#[derive(Clone, Copy)]
pub(super) struct Activity {
    pub newest: Option<SystemTime>,
    pub complete: bool,
}

impl Activity {
    pub const NONE: Self = Self {
        newest: None,
        complete: true,
    };

    pub fn add(&mut self, other: Self) {
        self.newest = self.newest.max(other.newest);
        self.complete &= other.complete;
    }
}

/// Listelenmiş ama henüz açılmamış bir alt klasör.
pub(super) struct Listed {
    pub name: OsString,
    pub segments: Vec<String>,
    pub device: u64,
    pub inode: u64,
}

pub(super) struct Content {
    pub size_bytes: u64,
    pub file_count: u64,
    pub activity: Activity,
    /// Sabit bağlantılı dosyalar: ağaçta henüz görülmeyen bağlantıların sayısı ve tuttuğu alan.
    links: HashMap<u64, (u64, u64)>,
}

impl Content {
    /// Ağaç silinince geri gelen alan: dışarıda bağlantısı kalan dosyanın verisi silinmez.
    pub fn reclaimable_bytes(&self) -> u64 {
        let kept: u64 = self
            .links
            .values()
            .filter(|(unseen, _)| *unseen > 0)
            .map(|(_, bytes)| bytes)
            .sum();
        self.size_bytes.saturating_sub(kept)
    }
}

pub(super) struct TreeReader<'a, P> {
    pub device: u64,
    /// Kökün kendisi bir iletide bu adla geçer.
    pub root_name: String,
    /// Dosyanın hangi tarihi sayılır: `modified` ya da `modified_or_placed`.
    pub date_of: fn(&Metadata) -> Option<SystemTime>,
    pub cancelled: &'a AtomicBool,
    pub on_progress: P,
    pub inspected: usize,
    pub issues: Vec<String>,
}

impl<P: FnMut(usize)> TreeReader<'_, P> {
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    pub fn label(&self, segments: &[String]) -> String {
        if segments.is_empty() {
            self.root_name.clone()
        } else {
            segments.join("/")
        }
    }

    /// Okunamayan yer sessizce atlanmaz: adıyla bildirilir ve ağaç eksik sayılır.
    pub fn fail(&mut self, activity: &mut Activity, segments: &[String], error: &io::Error) {
        activity.complete = false;
        let name = self.label(segments);
        self.issues.push(format!("{name}: {error}"));
    }

    /// Bir klasörün normal dosyalarını sayar, gerçek alt klasörlerini döndürür.
    pub fn list(
        &mut self,
        dir: &Dir,
        segments: &[String],
        activity: &mut Activity,
        mut on_file: impl FnMut(&Metadata),
    ) -> Vec<Listed> {
        let mut folders = Vec::new();
        let entries = match dir.read_dir(".") {
            Ok(entries) => entries,
            Err(error) => {
                self.fail(activity, segments, &error);
                return folders;
            }
        };
        for entry in entries {
            if self.is_cancelled() {
                break;
            }
            let name = match entry {
                Ok(entry) => entry.file_name(),
                Err(error) => {
                    self.fail(activity, segments, &error);
                    continue;
                }
            };
            self.inspected += 1;
            if self.inspected.is_multiple_of(64) {
                (self.on_progress)(self.inspected);
            }
            let metadata = match dir.symlink_metadata(&name) {
                Ok(metadata) => metadata,
                Err(error) => {
                    self.fail(activity, &below(segments, &name), &error);
                    continue;
                }
            };
            if metadata.file_type().is_symlink() {
                continue;
            }
            if metadata.dev() != self.device {
                // Klasör taşınınca içine bağlı disk de onunla gider: böyle bir ağaç eksik sayılır.
                let mounted = io::Error::other("başka bir disk bağlı, içine bakılmadı");
                self.fail(activity, &below(segments, &name), &mounted);
                continue;
            }
            if metadata.is_dir() {
                folders.push(Listed {
                    segments: below(segments, &name),
                    name,
                    device: metadata.dev(),
                    inode: metadata.ino(),
                });
            } else if metadata.is_file() && name != FINDER_VIEW_FILE {
                activity.newest = activity.newest.max((self.date_of)(&metadata));
                on_file(&metadata);
            }
        }
        folders
    }

    /// Bir alt ağacın bütün dosyaları.
    pub fn read_tree(&mut self, parent: &Dir, folder: &Listed) -> Content {
        let mut content = Content {
            size_bytes: 0,
            file_count: 0,
            links: HashMap::new(),
            activity: Activity::NONE,
        };
        let mut stack = Vec::from_iter(self.read_folder(parent, folder, &mut content));
        while let Some((dir, waiting)) = stack.last_mut() {
            if self.is_cancelled() {
                break;
            }
            match waiting.pop() {
                Some(next) => {
                    let opened = self.read_folder(dir, &next, &mut content);
                    stack.extend(opened);
                }
                None => {
                    stack.pop();
                }
            }
        }
        content
    }

    fn read_folder(
        &mut self,
        parent: &Dir,
        folder: &Listed,
        content: &mut Content,
    ) -> Option<(Dir, Vec<Listed>)> {
        match open_listed(parent, &folder.name, folder.device, folder.inode) {
            Ok(dir) => {
                let waiting =
                    self.list(&dir, &folder.segments, &mut content.activity, |metadata| {
                        content.file_count += 1;
                        let bytes = held_bytes(metadata);
                        if metadata.nlink() > 1 {
                            match content.links.entry(metadata.ino()) {
                                // Sabit bağlantının verisi ağaçta bir kez sayılır.
                                Entry::Occupied(mut link) => {
                                    let (unseen, _) = link.get_mut();
                                    *unseen = unseen.saturating_sub(1);
                                    return;
                                }
                                Entry::Vacant(link) => {
                                    link.insert((metadata.nlink() - 1, bytes));
                                }
                            }
                        }
                        content.size_bytes = content.size_bytes.saturating_add(bytes);
                    });
                Some((dir, waiting))
            }
            Err(error) => {
                self.fail(&mut content.activity, &folder.segments, &error);
                None
            }
        }
    }
}

/// Finder bunu klasöre yalnız bakılınca da yazar: ne içeriktir ne kullanım.
const FINDER_VIEW_FILE: &str = ".DS_Store";

fn below(segments: &[String], name: &OsStr) -> Vec<String> {
    let mut path = segments.to_vec();
    path.push(name.to_string_lossy().into_owned());
    path
}

pub(super) fn modified(metadata: &Metadata) -> Option<SystemTime> {
    metadata.modified().ok().map(|time| time.into_std())
}

/// Dosyanın değiştiği ya da buraya konduğu an, hangisi yeniyse. Taşınan, kopyalanan ve arşivden
/// açılan dosya eski değişiklik tarihini korur; sistemin tuttuğu tarih (ctime) ise yenilenir.
pub(super) fn modified_or_placed(metadata: &Metadata) -> Option<SystemTime> {
    let placed = u64::try_from(metadata.ctime())
        .ok()
        .zip(u32::try_from(metadata.ctime_nsec()).ok())
        .map(|(seconds, nanos)| SystemTime::UNIX_EPOCH + Duration::new(seconds, nanos));
    modified(metadata).max(placed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gerçek disk bağlanmaz: okuyucuya klasörünkinden farklı bir aygıt numarası verilir.
    #[test]
    fn a_disk_mounted_inside_makes_the_tree_incomplete() {
        let guard = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(guard.path().join("onbellek/disk")).unwrap();
        let parent = Dir::open_ambient_dir(guard.path(), cap_std::ambient_authority()).unwrap();
        let metadata = parent.symlink_metadata("onbellek").unwrap();
        let folder = Listed {
            name: "onbellek".into(),
            segments: vec!["onbellek".to_owned()],
            device: metadata.dev(),
            inode: metadata.ino(),
        };
        let mut reader = TreeReader {
            device: metadata.dev() + 1,
            root_name: String::new(),
            date_of: modified,
            cancelled: &AtomicBool::new(false),
            on_progress: |_| {},
            inspected: 0,
            issues: Vec::new(),
        };
        assert!(!reader.read_tree(&parent, &folder).activity.complete);
        assert_eq!(
            reader.issues,
            ["onbellek/disk: başka bir disk bağlı, içine bakılmadı"]
        );
    }
}
