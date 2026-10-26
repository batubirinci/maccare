//! Hızlı/derin tarama kapsamı testleri. Yalnız tempdir kullanır.
#![allow(dead_code)]

#[path = "../src/cleanup.rs"]
mod cleanup;
#[allow(dead_code)]
#[path = "../src/eraser.rs"]
mod eraser;
#[allow(dead_code)]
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

use tauri_commands::quick;

#[test]
fn quick_scan_skips_browser_cache_trees() {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    for rel in [
        "Library/Caches/com.apple.Safari/a.db",
        "Library/Caches/Google/Chrome/Default/b.bin",
        "Library/Caches/Firefox/Profiles/c.bin",
        "Library/Caches/com.vendor.tool/keep.bin",
        "Library/Caches/com.vendor.tool/Firefox/x.bin",
    ] {
        let path = home.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"x").unwrap();
    }
    let config = scanner::ScanConfig::for_home(
        home,
        std::time::Duration::ZERO,
        std::time::SystemTime::now(),
    );
    let result = scanner::scan(&config, &std::sync::atomic::AtomicBool::new(false), |_| {});
    let paths: Vec<String> = result
        .candidates
        .iter()
        .map(|c| c.relative_path.display().to_string())
        .collect();
    // Yalnız kök-göreli yol hariç tutulur: iç içe `Firefox` hâlâ taranır.
    let mut paths = paths;
    paths.sort();
    assert_eq!(
        paths,
        vec![
            "com.vendor.tool/Firefox/x.bin".to_string(),
            "com.vendor.tool/keep.bin".to_string()
        ],
        "{paths:?}"
    );
    assert!(result.issues.is_empty(), "{:?}", result.issues);
}

/// Seyrek dosya: büyük boyutlar gerçek bayt yazmadan oluşur.
fn aged(path: &std::path::Path, bytes: u64, days: u64) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = std::fs::File::create(path).unwrap();
    file.set_len(bytes).unwrap();
    file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(days * 86_400))
        .unwrap();
}

#[test]
fn default_large_file_threshold_is_the_documented_500_mb() {
    // Ayarlar'daki MB, Finder'ın MB'sidir (P14-E8): tam 500 MB.
    assert_eq!(
        persistence::Preferences::default().clutter_minimum_bytes,
        500_000_000
    );
}

#[test]
fn deep_scan_large_file_threshold_follows_the_saved_preference() {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    aged(&home.join("Movies/mid.mov"), 2 << 20, 0);
    aged(&home.join("Movies/tiny.mov"), 10, 0);
    let large_only = quick::DeepScanOptions {
        downloads: false,
        large_files: true,
    };
    let large_count = |result: &quick::QuickScanResultDto| {
        result
            .categories
            .iter()
            .find(|c| c.category == "LargeFiles")
            .map_or(0, |c| c.item_count)
    };

    let before = quick::start_deep_scan_at(&home, &large_only).unwrap();
    assert_eq!(large_count(&before), 0, "varsayılan eşik 2 MiB'ı yakalamaz");

    let preferences = persistence::Preferences {
        clutter_minimum_bytes: 1 << 20,
        ..Default::default()
    };
    persistence::LocalStore::for_home(&home)
        .unwrap()
        .save_preferences(&preferences)
        .unwrap();

    let after = quick::start_deep_scan_at(&home, &large_only).unwrap();
    assert_eq!(
        large_count(&after),
        1,
        "Ayarlar'daki 1 MB eşiği uygulanmalı"
    );
    assert!(
        after
            .items
            .iter()
            .any(|item| item.path == "~/Movies/mid.mov")
    );
    assert!(after.items.iter().all(|item| !item.path.contains("tiny")));
}

#[test]
fn deep_scan_adds_opt_in_downloads_and_large_files() {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    aged(&home.join("Downloads/old.dmg"), 10, 45);
    aged(&home.join("Downloads/new.dmg"), 10, 1);
    aged(&home.join("Movies/big.mov"), 600 << 20, 0);
    aged(
        &home.join("Movies/Lib.imovielibrary/inner.mov"),
        600 << 20,
        0,
    );
    aged(&home.join("Documents/small.pdf"), 10, 400);
    // Gizli girdiler (.localized, gizli dizinler, .git) kişisel köklerde atlanır.
    aged(&home.join("Downloads/.localized"), 10, 45);
    aged(&home.join("Downloads/.hidden_dir/x.dmg"), 10, 45);
    aged(&home.join("Documents/repo/.git/big.pack"), 600 << 20, 0);
    aged(&home.join("Downloads/huge.iso"), 600 << 20, 45);

    let none = quick::DeepScanOptions {
        downloads: false,
        large_files: false,
    };
    let base = quick::start_deep_scan_at(&home, &none).unwrap();
    assert!(
        base.categories
            .iter()
            .all(|c| c.category != "Downloads" && c.category != "LargeFiles")
    );

    let all = quick::DeepScanOptions {
        downloads: true,
        large_files: true,
    };
    let result = quick::start_deep_scan_at(&home, &all).unwrap();
    let count = |name: &str| {
        result
            .categories
            .iter()
            .find(|c| c.category == name)
            .map_or(0, |c| c.item_count)
    };
    assert_eq!(
        count("Downloads"),
        2,
        "yalnız 30 günden eski, gizli olmayan indirilenler"
    );
    assert_eq!(
        count("LargeFiles"),
        1,
        "paket içi, .git içi ve İndirilenler dosyaları sayılmaz"
    );
    assert!(
        result
            .items
            .iter()
            .any(|item| item.path == "~/Downloads/old.dmg")
    );
    assert!(
        result.items.iter().all(|item| !item.path.contains("/.")),
        "{:?}",
        result.items
    );
    assert!(
        result
            .items
            .iter()
            .any(|item| item.path == "~/Movies/big.mov")
    );
}
