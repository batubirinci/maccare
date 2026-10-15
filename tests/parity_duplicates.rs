use std::{io::Write, sync::atomic::AtomicBool, time::SystemTime};

#[allow(dead_code)]
#[path = "../src/model.rs"]
mod model;
#[allow(dead_code)]
#[path = "../src/motion.rs"]
mod motion;
#[allow(dead_code)]
#[path = "../src/persistence.rs"]
mod persistence;
#[allow(dead_code)]
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[allow(dead_code)]
#[path = "../src/theme.rs"]
mod theme;

use scanner::duplicates::{self, DuplicateOptions};

fn canonical(guard: &tempfile::TempDir) -> std::path::PathBuf {
    guard.path().canonicalize().unwrap()
}

fn write_file(path: &std::path::Path, bytes: &[u8], mtime: SystemTime) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, bytes).unwrap();
    let file = std::fs::File::open(path).unwrap();
    file.set_times(std::fs::FileTimes::new().set_modified(mtime))
        .unwrap();
}

#[test]
fn type_groups_map_extensions_to_turkish_titles() {
    use scanner::duplicates::FileKindGroup;
    assert_eq!(
        FileKindGroup::from_extension("pdf"),
        FileKindGroup::Document
    );
    assert_eq!(FileKindGroup::from_extension("PNG"), FileKindGroup::Image);
    assert_eq!(FileKindGroup::from_extension("mp3"), FileKindGroup::Audio);
    assert_eq!(FileKindGroup::from_extension("mov"), FileKindGroup::Video);
    assert_eq!(FileKindGroup::from_extension("xyz"), FileKindGroup::Other);
    assert_eq!(FileKindGroup::Document.title(), "Belge");
    assert_eq!(FileKindGroup::Image.title(), "Resim");
    assert_eq!(FileKindGroup::Audio.title(), "Müzik");
    assert_eq!(FileKindGroup::Video.title(), "Video");
    assert_eq!(FileKindGroup::Other.title(), "Diğer");
}

#[test]
fn minimum_size_option_excludes_small_duplicates() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let now = SystemTime::now();
    write_file(&home.join("a.png"), &[1, 2, 3, 4], now);
    write_file(&home.join("b.png"), &[1, 2, 3, 4], now);
    write_file(&home.join("small.dat"), &[9], now);
    write_file(&home.join("small2.dat"), &[9], now);

    let root = scanner::selected::SelectedRoot::open(&home).unwrap();
    let result = duplicates::scan(
        root,
        &DuplicateOptions {
            minimum_bytes: 2,
            ignore_hidden: false,
        },
        &AtomicBool::new(false),
        |_| {},
    );
    assert_eq!(result.groups.len(), 1);
    assert!(
        result.groups[0].files[0]
            .relative_path
            .to_string_lossy()
            .ends_with("a.png")
    );
}

#[test]
fn ignore_hidden_option_skips_hidden_files() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let now = SystemTime::now();
    write_file(&home.join(".secret.txt"), &[7, 7, 7], now);
    write_file(&home.join(".other.txt"), &[7, 7, 7], now);
    write_file(&home.join("open.txt"), &[5, 5], now);
    write_file(&home.join("open2.txt"), &[5, 5], now);

    let root = scanner::selected::SelectedRoot::open(&home).unwrap();
    let result = duplicates::scan(
        root,
        &DuplicateOptions {
            minimum_bytes: 1,
            ignore_hidden: true,
        },
        &AtomicBool::new(false),
        |_| {},
    );
    assert_eq!(result.groups.len(), 1);
    assert!(
        result.groups[0]
            .files
            .iter()
            .all(|file| !file.relative_path.to_string_lossy().starts_with('.'))
    );
}

#[test]
fn protect_newest_and_oldest_keep_one_copy_and_select_rest() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let old = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(10_000);
    let new = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(90_000);
    write_file(&home.join("old.png"), &[1, 1], old);
    write_file(&home.join("new.png"), &[1, 1], new);

    let root = scanner::selected::SelectedRoot::open(&home).unwrap();
    let mut result = duplicates::scan(
        root,
        &DuplicateOptions::default(),
        &AtomicBool::new(false),
        |_| {},
    );
    assert_eq!(result.groups.len(), 1);
    let group = &mut result.groups[0];
    assert_eq!(group.keep, None);

    duplicates::protect_newest(&mut result.groups);
    let group = &result.groups[0];
    let keeper = group.keep.expect("keeper assigned");
    assert!(
        group.files[keeper]
            .relative_path
            .to_string_lossy()
            .ends_with("new.png")
    );
    assert!(!group.selected[keeper], "keeper is never selected");
    assert!(group.selected.iter().filter(|s| **s).count() == group.files.len() - 1);

    duplicates::protect_oldest(&mut result.groups);
    let group = &result.groups[0];
    let keeper = group.keep.expect("keeper assigned");
    assert!(
        group.files[keeper]
            .relative_path
            .to_string_lossy()
            .ends_with("old.png")
    );
}

#[test]
fn reviewed_files_rejects_selecting_the_keeper() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let now = SystemTime::now();
    write_file(&home.join("x.bin"), &[3, 3], now);
    write_file(&home.join("y.bin"), &[3, 3], now);

    let root = scanner::selected::SelectedRoot::open(&home).unwrap();
    let mut result = duplicates::scan(
        root,
        &DuplicateOptions::default(),
        &AtomicBool::new(false),
        |_| {},
    );
    duplicates::protect_newest(&mut result.groups);
    let reviewed = result.reviewed_files().unwrap();
    assert_eq!(reviewed.len(), 1);
    let _ = std::io::stdout().flush();
}
