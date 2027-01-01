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
#[allow(dead_code)]
#[path = "support/mod.rs"]
mod support;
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
    support::own_cache_of(path);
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

    let (now, cancelled) = (SystemTime::now(), AtomicBool::new(true));
    assert_cancelled(quick::start_quick_scan_with(
        &home,
        &[],
        now,
        &cancelled,
        |_| {},
    ));

    let report = quick::perform_quick_clean_for(
        Some(first.state_id),
        &["Caches".to_owned()],
        None,
        Some(DisposalMode::Delete),
    )
    .expect("iptal edilen tarama önceki sonucu bayatlatmamalı");
    assert_eq!(report.moved_count, 1, "{report:?}");
}

/// İptal taramayı olduğu yerde keser; önbelleği dosya dosya okuyan da bütün okuyan da sürdürmez.
#[test]
fn a_cancelled_quick_scan_stops_where_it_is() {
    let _serial = serial();
    let (_guard, home) = home();
    for index in 0..200 {
        let file = format!("Library/Caches/com.vendor.tool/f{index:03}.bin");
        aged(&home.join(file), 1, 30);
    }
    // Uygulamalar aranmazsa aynı klasör tanınmaz ve bütün olarak okunur.
    for apps in [vec![home.join("Applications")], Vec::new()] {
        let (now, cancelled) = (SystemTime::now(), AtomicBool::new(false));
        let mut seen = Vec::new();
        assert_cancelled(quick::start_quick_scan_with(
            &home,
            &apps,
            now,
            &cancelled,
            |inspected| {
                cancelled.store(true, Ordering::Relaxed);
                seen.push(inspected);
            },
        ));
        assert_eq!(seen.len(), 1, "{seen:?}");
    }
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
        &[],
        &options,
        SystemTime::now(),
        &AtomicBool::new(true),
        |_| {},
    ));

    let report = quick::perform_quick_clean_for(
        Some(first.state_id),
        &["Caches".to_owned()],
        None,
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
    let (now, running) = (SystemTime::now(), AtomicBool::new(false));
    quick::start_quick_scan_with(&home, &[], now, &running, progress).unwrap();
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
    let (now, running) = (SystemTime::now(), AtomicBool::new(false));
    quick::start_deep_scan_with(&home, &[], &options, now, &running, progress).unwrap();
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

/// Tauri 2'de `async` olmayan komut ana iş parçacığında koşar: o bitene kadar pencere donar,
/// ilerleme güncellenmez ve iptal düğmesi tıklanamaz. Diskte gezen, temizleyen ya da ölçen komut
/// bu yüzden `async`tir; listedekiler yalnız bir bayrağa bakar ya da kısa bir sistem çağrısı yapar.
#[test]
fn only_short_commands_run_on_the_main_thread() {
    const SHORT: [&str; 11] = [
        "apply_tray_preference", // tepsi simgesi ana iş parçacığında kurulur
        "begin_guided_scan",
        "cancel_disk_map_scan",
        "cancel_scan",
        "cancel_security",
        "get_battery",
        "get_system_info",
        "open_in_finder",
        "open_system_settings",
        "scan_progress",
        "stop_guided_scan",
    ];
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tauri_commands")];
    let mut sources = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                sources.push(path);
            }
        }
    }
    let (mut all, mut on_main_thread) = (Vec::new(), Vec::new());
    for path in sources {
        let source = std::fs::read_to_string(path).unwrap();
        for command in source.split("\n#[tauri::command").skip(1) {
            let (attribute, rest) = command.split_once(']').unwrap();
            let (before_name, rest) = rest.split_once("fn ").unwrap();
            let name = rest.split_once('(').unwrap().0.to_owned();
            if !attribute.contains("async") && !before_name.contains("async ") {
                on_main_thread.push(name.clone());
            }
            all.push(name);
        }
    }
    on_main_thread.sort();
    assert_eq!(on_main_thread, SHORT);

    // Koruma gerçekten her komutu görüyor: `main.rs`te kayıtlı olanların tamamı.
    let mut registered: Vec<&str> = include_str!("../src/main.rs")
        .lines()
        .filter_map(|line| line.trim().strip_prefix("tauri_commands::"))
        .filter_map(|line| line.strip_suffix(','))
        .filter(|path| !path.contains('('))
        .filter_map(|path| path.rsplit("::").next())
        .collect();
    registered.sort_unstable();
    all.sort();
    assert_eq!(all, registered);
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
