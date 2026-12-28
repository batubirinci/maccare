//! Faz 4B: Kalıcı Hariç Tutma Listesi (Whitelist) testleri — doğrulama, kısmi hasar
//! kurtarma, tarama/temizlik engeli ve Tauri IPC akışları.
#![allow(dead_code)]

use std::{
    fs::File,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[path = "../src/cleanup.rs"]
mod cleanup;
#[path = "../src/eraser.rs"]
mod eraser;
#[path = "../src/helper_protocol.rs"]
mod helper_protocol;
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

use model::DisposalMode;
use persistence::{LocalStore, MAX_EXCLUDED_PATHS, Preferences, is_path_excluded};

fn canonical_home(guard: &tempfile::TempDir) -> PathBuf {
    guard.path().canonicalize().unwrap()
}

fn set_mtime(path: &Path, at: SystemTime) {
    let file = File::open(path).unwrap();
    file.set_times(std::fs::FileTimes::new().set_modified(at))
        .unwrap();
}

fn days_ago(now: SystemTime, days: u64) -> SystemTime {
    now.checked_sub(Duration::from_secs(days * 24 * 60 * 60))
        .unwrap_or(UNIX_EPOCH)
}

#[test]
fn excluded_paths_validation_accepts_valid_and_rejects_traversal_nul_or_overflow() {
    let mut prefs = Preferences::default();
    prefs.excluded_paths = vec![
        "~/Library/Caches/com.important.app".to_owned(),
        "/opt/homebrew/var".to_owned(),
    ];
    assert!(prefs.validate().is_ok());

    for bad in [
        "~/Library/../.ssh",
        "/tmp/foo/../bar",
        "relative/path",
        "~/bad\0path",
        "",
        "   ",
    ] {
        let mut p = Preferences::default();
        p.excluded_paths = vec![bad.to_owned()];
        assert!(p.validate().is_err(), "{bad:?} reddedilmeli");
    }

    let mut too_many = Preferences::default();
    too_many.excluded_paths = (0..=MAX_EXCLUDED_PATHS)
        .map(|i| format!("~/keep-{i}"))
        .collect();
    assert!(too_many.validate().is_err());
}

#[test]
fn damaged_excluded_path_in_toml_drops_only_bad_entry_and_preserves_other_settings() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let store = LocalStore::for_home(&home).unwrap();
    let prefs_file = home.join("Library/Application Support/MacCare/preferences.toml");
    std::fs::write(
        &prefs_file,
        r#"
keep_local_statistics = false
quick_clean_age_days = 14
excluded_paths = ["~/Projeler/koru", "~/../etc/passwd", "/Users/demo/ok"]
"#,
    )
    .unwrap();

    let loaded = store.load_preferences();
    assert!(
        loaded.issue.is_some(),
        "bozuk hariç tutma girdisi #settingsFileIssue üretmeli"
    );
    assert!(
        !loaded.value.keep_local_statistics,
        "istatistik kapatma tercihi bozulmamalı"
    );
    assert_eq!(loaded.value.quick_clean_age_days, 14);
    assert_eq!(
        loaded.value.excluded_paths,
        vec!["~/Projeler/koru".to_owned(), "/Users/demo/ok".to_owned()]
    );
}

#[test]
fn path_exclusion_matches_descendants_case_insensitively() {
    let home = Path::new("/Users/demo");
    let rules = vec!["~/Library/Caches/com.keep.app".to_owned()];
    assert!(is_path_excluded(
        home,
        Path::new("/Users/demo/Library/Caches/com.keep.app"),
        &rules
    ));
    assert!(is_path_excluded(
        home,
        Path::new("/Users/demo/library/caches/COM.KEEP.APP/sub/a.bin"),
        &rules
    ));
    assert!(!is_path_excluded(
        home,
        Path::new("/Users/demo/Library/Caches/com.keep.app2/a.bin"),
        &rules
    ));
}

#[test]
fn excluded_folder_is_skipped_in_quick_scan_and_dev_projects() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let now = SystemTime::now();
    let old = days_ago(now, 45);

    let keep_cache = home.join("Library/Caches/com.keep.app/data.bin");
    let drop_cache = home.join("Library/Caches/com.drop.app/data.bin");
    for p in [&keep_cache, &drop_cache] {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, vec![1u8; 4096]).unwrap();
        set_mtime(p, old);
    }

    let workspace = home.join("Projeler");
    let keep_proj = workspace.join("korunan-app/node_modules/a.js");
    let drop_proj = workspace.join("silinecek-app/node_modules/b.js");
    for p in [&keep_proj, &drop_proj] {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, vec![2u8; 4096]).unwrap();
        set_mtime(p, old);
    }

    tauri_commands::prefs::add_excluded_path_at(&home, "~/Library/Caches/com.keep.app").unwrap();
    tauri_commands::prefs::add_excluded_path_at(&home, "~/Projeler/korunan-app").unwrap();

    // Hızlı Temizlik: yalnız com.drop.app taranmalı ve silinmeli; com.keep.app yerinde kalmalı.
    let quick = tauri_commands::quick::start_quick_scan_at(&home).unwrap();
    assert_eq!(
        quick.total_items, 1,
        "yalnız hariç tutulmayan aday: {quick:?}"
    );
    let clean = tauri_commands::quick::perform_quick_clean_for(
        Some(quick.state_id),
        &["Caches".to_owned()],
        Some(DisposalMode::Delete),
    )
    .unwrap();
    assert_eq!(clean.moved_count, 1);
    assert!(keep_cache.exists(), "hariç tutulan önbellek korunmalı");
    assert!(
        !drop_cache.exists(),
        "hariç tutulmayan önbellek temizlenmeli"
    );

    // Atıl proje taraması: yalnız silinecek-app/node_modules dönmeli.
    let dev = tauri_commands::dev::scan_dev_projects_at(&home, &workspace, 30, now).unwrap();
    assert_eq!(dev.items.len(), 1);
    assert_eq!(dev.items[0].display_path, "silinecek-app/node_modules");
}
