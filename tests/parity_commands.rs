use std::{
    fs::File,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[allow(dead_code)]
#[path = "../src/cleanup.rs"]
mod cleanup;
#[allow(dead_code)]
#[path = "../src/eraser.rs"]
mod eraser;
#[allow(dead_code)]
#[path = "../src/helper_protocol.rs"]
mod helper_protocol;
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
#[path = "../src/startup.rs"]
mod startup;
#[allow(dead_code)]
#[path = "support/mod.rs"]
mod support;
#[allow(dead_code)]
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[allow(dead_code)]
#[path = "../src/tauri_commands/mod.rs"]
mod tauri_commands;
#[allow(dead_code)]
#[path = "../src/theme.rs"]
mod theme;

use tauri_commands::{
    apps as apps_cmd, browser as browser_cmd, folders as folders_cmd, prefs as prefs_cmd,
    quick as quick_cmd, system as system_cmd,
};

fn canonical(guard: &tempfile::TempDir) -> PathBuf {
    guard.path().canonicalize().unwrap()
}

fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, bytes).unwrap();
}

fn make_trash(home: &Path) {
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
}

#[test]
fn scan_browser_reports_dto_entries() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    write(
        &home.join("Library/Application Support/Google/Chrome/Default/History"),
        &[7u8; 1024],
    );
    write(
        &home.join("Library/Application Support/Google/Chrome/Default/Cache/Cache_Data/data_1"),
        &[7u8; 4096],
    );

    let result = browser_cmd::scan_browser_at(&home).unwrap();
    assert_eq!(result.entries.len(), 2);
    let history = result
        .entries
        .iter()
        .find(|entry| entry.category == "History")
        .expect("history entry");
    assert_eq!(history.browser, "Chrome");
    assert_eq!(history.profile, "Default");
    assert_eq!(history.size_bytes, 1024);
    assert!(!history.locked_hint);
}

#[test]
fn clean_browser_moves_selected_files_to_trash() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let history_path = "Library/Application Support/Google/Chrome/Default/History";
    write(&home.join(history_path), &[7u8; 512]);
    make_trash(&home);

    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    let selection = scan
        .entries
        .iter()
        .map(|entry| browser_cmd::BrowserSelectionDto {
            browser: entry.browser.clone(),
            profile: entry.profile.clone(),
            category: entry.category.clone(),
            path: entry.path.clone(),
        })
        .collect::<Vec<_>>();
    let report = browser_cmd::clean_browser_at(&home, &selection).unwrap();
    assert_eq!(report.moved_count, 1);
    assert!(!home.join(history_path).exists());
    assert!(std::fs::read_dir(home.join(".Trash")).unwrap().count() >= 1);
}

#[test]
fn scan_duplicates_returns_group_dtos() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    // Preferences default a 1 MB minimum; use files above it.
    write(&home.join("a.png"), &[1_u8; 1_100_000]);
    write(&home.join("b.png"), &[1_u8; 1_100_000]);

    let result = folders_cmd::scan_duplicates_at(&home, &home).unwrap();
    assert_eq!(result.groups.len(), 1);
    let group = &result.groups[0];
    assert_eq!(group.files.len(), 2);
    assert!(group.files.iter().all(|file| file.kind == "Image"));
    assert!(group.files.iter().all(|file| file.size_bytes == 1_100_000));
}

#[test]
fn duplicate_scan_keeps_oldest_copy_and_reports_folder() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let bytes = vec![7u8; 1_100_000];
    // Alfabetik ilk dosya YENİ olan: eski davranış (index 0) yanlış dosyayı saklardı.
    write(&home.join("Downloads/a/new.bin"), &bytes);
    write(&home.join("Downloads/b/old.bin"), &bytes);
    age_file_days(&home.join("Downloads/b/old.bin"), 1);

    let scan = folders_cmd::scan_duplicates_at(&home, &home.join("Downloads")).unwrap();
    let group = &scan.groups[0];
    let keep = group.keep.expect("tutulacak kopya seçilmeli");
    assert!(group.files[keep].path.ends_with("b/old.bin"));
    assert_eq!(group.files[keep].display_folder, "~/Downloads/b");
}

#[test]
fn clean_duplicates_moves_selected_copies_with_keeper() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    write(&home.join("keep.txt"), &[9_u8; 1_100_000]);
    write(&home.join("drop.txt"), &[9_u8; 1_100_000]);
    make_trash(&home);

    let scan = folders_cmd::scan_duplicates_at(&home, &home).unwrap();
    let keep_index = scan.groups[0]
        .files
        .iter()
        .position(|file| file.path.ends_with("keep.txt"))
        .unwrap();
    let remove_index = 1 - keep_index;
    let selection = vec![folders_cmd::DuplicateCleanSelection {
        group_index: 0,
        keep_index,
        remove_indexes: vec![remove_index],
    }];
    let report = folders_cmd::clean_duplicates_at(&home, &home, scan.state_id, &selection).unwrap();
    assert_eq!(report.moved_count, 1);
    assert!(home.join("keep.txt").exists());
    assert!(!home.join("drop.txt").exists());
}

#[test]
fn clean_duplicates_permission_denied_keeps_scan_state() {
    use std::os::unix::fs::PermissionsExt;
    if unsafe { libc::geteuid() } == 0 {
        return; // root chmod 000'i aşar
    }
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let downloads = home.join("Downloads");
    write(&downloads.join("a.bin"), &[7_u8; 1_100_000]);
    write(&downloads.join("b.bin"), &[7_u8; 1_100_000]);
    make_trash(&home);

    let scan = folders_cmd::scan_duplicates_at(&home, &downloads).unwrap();
    let selection = vec![folders_cmd::DuplicateCleanSelection {
        group_index: 0,
        keep_index: 0,
        remove_indexes: vec![1],
    }];

    let trash = home.join(".Trash");
    std::fs::set_permissions(&trash, std::fs::Permissions::from_mode(0o000)).unwrap();
    let denied = folders_cmd::clean_duplicates_at(&home, &downloads, scan.state_id, &selection);
    std::fs::set_permissions(&trash, std::fs::Permissions::from_mode(0o755)).unwrap();
    let error = denied.unwrap_err();
    assert!(
        error.to_string().contains("Çöp Sepeti'ne yazılamıyor"),
        "{error}"
    );

    // Aynı state_id hâlâ geçerli olmalı: izin hatası tarama durumunu tüketmedi.
    let report =
        folders_cmd::clean_duplicates_at(&home, &downloads, scan.state_id, &selection).unwrap();
    assert_eq!(report.moved_count, 1);
}

/// Kullanıcı hatası: Tam Disk Erişimi yokken (TCC `~/.Trash` okumayı engeller)
/// Çift Dosyalar taşıması çalışmalı. `0o300` = yazılabilir, okunamaz.
#[test]
fn clean_duplicates_works_when_trash_is_unreadable() {
    use std::os::unix::fs::PermissionsExt;
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let downloads = home.join("Downloads");
    write(&downloads.join("a.bin"), &[7_u8; 1_100_000]);
    write(&downloads.join("b.bin"), &[7_u8; 1_100_000]);
    make_trash(&home);
    let scan = folders_cmd::scan_duplicates_at(&home, &downloads).unwrap();
    let selection = vec![folders_cmd::DuplicateCleanSelection {
        group_index: 0,
        keep_index: 0,
        remove_indexes: vec![1],
    }];

    let trash = home.join(".Trash");
    std::fs::set_permissions(&trash, std::fs::Permissions::from_mode(0o300)).unwrap();
    let result = folders_cmd::clean_duplicates_at(&home, &downloads, scan.state_id, &selection);
    std::fs::set_permissions(&trash, std::fs::Permissions::from_mode(0o755)).unwrap();
    let report = result.unwrap();
    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert_eq!(std::fs::read_dir(&trash).unwrap().count(), 1);
}

#[test]
fn scan_photos_reports_similarity_and_flags() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let downloads = home.join("Downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    let image = descending_gradient(128);
    image
        .save_with_format(downloads.join("a.png"), image::ImageFormat::Png)
        .unwrap();
    image
        .save_with_format(downloads.join("a-kopya.png"), image::ImageFormat::Png)
        .unwrap();
    let dark =
        image::DynamicImage::ImageLuma8(image::ImageBuffer::from_pixel(64, 64, image::Luma([10])));
    dark.save_with_format(downloads.join("karanlik.png"), image::ImageFormat::Png)
        .unwrap();

    let result = folders_cmd::scan_photos_at(&home, &home).unwrap();
    assert_eq!(result.photos.len(), 3);
    assert!(
        result.similar_groups.iter().any(|group| group.len() == 2),
        "photos: {:?} groups: {:?}",
        result
            .photos
            .iter()
            .map(|photo| photo.path.clone())
            .collect::<Vec<_>>(),
        result.similar_groups
    );
    let dark_photo = result
        .photos
        .iter()
        .find(|photo| photo.path.ends_with("karanlik.png"))
        .unwrap();
    assert!(dark_photo.dark);
    assert!(dark_photo.width == 64);
}

#[test]
fn clean_photos_moves_selected_indexes() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let downloads = home.join("Downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    let image = checkerboard(64);
    image
        .save_with_format(downloads.join("a.png"), image::ImageFormat::Png)
        .unwrap();
    image
        .save_with_format(downloads.join("b.png"), image::ImageFormat::Png)
        .unwrap();
    make_trash(&home);

    let scan = folders_cmd::scan_photos_at(&home, &home).unwrap();
    let report = folders_cmd::clean_photos_at(&home, &home, scan.state_id, &[0]).unwrap();
    assert_eq!(report.moved_count, 1);
    // walk order is filesystem-defined; exactly one of the two must remain.
    let a = home.join("Downloads/a.png").exists();
    let b = home.join("Downloads/b.png").exists();
    assert!(a ^ b, "a={a} b={b}");
}

#[test]
fn clean_photos_rejects_out_of_range_selection_index() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let downloads = home.join("Downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    let image = checkerboard(64);
    image
        .save_with_format(downloads.join("a.png"), image::ImageFormat::Png)
        .unwrap();
    image
        .save_with_format(downloads.join("b.png"), image::ImageFormat::Png)
        .unwrap();
    make_trash(&home);

    let scan = folders_cmd::scan_photos_at(&home, &home).unwrap();
    let error = folders_cmd::clean_photos_at(&home, &home, scan.state_id, &[0, 99])
        .expect_err("aralık dışı indeks tanımlı hata döndürmeli");
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    // Hatalı seçim hiçbir dosyayı taşımamalı.
    assert!(home.join("Downloads/a.png").exists());
    assert!(home.join("Downloads/b.png").exists());
    assert_eq!(std::fs::read_dir(home.join(".Trash")).unwrap().count(), 0);
}

#[test]
fn clean_report_surfaces_statistics_recording_failure() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    write(&home.join("keep.txt"), &[9_u8; 1_100_000]);
    write(&home.join("drop.txt"), &[9_u8; 1_100_000]);
    make_trash(&home);
    // İstatistik deposu açılamasın: `Library` bir dosya olarak çakışıyor.
    write(&home.join("Library"), b"dosya");

    let scan = folders_cmd::scan_duplicates_at(&home, &home).unwrap();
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
    let report = folders_cmd::clean_duplicates_at(&home, &home, scan.state_id, &selection).unwrap();
    // Taşıma davranışı değişmez; yalnızca kayıp görünür olur.
    assert_eq!(report.moved_count, 1);
    assert!(!home.join("drop.txt").exists());
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("İstatistik kaydı yapılamadı")),
        "kayıt hatası notes içinde görünmeli (dosya hatası değildir): {:?} / {:?}",
        report.notes,
        report.issues
    );
    assert!(
        report
            .issues
            .iter()
            .all(|issue| !issue.contains("İstatistik kaydı yapılamadı")),
        "kayıt hatası dosya sorunu olarak sayılmamalı: {:?}",
        report.issues
    );
}

#[test]
fn scan_apps_lists_bundles() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let apps = home.join("Applications");
    let bundle = apps.join("Demo.app/Contents/MacOS");
    write(&bundle.join("Demo"), &[1u8; 2048]);
    write(
        &apps.join("Demo.app/Contents/Info.plist"),
        b"<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleName</key><string>Demo</string></dict></plist>",
    );

    let roots = [apps_cmd::AppScanRoot {
        path: apps.clone(),
        source: "User",
    }];
    let result = apps_cmd::scan_apps_roots(&roots).unwrap();
    assert_eq!(result.apps.len(), 1);
    assert!(result.apps[0].path.ends_with("Demo.app"));
    assert!(result.apps[0].size_bytes >= 2048);
    assert_eq!(result.apps[0].source, "User");
}

/// Geçici dizinlerde sahte System/User kökleri kurar; kaynak etiketlerini ve
/// aynı adlı paketin iki kökte de listelenmesini doğrular.
fn make_app_bundle(root: &Path, name: &str) {
    write(
        &root.join(format!("{name}.app/Contents/MacOS/{name}")),
        &[1u8; 2048],
    );
    write(
        &root.join(format!("{name}.app/Contents/Info.plist")),
        b"<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleName</key><string>Demo</string></dict></plist>",
    );
}

#[test]
fn scan_apps_labels_system_and_user_roots_and_keeps_same_named_bundles() {
    let guard = tempfile::tempdir().unwrap();
    let base = canonical(&guard);
    let system = base.join("SystemApplications");
    let user = base.join("user-home/Applications");
    std::fs::create_dir_all(&system).unwrap();
    std::fs::create_dir_all(&user).unwrap();
    make_app_bundle(&system, "SistemAraci");
    make_app_bundle(&user, "KullaniciAraci");
    make_app_bundle(&system, "Ortak");
    make_app_bundle(&user, "Ortak");

    let roots = [
        apps_cmd::AppScanRoot {
            path: system.clone(),
            source: "System",
        },
        apps_cmd::AppScanRoot {
            path: user.clone(),
            source: "User",
        },
    ];
    let result = apps_cmd::scan_apps_roots(&roots).unwrap();
    assert_eq!(result.apps.len(), 4, "{:?}", result.apps);

    let system_app = result
        .apps
        .iter()
        .find(|app| app.name == "SistemAraci")
        .unwrap();
    assert_eq!(system_app.source, "System");
    assert!(system_app.path.starts_with(system.to_str().unwrap()));
    let user_app = result
        .apps
        .iter()
        .find(|app| app.name == "KullaniciAraci")
        .unwrap();
    assert_eq!(user_app.source, "User");
    assert!(user_app.path.starts_with(user.to_str().unwrap()));

    let ortak: Vec<_> = result
        .apps
        .iter()
        .filter(|app| app.name == "Ortak")
        .collect();
    assert_eq!(ortak.len(), 2, "aynı .app iki kökte de listelenmeli");
    assert!(ortak.iter().any(|app| app.source == "System"));
    assert!(ortak.iter().any(|app| app.source == "User"));
    assert_ne!(ortak[0].path, ortak[1].path, "yollar kök bazında ayrışmalı");
}

#[test]
fn scan_apps_skips_missing_root_and_errors_when_all_roots_missing() {
    let guard = tempfile::tempdir().unwrap();
    let base = canonical(&guard);
    let user = base.join("user-home/Applications");
    std::fs::create_dir_all(&user).unwrap();
    make_app_bundle(&user, "KullaniciAraci");

    // Sistem kökü yok: sessizce atlanır, kullanıcı kökü taranır.
    let roots = [
        apps_cmd::AppScanRoot {
            path: base.join("yok/SystemApplications"),
            source: "System",
        },
        apps_cmd::AppScanRoot {
            path: user.clone(),
            source: "User",
        },
    ];
    let result = apps_cmd::scan_apps_roots(&roots).unwrap();
    assert_eq!(result.apps.len(), 1, "{:?}", result.apps);
    assert_eq!(result.apps[0].source, "User");

    // İki kök de yoksa mevcut hata dönmeli.
    let missing = [
        apps_cmd::AppScanRoot {
            path: base.join("yok/SystemApplications"),
            source: "System",
        },
        apps_cmd::AppScanRoot {
            path: base.join("yok/UserApplications"),
            source: "User",
        },
    ];
    let error =
        apps_cmd::scan_apps_roots(&missing).expect_err("tüm kökler eksikse hata beklenirdi");
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn uninstall_apps_reports_statistics_recording_failure() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    make_trash(&home);
    let apps_dir = home.join("Applications");
    make_app_bundle(&apps_dir, "Demo");
    // Yalnız istatistik defteri bozuk; ayar ve hariç tutma listesi okunabilir.
    let store = persistence::LocalStore::for_home(&home).unwrap();
    store
        .save_preferences(&persistence::Preferences::default())
        .unwrap();
    let ledger = home.join("Library/Application Support/MacCare/statistics.toml");
    let corrupt = b"history = [";
    write(&ledger, corrupt);

    let bundle_path = apps_dir.join("Demo.app");
    let roots = [apps_cmd::AppScanRoot {
        path: apps_dir.clone(),
        source: "User",
    }];
    let report =
        apps_cmd::uninstall_apps_at(&home, &roots, &[bundle_path.to_string_lossy().into_owned()])
            .unwrap();
    // Kaldırma davranışı değişmez; yalnızca kayıp görünür olur.
    assert_eq!(
        (report.moved_count, report.failed_count),
        (1, 0),
        "{report:?}"
    );
    assert!(!bundle_path.exists(), "paket taşınmış olmalı");
    assert_eq!(std::fs::read_dir(home.join(".Trash")).unwrap().count(), 1);
    assert_eq!(std::fs::read(&ledger).unwrap(), corrupt);
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("İstatistik kaydı yapılamadı")
                && note.contains("statistics.toml")),
        "kayıt hatası notes içinde görünmeli (dosya hatası değildir): {:?} / {:?}",
        report.notes,
        report.issues
    );
    assert!(
        report
            .issues
            .iter()
            .all(|issue| !issue.contains("İstatistik kaydı yapılamadı")),
        "kayıt hatası dosya sorunu olarak sayılmamalı: {:?}",
        report.issues
    );
}

#[test]
fn uninstall_apps_rejects_unreadable_exclusions_before_disposal_or_statistics() {
    for blocked_library in [true, false] {
        let guard = tempfile::tempdir().unwrap();
        let home = canonical(&guard);
        make_trash(&home);
        let apps_dir = home.join("Applications");
        make_app_bundle(&apps_dir, "Demo");
        let bundle_path = apps_dir.join("Demo.app");
        let marker = bundle_path.join("Contents/MacOS/Demo");
        let ledger = home.join("Library/Application Support/MacCare/statistics.toml");
        let preferences = ledger.with_file_name("preferences.toml");
        if blocked_library {
            write(&home.join("Library"), b"dosya");
        } else {
            // Defter yazılabilir olsa bile okunamayan tercihler hiçbir kayda izin vermez.
            write(&preferences, b"excluded_paths = [");
        }

        let roots = [apps_cmd::AppScanRoot {
            path: apps_dir,
            source: "User",
        }];
        let err = apps_cmd::uninstall_apps_at(
            &home,
            &roots,
            &[bundle_path.to_string_lossy().into_owned()],
        )
        .expect_err("hariç tutma listesi okunamadan kaldırma yapılamaz");
        assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(
            err.to_string().contains("Hariç tutma listesi okunamadı"),
            "{err}"
        );
        assert_eq!(std::fs::read(marker).unwrap(), [1u8; 2048]);
        assert_eq!(std::fs::read_dir(home.join(".Trash")).unwrap().count(), 0);
        if blocked_library {
            assert_eq!(std::fs::read(home.join("Library")).unwrap(), b"dosya");
        } else {
            assert_eq!(std::fs::read(preferences).unwrap(), b"excluded_paths = [");
            assert_eq!(
                std::fs::symlink_metadata(ledger).unwrap_err().kind(),
                std::io::ErrorKind::NotFound
            );
        }
    }
}

fn age_file_days(path: &Path, days: u64) {
    let modified = std::time::SystemTime::now() - std::time::Duration::from_secs(days * 86_400);
    std::fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
}

/// `LAST_SCAN` süreç geneli olduğundan hızlı tarama kullanan testler sıralanır.
fn quick_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Bağımlılıksız minimal `block_on` (tests/e2e_adversarial.rs deseni).
fn block_on<F: std::future::Future>(future: F) -> F::Output {
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            std::task::Poll::Ready(output) => return output,
            std::task::Poll::Pending => std::thread::sleep(std::time::Duration::from_millis(1)),
        }
    }
}

#[test]
fn quick_clean_consumes_scan_state() {
    let _serial = quick_lock();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    make_trash(&home);
    let file = home.join("Library/Caches/com.ornek.app/old.bin");
    support::own_cache_of(&file);
    write(&file, b"cache");
    age_file_days(&file, 30);

    quick_cmd::start_quick_scan_at(&home).unwrap();
    let first = block_on(quick_cmd::perform_quick_clean(
        vec!["Caches".into()],
        None,
        None,
        None,
    ))
    .unwrap();
    assert_eq!(first.moved_count, 1);
    let second = block_on(quick_cmd::perform_quick_clean(
        vec!["Caches".into()],
        None,
        None,
        None,
    ));
    assert!(
        second.unwrap_err().contains("Önce tarama"),
        "ikinci temizlik eski adayları denememeli"
    );
}

#[test]
fn quick_clean_keeps_unselected_categories() {
    let _serial = quick_lock();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    make_trash(&home);
    for rel in [
        "Library/Caches/com.ornek.app/old.bin",
        "Library/Logs/app/old.log",
    ] {
        let file = home.join(rel);
        support::own_cache_of(&file);
        write(&file, b"x");
        age_file_days(&file, 30);
    }

    quick_cmd::start_quick_scan_at(&home).unwrap();
    let caches = block_on(quick_cmd::perform_quick_clean(
        vec!["Caches".into()],
        None,
        None,
        None,
    ))
    .unwrap();
    assert_eq!(caches.moved_count, 1);
    let logs = block_on(quick_cmd::perform_quick_clean(
        vec!["Logs".into()],
        None,
        None,
        None,
    ))
    .unwrap();
    assert_eq!(logs.moved_count, 1, "seçilmeyen kategori korunmalı");
    let again = block_on(quick_cmd::perform_quick_clean(
        vec!["Caches".into()],
        None,
        None,
        None,
    ));
    assert!(again.unwrap_err().contains("Önce tarama"));
}

#[test]
fn quick_clean_permission_error_keeps_scan() {
    let _serial = quick_lock();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let file = home.join("Library/Caches/com.ornek.app/old.bin");
    support::own_cache_of(&file);
    write(&file, b"x");
    age_file_days(&file, 30);

    quick_cmd::start_quick_scan_at(&home).unwrap();
    // .Trash yok: ön kontrol başarısız olur ve tarama durumu korunur.
    assert!(
        block_on(quick_cmd::perform_quick_clean(
            vec!["Caches".into()],
            None,
            None,
            None
        ))
        .is_err()
    );
    make_trash(&home);
    let retry = block_on(quick_cmd::perform_quick_clean(
        vec!["Caches".into()],
        None,
        None,
        None,
    ))
    .unwrap();
    assert_eq!(retry.moved_count, 1);
}

#[test]
fn quick_scan_age_threshold_follows_saved_preference() {
    let _serial = quick_lock();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let cache = home.join("Library/Caches/Demo/eski.bin");
    support::own_cache_of(&cache);
    write(&cache, &[2u8; 500]);
    age_file_days(&cache, 30);

    // Kayıtlı tercih yok: güvenli 7 gün varsayılanı — 30 günlük dosya sayılır.
    let result = quick_cmd::start_quick_scan_at(&home).unwrap();
    assert_eq!(result.total_items, 1, "{:?}", result.categories);

    // Tercih 90 güne çıkınca aynı dosya yaş eşiğinin altında kalır.
    let mut prefs = prefs_cmd::get_preferences_at(&home).unwrap();
    assert_eq!(
        prefs.quick_clean_age_days, 7,
        "varsayılan tercih 7 gün olmalı"
    );
    prefs.quick_clean_age_days = 90;
    prefs_cmd::save_preferences_at(&home, &prefs).unwrap();
    let result = quick_cmd::start_quick_scan_at(&home).unwrap();
    assert_eq!(result.total_items, 0, "{:?}", result.categories);
}

#[test]
fn scan_startup_lists_user_launch_agents() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    write(
        &home.join("Library/LaunchAgents/com.maccare.test.plist"),
        b"<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>Label</key><string>com.maccare.test</string></dict></plist>",
    );

    let result = system_cmd::scan_startup_at(&home, &Default::default());
    assert!(
        result
            .items
            .iter()
            .any(|item| item.path.contains("com.maccare.test.plist"))
    );
}

#[test]
fn scan_startup_fills_toggleable_and_enabled() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    write(
        &home.join("Library/LaunchAgents/com.maccare.toggle.plist"),
        b"<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>Label</key><string>com.maccare.toggle</string><key>RunAtLoad</key><true/></dict></plist>",
    );
    let disabled = std::iter::once("com.maccare.toggle".to_string()).collect();

    let result = system_cmd::scan_startup_at(&home, &disabled);
    let item = result
        .items
        .iter()
        .find(|item| item.label == "com.maccare.toggle")
        .expect("agent listelenmeli");
    assert!(item.toggleable && !item.enabled && item.run_at_load && !item.keep_alive);
}

#[test]
fn trash_size_command_reports_bytes() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    write(&home.join(".Trash/x.bin"), &[3u8; 333]);
    let result = system_cmd::trash_size_at(&home).unwrap();
    assert_eq!(result.bytes, 333);
}

#[test]
fn open_in_finder_fails_for_missing_paths() {
    assert!(!system_cmd::open_in_finder_at("/yok/boyle/bir/yer").ok);
}

#[test]
fn preferences_round_trip_through_store() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let mut prefs = prefs_cmd::get_preferences_at(&home).unwrap();
    prefs.duplicate_minimum_bytes = 5 * 1024 * 1024;
    prefs.protected_cookie_domains = vec!["ornek.com".to_string()];
    prefs_cmd::save_preferences_at(&home, &prefs).unwrap();

    let reloaded = prefs_cmd::get_preferences_at(&home).unwrap();
    assert_eq!(reloaded.duplicate_minimum_bytes, 5 * 1024 * 1024);
    assert_eq!(
        reloaded.protected_cookie_domains,
        vec!["ornek.com".to_string()]
    );
}

fn checkerboard(size: u32) -> image::DynamicImage {
    image::DynamicImage::ImageLuma8(image::ImageBuffer::from_fn(size, size, |x, y| {
        image::Luma([if ((x / 8) + (y / 8)) % 2 == 0 {
            230
        } else {
            20
        }])
    }))
}

/// Strong left-to-right descent: every dHash comparison bit is set, so it can
/// never collide with a flat (all-zero) dark image.
fn descending_gradient(size: u32) -> image::DynamicImage {
    image::DynamicImage::ImageLuma8(image::ImageBuffer::from_fn(size, size, |x, _| {
        image::Luma([(255 - (x * 255 / size.max(1))) as u8])
    }))
}

#[test]
fn battery_and_system_info_dtos_never_panic() {
    // Null-safety smoke: parse failures must degrade to None, not panic.
    let battery = system_cmd::battery_dto(system_metrics::read_battery());
    let _ = battery.level_percent;
    let info = system_cmd::system_info_dto(system_metrics::read_system_info());
    let _ = info.model;
    let _ = File::open("/dev/null");
    let _ = SystemTime::now();
}
