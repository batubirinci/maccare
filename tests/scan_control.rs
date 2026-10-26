//! Tarama denetimi: tek seferde tek tarama, gerçek iptal, gerçek ilerleme sayacı. İptal edilen
//! tarama önceki sonuçları bozmaz ve kendi durumunu saklamaz. Yalnız tempdir kullanır.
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

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime},
};

use model::DisposalMode;
use tauri_commands::{apps, browser as browser_cmd, folders, quick, scan_control};

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn home() -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    (guard, home)
}

fn aged(path: &Path, bytes: usize, days: u64) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![7u8; bytes]).unwrap();
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(days * 86_400))
        .unwrap();
}

fn pattern_image(bits: u64) -> image::GrayImage {
    image::GrayImage::from_fn(36, 32, |x, y| {
        let cell = (y / 4) * 8 + (x / 4).min(7);
        image::Luma([if (bits >> cell) & 1 == 1 { 40 } else { 210 }])
    })
}

fn assert_cancelled<T: std::fmt::Debug>(result: io::Result<T>) {
    let error = result.expect_err("iptal edilen tarama sonuç döndürmemeli");
    assert_eq!(error.kind(), io::ErrorKind::Interrupted, "{error}");
    assert!(error.to_string().contains("iptal"), "{error}");
}

// --- tek seferde tek tarama ---

#[test]
fn a_second_scan_cannot_start_while_one_runs() {
    let _serial = serial();
    let first = scan_control::begin().unwrap();
    let error = scan_control::begin()
        .err()
        .expect("ikinci tarama reddedilmeli");
    assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
    assert!(
        error.to_string().contains("Başka bir tarama sürüyor"),
        "{error}"
    );
    drop(first);
    assert!(
        scan_control::begin().is_ok(),
        "ilk tarama bitince yenisi başlar"
    );
}

#[test]
fn cancel_flips_the_active_flag_and_is_a_noop_without_a_scan() {
    let _serial = serial();
    scan_control::cancel();
    let guard = scan_control::begin().unwrap();
    assert!(!guard.cancelled().load(Ordering::Relaxed));
    scan_control::cancel();
    assert!(guard.cancelled().load(Ordering::Relaxed));
    drop(guard);
    let next = scan_control::begin().unwrap();
    assert!(
        !next.cancelled().load(Ordering::Relaxed),
        "önceki taramanın iptali yenisine geçmemeli"
    );
}

#[test]
fn progress_is_the_real_counter_and_resets_when_the_scan_ends() {
    let _serial = serial();
    assert!(!scan_control::progress().active);
    let guard = scan_control::begin().unwrap();
    guard.report(1234);
    let live = scan_control::progress();
    assert!(live.active, "{live:?}");
    assert_eq!(live.inspected, 1234);
    drop(guard);
    let done = scan_control::progress();
    assert!(!done.active && done.inspected == 0, "{done:?}");
}

// --- iptal: sonuç yok, önceki durum korunur ---

#[test]
fn a_cancelled_quick_scan_keeps_the_previous_results_usable() {
    let _serial = serial();
    let (_guard, home) = home();
    aged(&home.join("Library/Caches/com.vendor.tool/a.bin"), 2048, 30);
    let first = quick::start_quick_scan_at(&home).unwrap();

    let cancelled = AtomicBool::new(true);
    assert_cancelled(quick::start_quick_scan_with(&home, &cancelled, |_| {}));

    let report = quick::perform_quick_clean_for(
        Some(first.state_id),
        &["Caches".to_owned()],
        Some(DisposalMode::Delete),
    )
    .expect("iptal edilen tarama önceki sonucu bayatlatmamalı");
    assert_eq!(report.moved_count, 1, "{report:?}");
}

#[test]
fn a_cancelled_deep_scan_keeps_the_previous_results_usable() {
    let _serial = serial();
    let (_guard, home) = home();
    aged(&home.join("Library/Caches/com.vendor.tool/a.bin"), 2048, 30);
    aged(&home.join("Downloads/old.dmg"), 4096, 45);
    let first = quick::start_quick_scan_at(&home).unwrap();
    let options = quick::DeepScanOptions {
        downloads: true,
        large_files: false,
    };

    assert_cancelled(quick::start_deep_scan_with(
        &home,
        &options,
        &AtomicBool::new(true),
        |_| {},
    ));

    let report = quick::perform_quick_clean_for(
        Some(first.state_id),
        &["Caches".to_owned()],
        Some(DisposalMode::Delete),
    )
    .expect("iptal edilen derin tarama önceki sonucu bayatlatmamalı");
    assert_eq!(report.moved_count, 1, "{report:?}");
}

#[test]
fn a_cancelled_duplicate_scan_stores_no_state() {
    let _serial = serial();
    let (_guard, home) = home();
    fs::create_dir_all(home.join("Documents")).unwrap();
    fs::write(home.join("Documents/a.dat"), vec![1u8; 4096]).unwrap();
    fs::write(home.join("Documents/b.dat"), vec![1u8; 4096]).unwrap();
    let before = tauri_commands::next_state_id();
    assert_cancelled(folders::scan_duplicates_with(
        &home,
        Path::new("Documents"),
        &AtomicBool::new(true),
        |_| {},
    ));
    let after = tauri_commands::next_state_id();
    assert_eq!(
        after,
        before + 1,
        "iptal edilen tarama durum kimliği tüketmemeli"
    );
}

#[test]
fn a_cancelled_photo_scan_stores_no_state() {
    let _serial = serial();
    let (_guard, home) = home();
    fs::create_dir_all(home.join("Pictures")).unwrap();
    pattern_image(0x0F0F_3C3C_A5A5_C3C3)
        .save(home.join("Pictures/a.png"))
        .unwrap();
    let before = tauri_commands::next_state_id();
    assert_cancelled(folders::scan_photos_with(
        &home,
        Path::new("Pictures"),
        &AtomicBool::new(true),
        |_| {},
    ));
    let after = tauri_commands::next_state_id();
    assert_eq!(
        after,
        before + 1,
        "iptal edilen tarama durum kimliği tüketmemeli"
    );
}

#[test]
fn a_cancelled_application_scan_returns_no_inventory() {
    let _serial = serial();
    let (_guard, home) = home();
    let apps_dir = home.join("Applications");
    fs::create_dir_all(apps_dir.join("Demo.app/Contents/MacOS")).unwrap();
    fs::write(apps_dir.join("Demo.app/Contents/MacOS/Demo"), [1u8; 2048]).unwrap();
    fs::write(
        apps_dir.join("Demo.app/Contents/Info.plist"),
        b"<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleName</key><string>Demo</string></dict></plist>",
    )
    .unwrap();
    let roots = [apps::AppScanRoot {
        path: apps_dir,
        source: "User",
    }];
    assert_cancelled(apps::scan_apps_roots_with(
        &roots,
        &AtomicBool::new(true),
        |_| {},
    ));
}

// --- gerçek ilerleme sayacı ---

fn counted() -> (std::sync::Arc<Mutex<Vec<usize>>>, impl FnMut(usize)) {
    let seen = std::sync::Arc::new(Mutex::new(Vec::new()));
    let writer = std::sync::Arc::clone(&seen);
    (seen, move |value| writer.lock().unwrap().push(value))
}

fn assert_real_counter(seen: &Mutex<Vec<usize>>, at_least: usize) {
    let values = seen.lock().unwrap().clone();
    assert!(!values.is_empty(), "ilerleme hiç bildirilmedi");
    assert!(
        values.windows(2).all(|pair| pair[0] <= pair[1]),
        "sayaç geriye gitmemeli: {values:?}"
    );
    assert!(
        values.last().copied().unwrap_or(0) >= at_least,
        "son değer en az {at_least} olmalı: {values:?}"
    );
}

#[test]
fn quick_scan_reports_how_many_entries_it_inspected() {
    let _serial = serial();
    let (_guard, home) = home();
    for index in 0..40 {
        aged(
            &home.join(format!("Library/Caches/com.vendor.tool/f{index:02}.bin")),
            64,
            30,
        );
    }
    let (seen, progress) = counted();
    quick::start_quick_scan_with(&home, &AtomicBool::new(false), progress).unwrap();
    assert_real_counter(&seen, 40);
}

#[test]
fn deep_scan_counter_keeps_growing_across_its_phases() {
    let _serial = serial();
    let (_guard, home) = home();
    for index in 0..10 {
        aged(
            &home.join(format!("Library/Caches/com.vendor.tool/f{index}.bin")),
            64,
            30,
        );
        aged(&home.join(format!("Downloads/d{index}.dmg")), 64, 45);
    }
    let options = quick::DeepScanOptions {
        downloads: true,
        large_files: false,
    };
    let (seen, progress) = counted();
    quick::start_deep_scan_with(&home, &options, &AtomicBool::new(false), progress).unwrap();
    // 10 önbellek dosyası + klasörü, sonra 10 İndirilen: sayaç ikinci aşamada sıfırlanmaz.
    assert_real_counter(&seen, 21);
}

#[test]
fn duplicate_and_photo_scans_report_inspected_entries() {
    let _serial = serial();
    let (_guard, home) = home();
    fs::create_dir_all(home.join("Documents")).unwrap();
    fs::create_dir_all(home.join("Pictures")).unwrap();
    for index in 0..70u64 {
        fs::write(
            home.join(format!("Documents/f{index:02}.dat")),
            vec![index as u8; 2048],
        )
        .unwrap();
        pattern_image(index.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 0x5555)
            .save(home.join(format!("Pictures/p{index:02}.png")))
            .unwrap();
    }
    let (seen, progress) = counted();
    folders::scan_duplicates_with(
        &home,
        Path::new("Documents"),
        &AtomicBool::new(false),
        progress,
    )
    .unwrap();
    assert_real_counter(&seen, 64);

    let (seen, progress) = counted();
    folders::scan_photos_with(
        &home,
        Path::new("Pictures"),
        &AtomicBool::new(false),
        progress,
    )
    .unwrap();
    assert_real_counter(&seen, 64);
}

#[test]
fn application_scan_reports_inspected_entries() {
    let _serial = serial();
    let (_guard, home) = home();
    let apps_dir = home.join("Applications");
    for index in 0..3 {
        let bundle = apps_dir.join(format!("Demo{index}.app/Contents"));
        fs::create_dir_all(bundle.join("MacOS")).unwrap();
        fs::write(bundle.join("MacOS/Demo"), [1u8; 512]).unwrap();
        fs::write(
            bundle.join("Info.plist"),
            b"<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleName</key><string>Demo</string></dict></plist>",
        )
        .unwrap();
    }
    let roots = [apps::AppScanRoot {
        path: apps_dir,
        source: "User",
    }];
    let (seen, progress) = counted();
    apps::scan_apps_roots_with(&roots, &AtomicBool::new(false), progress).unwrap();
    assert_real_counter(&seen, 1);
}

// --- arayüz iş parçacığını kilitlemeyen komutlar ---

/// Tauri 2'de `async` olmayan komut ana iş parçacığında koşar: tarama sürerken pencere donar,
/// ilerleme güncellenmez ve iptal düğmesi tıklanamaz. Tarama komutlarının hepsi `async`.
#[test]
fn every_scan_command_runs_off_the_main_thread() {
    const SOURCES: [(&str, &str, &str); 7] = [
        (
            include_str!("../src/tauri_commands/quick.rs"),
            "fn start_quick_scan(",
            "quick",
        ),
        (
            include_str!("../src/tauri_commands/quick.rs"),
            "fn start_deep_scan(",
            "deep",
        ),
        (
            include_str!("../src/tauri_commands/browser.rs"),
            "fn scan_browser(",
            "browser",
        ),
        (
            include_str!("../src/tauri_commands/folders.rs"),
            "fn scan_duplicates(",
            "duplicates",
        ),
        (
            include_str!("../src/tauri_commands/folders.rs"),
            "fn scan_photos(",
            "photos",
        ),
        (
            include_str!("../src/tauri_commands/apps.rs"),
            "fn scan_apps(",
            "apps",
        ),
        (
            include_str!("../src/tauri_commands/system.rs"),
            "fn scan_startup(",
            "startup",
        ),
    ];
    for (source, signature, name) in SOURCES {
        let at = source
            .find(signature)
            .unwrap_or_else(|| panic!("{name}: {signature} bulunamadı"));
        let before = &source[..at];
        let attribute = before
            .lines()
            .rev()
            .find(|line| line.trim_start().starts_with("#[tauri::command"))
            .unwrap_or_else(|| panic!("{name}: komut özniteliği yok"));
        let is_async = attribute.contains("(async)") || before.trim_end().ends_with("pub async");
        assert!(is_async, "{name}: ana iş parçacığında koşuyor: {attribute}");
    }
}

/// P13-E2: Tarayıcı taraması da tek etkin tarama yuvasından geçer (AGENTS.md), iptal edilebilir ve iptal edilen
/// tarama önceki sonucu bozmaz.
#[test]
fn a_cancelled_browser_scan_keeps_the_previous_results_usable() {
    let _serial = serial();
    let (_guard, home) = home();
    let history = home.join("Library/Application Support/Google/Chrome/Default/History");
    aged(&history, 512, 3);
    let first = browser_cmd::scan_browser_with(&home, &AtomicBool::new(false), |_| {}).unwrap();
    assert_eq!(first.entries.len(), 1, "{:?}", first.issues);
    // Yeni bir dosya göründü ama tarama iptal edildi: önceki durum yerinde kalmalı.
    aged(
        &home.join("Library/Application Support/Google/Chrome/Default/Network/Cookies"),
        256,
        3,
    );
    assert_cancelled(browser_cmd::scan_browser_with(
        &home,
        &AtomicBool::new(true),
        |_| {},
    ));
    let selection: Vec<_> = first
        .entries
        .iter()
        .map(|entry| browser_cmd::BrowserSelectionDto {
            browser: entry.browser.clone(),
            profile: entry.profile.clone(),
            category: entry.category.clone(),
            path: entry.path.clone(),
        })
        .collect();
    let report =
        browser_cmd::clean_browser_with_mode(&home, &selection, DisposalMode::Delete).unwrap();
    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert!(!history.exists());
}

#[test]
fn browser_scan_reports_how_many_entries_it_inspected() {
    let _serial = serial();
    let (_guard, home) = home();
    for index in 0..40 {
        aged(
            &home.join(format!(
                "Library/Caches/Google/Chrome/Default/Cache/f{index:02}.bin"
            )),
            64,
            30,
        );
    }
    let (seen, progress) = counted();
    browser_cmd::scan_browser_with(&home, &AtomicBool::new(false), progress).unwrap();
    assert_real_counter(&seen, 40);
}

#[test]
fn the_browser_scan_command_takes_the_one_scan_slot() {
    let source = include_str!("../src/tauri_commands/browser.rs");
    let at = source.find("fn scan_browser(").expect("scan_browser");
    let body = &source[at..at + source[at..].find("\n}\n").unwrap()];
    assert!(body.contains("scan_control::run"), "{body}");
}
