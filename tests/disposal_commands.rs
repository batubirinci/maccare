//! Temizlik komutlarında silme biçimi ve Çöp'ü boşaltma. Yalnız tempdir ve
//! sahte HOME; `.Trash` bilerek yok bırakılan testler kalıcı biçimin Çöp'e hiç
//! dokunmadığını kanıtlar. `LAST_SCAN` küreseli yalnız bir testte kullanılır.
#![allow(dead_code)]

#[path = "../src/cleanup.rs"]
mod cleanup;
#[path = "../src/eraser.rs"]
mod eraser;
#[path = "../src/model.rs"]
mod model;
#[path = "../src/motion.rs"]
mod motion;
#[path = "../src/persistence.rs"]
mod persistence;
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[path = "../src/startup.rs"]
mod startup;
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[path = "../src/tauri_commands/mod.rs"]
mod tauri_commands;
#[path = "../src/theme.rs"]
mod theme;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use model::DisposalMode;
use tauri_commands::{disk_map as disk_cmd, folders as folders_cmd, quick as quick_cmd};

fn home() -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    (guard, home)
}

fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn age_days(path: &Path, days: u64) {
    let modified = std::time::SystemTime::now() - std::time::Duration::from_secs(days * 86_400);
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
}

#[test]
fn quick_clean_delete_mode_erases_without_trash_and_records_mode() {
    let (_guard, home) = home();
    write(&home.join("Library/Caches/app/old.bin"), &[1u8; 64]);
    age_days(&home.join("Library/Caches/app/old.bin"), 30);

    quick_cmd::start_quick_scan_at(&home).unwrap();
    let report =
        quick_cmd::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Delete))
            .unwrap();

    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert_eq!(report.freed_bytes, 64);
    assert!(!home.join("Library/Caches/app/old.bin").exists());
    assert!(!home.join(".Trash").exists(), "kalıcı biçim Çöp'e dokunmaz");
    let statistics = persistence::LocalStore::for_home(&home)
        .unwrap()
        .load_statistics()
        .value;
    assert_eq!(
        statistics.history.last().map(|entry| entry.disposal),
        Some(DisposalMode::Delete)
    );
}

#[test]
fn duplicate_secure_delete_keeps_keeper() {
    let (_guard, home) = home();
    write(&home.join("Downloads/keep.txt"), &[9u8; 1_100_000]);
    write(&home.join("Downloads/drop.txt"), &[9u8; 1_100_000]);
    let scan = folders_cmd::scan_duplicates_at(&home, &home.join("Downloads")).unwrap();
    let keep_index = scan.groups[0]
        .files
        .iter()
        .position(|file| file.path.ends_with("keep.txt"))
        .unwrap();
    let selection = vec![folders_cmd::DuplicateCleanSelection {
        group_index: 0,
        keep_index,
        remove_indexes: vec![1 - keep_index],
    }];

    let report = folders_cmd::clean_duplicates_with_mode(
        &home,
        &home,
        scan.state_id,
        &selection,
        DisposalMode::SecureDelete,
    )
    .unwrap();

    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert!(home.join("Downloads/keep.txt").exists());
    assert!(!home.join("Downloads/drop.txt").exists());
    assert!(!home.join(".Trash").exists());
}

#[test]
fn disk_map_delete_mode_erases_whole_folder() {
    let (_guard, home) = home();
    write(&home.join("Downloads/sub/x.bin"), &[1u8; 300]);
    write(&home.join("Downloads/sub/deep/y.bin"), &[1u8; 200]);
    write(&home.join("Downloads/keep.txt"), b"keep");
    let dto = disk_cmd::scan_disk_map_at(
        &home,
        Path::new("Downloads"),
        &AtomicBool::new(false),
        |_| {},
    )
    .unwrap();

    let report = disk_cmd::trash_disk_map_items_with_mode(
        &home,
        dto.scan_id,
        &[vec!["sub".to_owned()]],
        DisposalMode::Delete,
    )
    .unwrap();

    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert_eq!(report.freed_bytes, 500);
    assert!(!home.join("Downloads/sub").exists());
    assert!(home.join("Downloads/keep.txt").exists());
}

#[test]
fn app_uninstall_delete_mode_needs_no_trash() {
    let (_guard, home) = home();
    let apps_dir = home.join("Applications");
    write(&apps_dir.join("Demo.app/Contents/MacOS/Demo"), &[1u8; 2048]);
    write(
        &apps_dir.join("Demo.app/Contents/Info.plist"),
        b"<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleName</key><string>Demo</string></dict></plist>",
    );
    let roots = [tauri_commands::apps::AppScanRoot {
        path: apps_dir.clone(),
        source: "User",
    }];
    let selection = [apps_dir.join("Demo.app").to_string_lossy().into_owned()];

    let report = tauri_commands::apps::uninstall_apps_with_mode(
        &home,
        &roots,
        &selection,
        DisposalMode::Delete,
    )
    .unwrap();

    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert!(!apps_dir.join("Demo.app").exists());
    assert!(!home.join(".Trash").exists(), "kalıcı biçim Çöp'e dokunmaz");
}

#[test]
fn missing_mode_uses_saved_default() {
    let (_guard, home) = home();
    assert_eq!(
        tauri_commands::resolve_mode(&home, None),
        DisposalMode::Trash
    );
    let store = persistence::LocalStore::for_home(&home).unwrap();
    store
        .save_preferences(&persistence::Preferences {
            default_disposal: DisposalMode::Delete,
            ..persistence::Preferences::default()
        })
        .unwrap();
    assert_eq!(
        tauri_commands::resolve_mode(&home, None),
        DisposalMode::Delete
    );
    assert_eq!(
        tauri_commands::resolve_mode(&home, Some(DisposalMode::Trash)),
        DisposalMode::Trash,
        "açık seçim varsayılanı ezer"
    );
}
