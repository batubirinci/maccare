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
#[allow(dead_code)]
#[path = "support/mod.rs"]
mod support;
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[path = "../src/tauri_commands/mod.rs"]
mod tauri_commands;
#[path = "../src/theme.rs"]
mod theme;

use model::DisposalMode;
use persistence::{ExclusionRules, LocalStore, MAX_EXCLUDED_PATHS, Preferences};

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
    let prefs = Preferences {
        excluded_paths: vec![
            "~/Library/Caches/com.important.app".to_owned(),
            "/opt/homebrew/var".to_owned(),
        ],
        ..Preferences::default()
    };
    assert!(prefs.validate().is_ok());

    for bad in [
        "~/Library/../.ssh",
        "/tmp/foo/../bar",
        "relative/path",
        "~/bad\0path",
        "",
        "   ",
    ] {
        let p = Preferences {
            excluded_paths: vec![bad.to_owned()],
            ..Preferences::default()
        };
        assert!(p.validate().is_err(), "{bad:?} reddedilmeli");
    }

    let too_many = Preferences {
        excluded_paths: (0..=MAX_EXCLUDED_PATHS)
            .map(|i| format!("~/keep-{i}"))
            .collect(),
        ..Preferences::default()
    };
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
excluded_paths = ["~/Projeler/koru", 42, "~/../etc/passwd", "/Users/demo/ok"]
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
fn unavailable_preferences_make_clean_fail_closed_but_missing_preferences_do_not() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let _store = LocalStore::for_home(&home).unwrap();
    let sample = home.join("Projects/app/node_modules");
    let file = home.join("Library/Application Support/MacCare/preferences.toml");
    assert!(!LocalStore::exclusion_rules(&home).protects_selection(&sample));
    for unreadable in ["[not valid TOML", "excluded_paths = 42"] {
        std::fs::write(&file, unreadable).unwrap();
        let rules = LocalStore::exclusion_rules(&home);
        assert!(rules.integrity_issue().is_some());
        assert!(rules.protects_selection(&sample));
    }
}

#[test]
fn simultaneous_row_actions_keep_every_rule_and_a_damaged_file_requires_explicit_repair() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let store = LocalStore::for_home(&home).unwrap();
    std::thread::scope(|threads| {
        for id in 0..8 {
            let home = &home;
            threads.spawn(move || {
                tauri_commands::prefs::add_excluded_path_at(home, &format!("~/keep-{id}")).unwrap()
            });
        }
    });
    let loaded = store.load_preferences().value;
    for id in 0..8 {
        assert!(loaded.excluded_paths.contains(&format!("~/keep-{id}")));
    }
    let file = home.join("Library/Application Support/MacCare/preferences.toml");
    let damaged = b"[bad TOML";
    std::fs::write(&file, damaged).unwrap();
    assert!(tauri_commands::prefs::add_excluded_path_at(&home, "~/another").is_err());
    assert!(tauri_commands::prefs::remove_excluded_path_at(&home, "~/keep-0").is_err());
    assert_eq!(std::fs::read(file).unwrap(), damaged);
}

#[test]
fn path_exclusion_matches_descendants_case_insensitively() {
    let home = Path::new("/Users/demo");
    let rules = ExclusionRules::new(home, &["~/Library/Caches/com.keep.app".to_owned()]);
    assert!(rules.excludes(&home.join("Library/Caches/com.keep.app")));
    assert!(rules.excludes(&home.join("library/caches/COM.KEEP.APP/sub/a.bin")));
    assert!(!rules.excludes(&home.join("Library/Caches/com.keep.app2/a.bin")));
}

#[test]
fn excluded_folder_is_skipped_in_quick_scan_and_dev_projects() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let now = SystemTime::now();
    let old = days_ago(now, 45);

    let keep_cache = home.join("Library/Caches/com.keep.app/data.bin");
    let drop_cache = home.join("Library/Caches/com.drop.app/data.bin");
    let late_cache = home.join("Library/Caches/com.late.app/data.bin");
    for p in [&keep_cache, &drop_cache, &late_cache] {
        support::own_cache_of(p);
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
        let marker = p.parent().unwrap().with_file_name("package.json");
        std::fs::write(&marker, b"{}").unwrap();
        set_mtime(&marker, old);
    }

    tauri_commands::prefs::add_excluded_path_at(&home, "~/Library/Caches/com.keep.app").unwrap();
    tauri_commands::prefs::add_excluded_path_at(&home, "~/Projeler/korunan-app").unwrap();

    // Hızlı Temizlik: yalnız com.drop.app taranmalı ve silinmeli; com.keep.app yerinde kalmalı.
    let quick = tauri_commands::quick::start_quick_scan_at(&home).unwrap();
    assert_eq!(
        quick.total_items, 2,
        "yalnız hariç tutulmayan adaylar: {quick:?}"
    );
    let page =
        tauri_commands::quick::quick_files_page(quick.state_id, "Caches".to_owned(), 0, None)
            .unwrap();
    assert_eq!(page.items.len(), 2);
    assert!(
        page.items
            .iter()
            .all(|item| !item.path.contains("com.keep.app"))
    );
    assert!(
        tauri_commands::quick::quick_files_page(quick.state_id + 100, "Caches".to_owned(), 0, None)
            .is_err()
    );
    tauri_commands::prefs::add_excluded_path_at(&home, "~/Library/Caches/com.late.app").unwrap();
    let clean = tauri_commands::quick::perform_quick_clean_for(
        Some(quick.state_id),
        &["Caches".to_owned()],
        None,
        Some(DisposalMode::Delete),
    )
    .unwrap();
    assert_eq!(clean.moved_count, 1);
    assert_eq!(clean.failed_count, 1);
    assert!(clean.issues[0].contains("hariç tutma"));
    assert!(late_cache.is_file());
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

#[test]
fn whole_directory_selection_preserves_excluded_children_and_safe_siblings_remain_available() {
    use std::sync::atomic::AtomicBool;
    use tauri_commands::{dev, disk_map, prefs};

    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let work = home.join("Projects");
    let now = SystemTime::now();
    for project in ["retained", "available"] {
        let file = work.join(project).join("node_modules/keep.txt");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, b"fixture").unwrap();
        set_mtime(&file, days_ago(now, 45));
        let marker = work.join(project).join("package.json");
        std::fs::write(&marker, b"{}").unwrap();
        set_mtime(&marker, days_ago(now, 45));
    }
    let before = dev::scan_dev_projects_at(&home, &work, 30, now).unwrap();
    assert_eq!(before.items.len(), 2);
    prefs::add_excluded_path_at(&home, "~/Projects/retained/node_modules/keep.txt").unwrap();

    let retained = vec!["retained".to_owned(), "node_modules".to_owned()];
    let refused = dev::clean_dev_projects_at(
        before.state_id,
        vec![retained.clone()],
        Some(DisposalMode::Delete),
    )
    .unwrap();
    assert_eq!((refused.moved_count, refused.failed_count), (0, 1));
    assert!(work.join("retained/node_modules/keep.txt").is_file());
    let after = dev::scan_dev_projects_at(&home, &work, 30, now).unwrap();
    assert_eq!(after.items.len(), 1);
    assert_eq!(after.items[0].project_name, "available");

    let disk = disk_map::scan_disk_map_at(&home, &work, &AtomicBool::new(false), |_| {}).unwrap();
    let kept = disk
        .root
        .children
        .iter()
        .find(|n| n.name == "retained")
        .unwrap();
    let other = disk
        .root
        .children
        .iter()
        .find(|n| n.name == "available")
        .unwrap();
    assert!(kept.protected);
    assert!(!other.protected);
    let dir = disk_map::get_disk_map_children_at(disk.scan_id, &retained, 1, 0).unwrap();
    assert!(dir.protected && dir.children[0].protected);
    let file = disk
        .top_files
        .iter()
        .find(|f| f.path == ["retained", "node_modules", "keep.txt"])
        .unwrap();
    assert!(file.protected);
    let rejected = disk_map::trash_disk_map_items_with_mode(
        &home,
        disk.scan_id,
        &[retained],
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(rejected.moved_count, 0);
    assert_eq!(rejected.issues.len(), 1);
    assert!(work.join("retained/node_modules/keep.txt").is_file());
}
