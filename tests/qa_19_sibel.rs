//! QA 19 (Sibel): uygulama listesi/kaldırma, kalıntı kuralları, başlangıç öğeleri
//! ve tarayıcı temizliği. Her senaryo `tempfile::tempdir()` içindeki sahte evde
//! çalışır; sahte `Launchctl`; gerçek launchctl, uygulama, Çöp ya da HOME yok.
//! `system::scan_startup_at` yalnız `/Library` ve `/System/Library` LaunchAgents/
//! LaunchDaemons klasörlerini SALT OKUNUR listeler (sonuçlar asla yazdırılmaz).
#![allow(dead_code)]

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

use std::{
    collections::HashSet,
    os::{unix::fs::PermissionsExt, unix::fs::symlink},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use model::DisposalMode;
use tauri_commands::{
    apps as apps_cmd, browser as browser_cmd, prefs as prefs_cmd, quick as quick_cmd,
    system as system_cmd,
};

/// `LEFTOVERS` ve tarayıcı `CACHE` küresel tek yuvadır; testler sıralanır.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn fake_home() -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    (guard, home)
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn filled(path: &Path, len: usize) {
    write(path, &vec![7u8; len]);
}

/// Dosyanın (ya da klasörün) değişiklik zamanını `days` gün geriye alır.
fn age(path: &Path, days: u64) {
    let file = std::fs::File::open(path).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(days * 86_400))
        .unwrap();
}

fn plist_xml(bundle_id: &str, name: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{bundle_id}</string>
<key>CFBundleName</key><string>{name}</string>
</dict></plist>"#
    )
}

/// Sahte `.app`: Info.plist + `payload` baytlık yürütülebilir. Info.plist uzunluğunu döner.
fn make_app(app: &Path, bundle_id: &str, name: &str, payload: usize) -> usize {
    let xml = plist_xml(bundle_id, name);
    write(&app.join("Contents/Info.plist"), xml.as_bytes());
    filled(&app.join("Contents/MacOS/bin"), payload);
    xml.len()
}

fn roots(home: &Path) -> Vec<apps_cmd::AppScanRoot> {
    vec![
        apps_cmd::AppScanRoot {
            path: home.join("Applications"),
            source: "User",
        },
        apps_cmd::AppScanRoot {
            path: home.join("SharedApps"),
            source: "Shared",
        },
    ]
}

fn trash_names(home: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(home.join(".Trash"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn leftover_scan(home: &Path, app: &Path) -> apps_cmd::LeftoverScanDto {
    apps_cmd::scan_app_leftovers_at(home, &roots(home), &app.display().to_string()).unwrap()
}

fn sorted_paths(scan: &apps_cmd::LeftoverScanDto) -> Vec<String> {
    let mut paths: Vec<String> = scan.items.iter().map(|item| item.path.clone()).collect();
    paths.sort();
    paths
}

// ---------------------------------------------------------------------------
// S1 — uygulama listesi
// ---------------------------------------------------------------------------

#[test]
fn s01_app_inventory_names_sizes_and_flags() {
    let _s = serial();
    let (_g, home) = fake_home();
    let apps = home.join("Applications");
    let shared = home.join("SharedApps");

    let plist_len = make_app(&apps.join("Alpha.app"), "com.vendor.alpha", "Alpha", 1000);
    filled(&apps.join("Alpha.app/Contents/Resources/x.bin"), 500);
    filled(&apps.join("Alpha.app/Contents/Frameworks/A/f"), 10);
    symlink("A", apps.join("Alpha.app/Contents/Frameworks/Current")).unwrap();
    filled(&apps.join("Çalışma Alanı.app/Contents/MacOS/x"), 100);
    filled(&apps.join("Foo.bar.app/Contents/x"), 7);
    write(
        &apps.join("BadPlist.app/Contents/Info.plist"),
        b"not a plist at all!!",
    );
    filled(&apps.join("Outer.app/Contents/MacOS/out"), 40);
    filled(
        &apps.join("Outer.app/Contents/Helpers/Inner.app/Contents/MacOS/in"),
        30,
    );
    write(&apps.join("Broken.app"), b"i am a file");
    symlink(apps.join("Alpha.app"), apps.join("Link.app")).unwrap();
    std::fs::create_dir_all(apps.join("notes")).unwrap();
    write(&apps.join("readme.txt"), b"x");
    filled(&shared.join("Alpha.app/Contents/x"), 5);

    let scan = apps_cmd::scan_apps_roots(&roots(&home)).unwrap();
    let mut names: Vec<(String, String)> = scan
        .apps
        .iter()
        .map(|app| (app.name.clone(), app.source.clone()))
        .collect();
    names.sort();
    eprintln!("[s01] listelenen: {names:?}");
    eprintln!("[s01] sorunlar: {:?}", scan.issues);
    assert_eq!(
        names,
        vec![
            ("Alpha".into(), "Shared".into()),
            ("Alpha".into(), "User".into()),
            ("BadPlist".into(), "User".into()),
            ("Foo.bar".into(), "User".into()),
            ("Outer".into(), "User".into()),
            ("Çalışma Alanı".into(), "User".into()),
        ],
        "yalnız doğrudan .app dizinleri; iç içe Inner.app, dosya/symlink/.txt listelenmez"
    );
    let by = |name: &str, source: &str| {
        scan.apps
            .iter()
            .find(|app| app.name == name && app.source == source)
            .unwrap()
    };
    let alpha = by("Alpha", "User");
    assert_eq!(alpha.size_bytes, plist_len as u64 + 1000 + 500 + 10);
    assert!(
        !alpha.complete,
        "paket içi sembolik bağlantı boyutu eksik bırakır; complete=false"
    );
    assert!(alpha.path.ends_with("/Applications/Alpha.app"));
    assert_eq!(by("Alpha", "Shared").size_bytes, 5);
    assert!(
        by("Alpha", "Shared")
            .path
            .ends_with("/SharedApps/Alpha.app")
    );
    assert_eq!(by("BadPlist", "User").size_bytes, 20);
    assert!(by("BadPlist", "User").complete, "plist hiç okunmaz");
    assert_eq!(by("Foo.bar", "User").size_bytes, 7);
    assert_eq!(
        by("Outer", "User").size_bytes,
        70,
        "iç paket dış paketin boyutuna dahil, ayrı satır değil"
    );
    assert_eq!(by("Çalışma Alanı", "User").size_bytes, 100);
    assert_eq!(scan.issues.len(), 2, "{:?}", scan.issues);
    assert!(scan.issues.iter().any(|i| i.starts_with("Broken.app")));
    assert!(scan.issues.iter().any(|i| i.starts_with("Link.app")));
}

/// P19-B12: Uygulamalar ekranı tarama sorunlarını gösterir; metin Türkçe olmalı (ham İngilizce
/// sabit kullanıcıya gitmez).
#[test]
fn s01_app_scan_issues_reach_the_screen_in_turkish() {
    let _s = serial();
    let (_g, home) = fake_home();
    let apps = home.join("Applications");
    write(&apps.join("Broken.app"), b"i am a file");
    let scan = apps_cmd::scan_apps_at(
        &home,
        &roots(&home),
        &std::sync::atomic::AtomicBool::new(false),
        |_| {},
    )
    .unwrap();
    assert_eq!(scan.issues.len(), 1, "{:?}", scan.issues);
    assert!(
        scan.issues[0].starts_with("Broken.app"),
        "{:?}",
        scan.issues
    );
    assert!(
        !scan.issues[0].contains("same-device"),
        "ham İngilizce sabit: {:?}",
        scan.issues
    );
}

#[test]
fn s01_missing_roots() {
    let _s = serial();
    let (_g, home) = fake_home();
    let error = apps_cmd::scan_apps_roots(&roots(&home)).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    eprintln!("[s01b] iki kök de yok: {error}");

    std::fs::create_dir_all(home.join("Applications")).unwrap();
    let scan = apps_cmd::scan_apps_roots(&roots(&home)).unwrap();
    assert!(scan.apps.is_empty() && scan.issues.is_empty());
}

// ---------------------------------------------------------------------------
// S2 — uygulama kaldırma
// ---------------------------------------------------------------------------

#[test]
fn s02_uninstall_to_trash_moves_only_the_selected_bundle() {
    let _s = serial();
    let (_g, home) = fake_home();
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let apps = home.join("Applications");
    make_app(&apps.join("Alpha.app"), "com.vendor.alpha", "Alpha", 1000);
    make_app(&apps.join("Beta.app"), "com.vendor.beta", "Beta", 2000);
    let scan = apps_cmd::scan_apps_roots(&roots(&home)).unwrap();
    let alpha = scan.apps.iter().find(|a| a.name == "Alpha").unwrap();

    let report = apps_cmd::uninstall_apps_with_mode(
        &home,
        &roots(&home),
        std::slice::from_ref(&alpha.path),
        DisposalMode::Trash,
    )
    .unwrap();
    assert_eq!(
        (report.moved_count, report.failed_count),
        (1, 0),
        "{:?}",
        report.issues
    );
    assert_eq!(report.freed_bytes, alpha.size_bytes);
    assert!(!apps.join("Alpha.app").exists());
    assert!(apps.join("Beta.app/Contents/Info.plist").exists());
    let names = trash_names(&home);
    eprintln!("[s02a] Çöp: {names:?}");
    assert_eq!(names.len(), 1);
    assert!(names[0].starts_with("maccare-") && names[0].ends_with("-Alpha.app"));
    assert!(
        home.join(".Trash")
            .join(&names[0])
            .join("Contents/Info.plist")
            .exists(),
        "paket bütün olarak taşındı"
    );

    let stats = quick_cmd::get_statistics_at(&home).unwrap();
    assert_eq!(stats.task_count, 1);
    assert_eq!(stats.history[0].operation, "Uygulama Kaldırma");
    eprintln!(
        "[s02a] istatistik kaydı: {} / {}",
        stats.history[0].operation, stats.history[0].category
    );

    // Aynı seçimle ikinci çağrı: uygulama artık listede yok.
    let again = apps_cmd::uninstall_apps_with_mode(
        &home,
        &roots(&home),
        std::slice::from_ref(&alpha.path),
        DisposalMode::Trash,
    )
    .unwrap_err();
    eprintln!("[s02a] ikinci çağrı: {again}");
    assert_eq!(again.kind(), std::io::ErrorKind::InvalidInput);
}

#[test]
fn s02_bundle_batch_does_not_start_when_any_selection_is_protected() {
    let _s = serial();
    let (_g, home) = fake_home();
    let a = home.join("Applications/One.app");
    let b = home.join("Applications/Two.app");
    make_app(&a, "org.example.one", "One", 10);
    make_app(&b, "org.example.two", "Two", 10);
    std::fs::create_dir(home.join(".Trash")).unwrap();
    let sel = [a.display().to_string(), b.display().to_string()];
    for prefs in [
        r#"excluded_paths = ["~/Applications/Two.app/Contents/MacOS"]"#,
        r#"excluded_paths = ["~/Applications"]"#,
        "excluded_paths = [",
    ] {
        write(
            &home.join("Library/Application Support/MacCare/preferences.toml"),
            prefs.as_bytes(),
        );
        for mode in [
            DisposalMode::Trash,
            DisposalMode::Delete,
            DisposalMode::SecureDelete,
        ] {
            let err =
                apps_cmd::uninstall_apps_with_mode(&home, &roots(&home), &sel, mode).unwrap_err();
            assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
            assert!(
                a.join("Contents/Info.plist").is_file() && b.join("Contents/Info.plist").is_file()
            );
            assert!(trash_names(&home).is_empty());
        }
    }
}

#[test]
fn s02_selection_validation() {
    let _s = serial();
    let (_g, home) = fake_home();
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let apps = home.join("Applications");
    make_app(&apps.join("Alpha.app"), "com.vendor.alpha", "Alpha", 10);
    make_app(&apps.join("Beta.app"), "com.vendor.beta", "Beta", 10);
    let alpha = apps.join("Alpha.app").display().to_string();
    let go = |selection: &[String]| {
        apps_cmd::uninstall_apps_with_mode(&home, &roots(&home), selection, DisposalMode::Trash)
    };

    for bad in [
        vec![],
        vec![format!("{}/../Applications/Alpha.app", apps.display())],
        vec![format!("{alpha}/Contents/MacOS/bin")],
        vec![format!("{alpha}/")],
        vec!["Alpha.app".to_owned()],
        vec![home.join("Other/Alpha.app").display().to_string()],
    ] {
        let error = go(&bad).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput, "{bad:?}");
    }
    assert!(apps.join("Alpha.app").exists() && apps.join("Beta.app").exists());

    // Geçerli + sahte yol: sahte yol raporda görünmeden düşer.
    let report = go(&[alpha.clone(), "/Applications/Nope.app".into()]).unwrap();
    eprintln!(
        "[s02b] geçerli+sahte: moved={} failed={} issues={:?}",
        report.moved_count, report.failed_count, report.issues
    );
    assert_eq!((report.moved_count, report.failed_count), (1, 0));
    assert!(report.issues.is_empty(), "sahte yol sessizce yok sayıldı");
}

#[test]
fn s02_apple_bundle_has_no_backend_refusal() {
    let _s = serial();
    let (_g, home) = fake_home();
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let apps = home.join("Applications");
    make_app(&apps.join("Safari.app"), "com.apple.Safari", "Safari", 100);
    write(&home.join("Library/Caches/com.apple.Safari/x"), b"1");
    let scan = apps_cmd::scan_apps_roots(&roots(&home)).unwrap();
    assert_eq!(scan.apps.len(), 1, "Apple paketi listede, işaretsiz");

    let leftovers = leftover_scan(&home, &apps.join("Safari.app"));
    assert!(
        leftovers.items.is_empty(),
        "Apple kalıntıları asla listelenmez"
    );

    let report = apps_cmd::uninstall_apps_with_mode(
        &home,
        &roots(&home),
        &[scan.apps[0].path.clone()],
        DisposalMode::Trash,
    )
    .unwrap();
    eprintln!(
        "[s02c] com.apple.Safari paketi: moved={} failed={}",
        report.moved_count, report.failed_count
    );
    assert_eq!(
        report.moved_count, 1,
        "arka uç com.apple.* paket kimliğini reddetmiyor (yalnız işletim sistemi korur)"
    );
}

#[test]
fn s02_partial_failure_is_reported_per_bundle() {
    let _s = serial();
    let (_g, home) = fake_home();
    let apps = home.join("Applications");
    make_app(&apps.join("Good.app"), "com.vendor.good", "Good", 10);
    make_app(&apps.join("Locked.app"), "com.vendor.locked", "Locked", 10);
    filled(&apps.join("Locked.app/Contents/Resources/ro/data"), 10);
    let ro = apps.join("Locked.app/Contents/Resources/ro");
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o500)).unwrap();
    let selection = vec![
        apps.join("Good.app").display().to_string(),
        apps.join("Locked.app").display().to_string(),
    ];

    let result =
        apps_cmd::uninstall_apps_with_mode(&home, &roots(&home), &selection, DisposalMode::Delete);
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o700)).unwrap();
    let report = result.unwrap();
    eprintln!(
        "[s02d] moved={} failed={} issues={:?}",
        report.moved_count, report.failed_count, report.issues
    );
    assert_eq!((report.moved_count, report.failed_count), (1, 1));
    assert!(!apps.join("Good.app").exists());
    assert!(
        apps.join("Locked.app/Contents/Resources/ro/data").exists()
            && apps.join("Locked.app/Contents/Info.plist").exists(),
        "reddedilen paket hiç dokunulmadan kalır"
    );
    assert!(report.issues[0].contains("hiçbir şey silinmedi"));
    assert_eq!(
        report.freed_bytes,
        10 + plist_xml("com.vendor.good", "Good").len() as u64
    );
}

#[test]
fn s02_trash_mode_requires_a_real_same_device_trash() {
    let _s = serial();
    let (_g, home) = fake_home();
    let apps = home.join("Applications");
    make_app(&apps.join("Alpha.app"), "com.vendor.alpha", "Alpha", 10);
    let selection = vec![apps.join("Alpha.app").display().to_string()];
    let go = |mode| apps_cmd::uninstall_apps_with_mode(&home, &roots(&home), &selection, mode);

    let error = go(DisposalMode::Trash).unwrap_err();
    eprintln!("[s02e] .Trash yok: kind={:?} msg={error}", error.kind());
    assert!(apps.join("Alpha.app").exists());

    let outside = tempfile::tempdir().unwrap();
    symlink(outside.path(), home.join(".Trash")).unwrap();
    let error = go(DisposalMode::Trash).unwrap_err();
    eprintln!("[s02e] .Trash symlink: kind={:?} msg={error}", error.kind());
    assert!(apps.join("Alpha.app").exists());
    assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
    std::fs::remove_file(home.join(".Trash")).unwrap();

    // Kalıcı biçim Çöp'e hiç bakmaz.
    let report = go(DisposalMode::Delete).unwrap();
    assert_eq!(report.moved_count, 1);
    assert!(!apps.join("Alpha.app").exists());
    assert!(
        !home.join(".Trash").exists(),
        "kalıcı biçim .Trash oluşturmaz"
    );
}

// ---------------------------------------------------------------------------
// S3 — kalıntı kural matrisi
// ---------------------------------------------------------------------------

fn mk(home: &Path, relative: &str) {
    filled(&home.join(relative), 3);
}

#[test]
fn s03_rule_matrix() {
    let _s = serial();
    let (_g, home) = fake_home();
    let app = home.join("Applications/Widget Pro.app");
    make_app(&app, "com.acme.Widget", "Widget Pro", 10);

    let positives: &[&str] = &[
        "Library/Application Support/com.acme.widget/db",
        "Library/Application Support/Widget Pro/db",
        "Library/Caches/com.acme.Widget/db",
        "Library/Preferences/com.acme.Widget.plist",
        "Library/Containers/com.acme.Widget/db",
        "Library/Group Containers/ABCDE12345.com.acme.Widget/db",
        "Library/Group Containers/group.com.acme.Widget/db",
        "Library/Group Containers/com.acme.Widget/db",
        "Library/Application Scripts/com.acme.Widget/db",
        "Library/Saved Application State/com.acme.Widget.savedState/db",
        "Library/HTTPStorages/com.acme.Widget/db",
        "Library/WebKit/com.acme.Widget/db",
        "Library/Cookies/com.acme.Widget.binarycookies",
        "Library/Logs/Widget Pro/db",
        "Library/Logs/com.acme.Widget/db",
        "Library/LaunchAgents/com.acme.Widget.helper.plist",
        "Library/LaunchAgents/com.acme.Widget.plist",
    ];
    let negatives: &[&str] = &[
        "Library/Preferences/com.acme.Widget.beta.plist",
        "Library/Preferences/com.acme.WidgetPro.plist",
        "Library/Preferences/ByHost/com.acme.Widget.0123-ABCD.plist",
        "Library/Caches/com.acme.Widget2/db",
        "Library/Caches/com.acme.widget.helper/db",
        "Library/Caches/Widget Pro/db",
        "Library/Application Support/Widget/db",
        "Library/Application Support/Widget Pro Beta/db",
        "Library/Application Support/MobileSync/db",
        "Library/Containers/Widget Pro/db",
        "Library/Group Containers/ABCDE.com.acme.WidgetX/db",
        "Library/Group Containers/com.acme.Widget.shared/db",
        "Library/LaunchAgents/com.acme.WidgetX.plist",
        "Library/LaunchAgents/com.acme.Widget.helper.txt",
        "Library/HTTPStorages/com.acme.Widget.binarycookies",
        "Library/Application Support/com.apple.Widget/db",
    ];
    for relative in positives.iter().chain(negatives) {
        mk(&home, relative);
    }

    let scan = leftover_scan(&home, &app);
    let found = sorted_paths(&scan);
    for path in &found {
        eprintln!("[s03a] eşleşti: {path}");
    }
    let mut expected: Vec<String> = positives
        .iter()
        .map(|relative| {
            // Üst düzey girdi gösterilir: `Library/<konum>/<ad>`.
            let mut parts: Vec<&str> = relative.split('/').collect();
            parts.truncate(3);
            format!("~/{}", parts.join("/"))
        })
        .collect();
    expected.sort();
    expected.dedup();
    assert_eq!(found, expected);
    assert!(scan.issues.is_empty(), "{:?}", scan.issues);
}

// Use the spelling returned for the actual fixture inode, not the normalization used to create it.
fn fixture_display_path(home: &Path, rel: &str) -> String {
    use std::os::unix::fs::MetadataExt;
    let target = home.join(rel);
    let parent = target.parent().unwrap();
    let ino = std::fs::metadata(&target).unwrap().ino();
    let name = std::fs::read_dir(parent)
        .unwrap()
        .map(Result::unwrap)
        .find(|e| e.metadata().unwrap().ino() == ino)
        .unwrap()
        .file_name();
    format!(
        "~/{}",
        parent.strip_prefix(home).unwrap().join(name).display()
    )
}

#[test]
fn s03_name_match_rules() {
    let _s = serial();
    // (CFBundleName, bundle id, Application Support klasörü, eşleşmeli mi)
    let cases: &[(&str, &str, &str, bool)] = &[
        ("Zed", "com.zed.app", "Zed", false), // 3 karakter: ad eşleşmesi yok
        ("Bear", "net.shinyfrog.bear", "Bear", true), // tam 4 karakter
        ("Bear ", "net.shinyfrog.bear", "Bear", false), // sondaki boşluk
        ("Mail", "com.vendor.mail", "Mail", false), // yasak liste
        ("Steam", "com.valvesoftware.steam", "Steam", false),
        ("Zoom", "us.zoom.xos", "Zoom", false),
        ("Notes", "com.vendor.notes", "Notes", false),
        ("Firefox", "org.mozilla.firefox", "Firefox", true), // profil klasörü de adla eşleşir
        ("Çalışma Alanı", "com.vendor.calisma", "çalışma alanı", true), // Unicode büyük/küçük harf
    ];
    for (name, id, folder, should_match) in cases {
        let (_g, home) = fake_home();
        let app = home.join(format!("Applications/{}.app", name.trim()));
        make_app(&app, id, name, 10);
        mk(&home, &format!("Library/Application Support/{folder}/data"));
        let scan = leftover_scan(&home, &app);
        let target = fixture_display_path(&home, &format!("Library/Application Support/{folder}"));
        let matched = scan.items.iter().any(|item| item.path == target);
        eprintln!("[s03b] {name:?} → {matched}");
        assert_eq!(matched, *should_match, "{name:?}");
    }
}

#[test]
fn s03_unicode_names_stay_exact_and_limited_to_name_locations() {
    let _s = serial();
    let (_g, home) = fake_home();
    let app = home.join("Applications/Fixture.app");
    make_app(&app, "org.example.fixture", "Çalışma Alanı", 10);
    // The first component uses decomposed cedilla; do not rewrite the actual OS name.
    let support = "Library/Application Support/c\u{327}alışma alanı";
    let logs = "Library/Logs/çalışma alanı";
    for rel in [
        support,
        logs,
        "Library/Caches/çalışma alanı",
        "Library/Logs/çalışma alanı beta",
        "Library/Logs/calısma alanı",
    ] {
        mk(&home, &format!("{rel}/data"));
    }
    let scan = leftover_scan(&home, &app);

    assert_eq!(
        sorted_paths(&scan),
        vec![
            fixture_display_path(&home, support),
            fixture_display_path(&home, logs)
        ]
    );
}

#[test]
fn s03_ambiguous_name_only_entries_are_not_offered() {
    let _s = serial();
    let (_g, home) = fake_home();
    let app = home.join("Applications/Fixture.app");
    make_app(&app, "org.example.fixture", "Çalışma Alanı", 10);
    let location = home.join("Library/Logs");
    std::fs::create_dir_all(&location).unwrap();
    std::fs::create_dir(location.join("Çalışma Alanı")).unwrap();
    match std::fs::create_dir(location.join("çalışma alanı")) {
        Ok(()) => assert!(leftover_scan(&home, &app).items.is_empty()),
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
            // A case-insensitive volume has one physical entry, not two.
            assert_eq!(leftover_scan(&home, &app).items.len(), 1);
        }
        Err(err) => panic!("{err}"),
    }
}

#[test]
fn s03_name_rule_does_not_normalize_identifiers_or_invalid_text() {
    let _s = serial();
    let (_g, home) = fake_home();
    let app = home.join("Applications/Fixture.app");
    // Human casing never makes an invalid identifier, or an OS byte string, matchable.
    make_app(&app, "org.example.Árbol", "Fixture", 10);
    mk(&home, "Library/Logs/Fixture/data");
    assert!(leftover_scan(&home, &app).items.is_empty());
    make_app(&app, "org.example.kit", "Bad\u{fffd}Name", 10);
    // Linux permits arbitrary bytes and distinct canonical spellings; macOS
    // filesystems may reject or rewrite these names before Rust enumerates them.
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::ffi::OsStringExt;
        let raw = std::ffi::OsString::from_vec(b"Bad\xffName".to_vec());
        std::fs::create_dir(home.join("Library/Logs").join(raw)).unwrap();
        mk(&home, "Library/Caches/org.example.Kit/data");
    }
    mk(&home, "Library/Caches/org.example.kít/data");
    assert!(leftover_scan(&home, &app).items.is_empty());
}

#[test]
fn s03_leftover_preview_honors_excluded_ancestors_descendants_and_bundle() {
    let _s = serial();
    let (_g, home) = fake_home();
    let app = home.join("Applications/Fixture.app");
    make_app(&app, "org.example.fixture", "Fixture", 10);
    for rel in [
        "Library/Logs/Fixture/keep",
        "Library/Preferences/org.example.fixture.plist",
        "Library/Caches/org.example.fixture/safe",
    ] {
        mk(&home, rel);
    }
    let prefs_file = home.join("Library/Application Support/MacCare/preferences.toml");
    write(
        &prefs_file,
        br#"excluded_paths = ["~/Library/Logs/Fixture/keep", "~/Library/Preferences"]"#,
    );
    assert_eq!(
        sorted_paths(&leftover_scan(&home, &app)),
        ["~/Library/Caches/org.example.fixture"]
    );
    // The protected app itself cannot be used to infer ownership of other data.
    write(
        &prefs_file,
        br#"excluded_paths = ["~/Applications/Fixture.app/Contents"]"#,
    );
    let preview = || apps_cmd::scan_app_leftovers_at(&home, &roots(&home), app.to_str().unwrap());
    assert_eq!(
        preview().unwrap_err().kind(),
        std::io::ErrorKind::PermissionDenied
    );
    write(&prefs_file, b"excluded_paths = [");
    assert_eq!(
        preview().unwrap_err().kind(),
        std::io::ErrorKind::PermissionDenied
    );
}

#[test]
fn s05_pending_leftover_batch_rechecks_current_protections_before_any_move() {
    let _s = serial();
    for changed in [
        r#"excluded_paths = ["~/Library/Logs/Fixture/keep"]"#,
        r#"excluded_paths = ["~/Applications/Fixture.app"]"#,
        "excluded_paths = [",
    ] {
        let (_g, home) = fake_home();
        std::fs::create_dir(home.join(".Trash")).unwrap();
        let app = home.join("Applications/Fixture.app");
        make_app(&app, "org.example.fixture", "Fixture", 10);
        let a = "Library/Caches/org.example.fixture/safe";
        let b = "Library/Logs/Fixture/keep";
        mk(&home, a);
        mk(&home, b);
        let scan = leftover_scan(&home, &app);
        assert_eq!(scan.items.len(), 2);
        let safe = scan
            .items
            .iter()
            .position(|item| item.path.contains("/Caches/"))
            .unwrap();
        std::fs::rename(&app, home.join("RemovedFixture.app")).unwrap();
        write(
            &home.join("Library/Application Support/MacCare/preferences.toml"),
            changed.as_bytes(),
        );
        let err = apps_cmd::clean_app_leftovers_with_mode(
            scan.state_id,
            &[safe, 1 - safe],
            Some(DisposalMode::Trash),
        )
        .unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(home.join(a).is_file() && home.join(b).is_file());
        assert_eq!(std::fs::read_dir(home.join(".Trash")).unwrap().count(), 0);
    }
}

// ---------------------------------------------------------------------------
// S4 — uygulama yerindeyken/kalkınca, bozuk kimlikler
// ---------------------------------------------------------------------------

#[test]
fn s04_present_then_gone() {
    let _s = serial();
    let (_g, home) = fake_home();
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let app = home.join("Applications/Widget.app");
    make_app(&app, "com.acme.Widget", "Widget", 10);
    mk(&home, "Library/Caches/com.acme.Widget/db");
    let scan = leftover_scan(&home, &app);
    assert_eq!(scan.items.len(), 1);

    let error =
        apps_cmd::clean_app_leftovers_with_mode(scan.state_id, &[0], Some(DisposalMode::Delete))
            .unwrap_err();
    assert!(error.to_string().contains("hâlâ yerinde"), "{error}");
    assert!(home.join("Library/Caches/com.acme.Widget/db").exists());
    // Ret durumu tüketmez: kaldırıldıktan sonra aynı durum kimliği çalışır.
    std::fs::rename(&app, home.join(".Trash/Widget.app")).unwrap();
    let report =
        apps_cmd::clean_app_leftovers_with_mode(scan.state_id, &[0], Some(DisposalMode::Delete))
            .unwrap();
    assert_eq!(report.moved_count, 1);
    assert!(!home.join("Library/Caches/com.acme.Widget").exists());
}

#[test]
fn s04_bad_or_hostile_identities() {
    let _s = serial();
    let (_g, home) = fake_home();
    let apps = home.join("Applications");
    let scan_err = |name: &str| {
        apps_cmd::scan_app_leftovers_at(
            &home,
            &roots(&home),
            &apps.join(name).display().to_string(),
        )
    };

    // Info.plist yok.
    std::fs::create_dir_all(apps.join("NoPlist.app/Contents")).unwrap();
    let error = scan_err("NoPlist.app").unwrap_err();
    eprintln!("[s04b] Info.plist yok: {error}");

    // CFBundleIdentifier yok / tamsayı.
    write(
        &apps.join("NoId.app/Contents/Info.plist"),
        b"<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleName</key><string>X</string></dict></plist>",
    );
    let error = scan_err("NoId.app").unwrap_err();
    eprintln!("[s04b] kimlik yok: {error}");
    assert!(error.to_string().contains("CFBundleIdentifier yok"));
    write(
        &apps.join("IntId.app/Contents/Info.plist"),
        b"<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><integer>5</integer></dict></plist>",
    );
    assert!(scan_err("IntId.app").is_err());

    // Info.plist bir symlink.
    make_app(&apps.join("RealPlist.app"), "com.acme.real", "Real", 1);
    write(&apps.join("LinkPlist.app/Contents/x"), b"1");
    symlink(
        apps.join("RealPlist.app/Contents/Info.plist"),
        apps.join("LinkPlist.app/Contents/Info.plist"),
    )
    .unwrap();
    let error = scan_err("LinkPlist.app").unwrap_err();
    eprintln!("[s04b] plist symlink: {error}");
    assert!(error.to_string().contains("gerçek bir dosya değil"));

    // Contents bir symlink ve dışarıdaki dizine gidiyor.
    let outside = tempfile::tempdir().unwrap();
    write(
        &outside.path().join("Info.plist"),
        plist_xml("com.acme.escape", "Escape").as_bytes(),
    );
    std::fs::create_dir_all(apps.join("EscapeApp.app")).unwrap();
    symlink(outside.path(), apps.join("EscapeApp.app/Contents")).unwrap();
    let escaped = scan_err("EscapeApp.app");
    eprintln!("[s04b] Contents→dışarı: {escaped:?}");
    assert!(escaped.is_err(), "dışarıdaki Info.plist okunmamalı");

    // .app'in kendisi symlink.
    symlink(apps.join("RealPlist.app"), apps.join("LinkApp.app")).unwrap();
    let error = scan_err("LinkApp.app").unwrap_err();
    assert!(
        error.to_string().contains("gerçek bir paket değil"),
        "{error}"
    );

    // Kimlik biçimleri: boş sonuç beklenenler.
    for (index, id) in [
        "",
        "com.apple.Pages",
        "a.b",
        "com.vendor.",
        ".com.vendor",
        "com.vendör.app",
        "com.vendor.app ",
        "justone",
    ]
    .iter()
    .enumerate()
    {
        let app = apps.join(format!("Id{index}.app"));
        make_app(&app, id, "Name Long Enough", 1);
        mk(&home, &format!("Library/Caches/{id}/db"));
        if id.is_empty() || id.contains('/') {
            continue;
        }
        let scan =
            apps_cmd::scan_app_leftovers_at(&home, &roots(&home), &app.display().to_string())
                .unwrap();
        assert!(scan.items.is_empty(), "{id:?}: {:?}", scan.items);
    }
}

#[test]
fn s04_other_copy_of_the_same_app_still_installed() {
    let _s = serial();
    let (_g, home) = fake_home();
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let user_copy = home.join("Applications/Widget.app");
    let shared_copy = home.join("SharedApps/Widget.app");
    make_app(&user_copy, "com.acme.Widget", "Widget", 10);
    make_app(&shared_copy, "com.acme.Widget", "Widget", 10);
    mk(
        &home,
        "Library/Application Support/com.acme.Widget/user-data",
    );
    let scan = leftover_scan(&home, &user_copy);
    assert_eq!(scan.items.len(), 1);
    std::fs::rename(&user_copy, home.join(".Trash/Widget.app")).unwrap();

    let result =
        apps_cmd::clean_app_leftovers_with_mode(scan.state_id, &[0], Some(DisposalMode::Delete));
    eprintln!("[s04c] öteki kopya yerindeyken kalıntı temizliği: {result:?}");
    assert!(shared_copy.exists());
    assert!(
        result.is_err()
            || home
                .join("Library/Application Support/com.acme.Widget/user-data")
                .exists(),
        "aynı paket kimlikli öteki kopya hâlâ kuruluyken kullanıcı verisi kalıcı silindi"
    );
}

#[test]
fn s04_refused_clean_keeps_the_scan_and_the_data_until_the_other_copy_is_gone() {
    let _s = serial();
    let (_g, home) = fake_home();
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let user_copy = home.join("Applications/Widget.app");
    let shared_copy = home.join("SharedApps/Widget Kopya.app");
    make_app(&user_copy, "com.acme.Widget", "Widget", 10);
    // Kimlik harf büyüklüğüne bakmaz, dosya adı da farklı olabilir.
    make_app(&shared_copy, "COM.ACME.WIDGET", "Widget", 10);
    let data = home.join("Library/Application Support/com.acme.Widget/user-data");
    mk(
        &home,
        "Library/Application Support/com.acme.Widget/user-data",
    );
    let scan = leftover_scan(&home, &user_copy);
    assert!(
        scan.issues
            .iter()
            .any(|issue| issue.contains("Widget Kopya.app") && issue.contains("kopya")),
        "tarama öteki kopyayı söylemeli: {:?}",
        scan.issues
    );
    std::fs::rename(&user_copy, home.join(".Trash/Widget.app")).unwrap();

    let error =
        apps_cmd::clean_app_leftovers_with_mode(scan.state_id, &[0], Some(DisposalMode::Delete))
            .expect_err("öteki kopya kuruluyken reddedilmeli");
    assert!(error.to_string().contains("başka bir kopya"), "{error}");
    assert!(data.exists(), "kullanıcı verisi yerinde kalmalı");

    // Tarama tüketilmedi: öteki kopya gidince aynı taramayla temizlenir.
    std::fs::remove_dir_all(&shared_copy).unwrap();
    let report =
        apps_cmd::clean_app_leftovers_with_mode(scan.state_id, &[0], Some(DisposalMode::Delete))
            .unwrap();
    assert_eq!(
        (report.moved_count, report.failed_count),
        (1, 0),
        "{report:?}"
    );
    assert!(!data.exists());
}

// ---------------------------------------------------------------------------
// S5 — kalıntı temizleme
// ---------------------------------------------------------------------------

fn gone_app(home: &Path, id: &str, name: &str) -> PathBuf {
    let app = home.join(format!("Applications/{name}.app"));
    make_app(&app, id, name, 10);
    app
}

fn uninstall_by_hand(home: &Path, app: &Path) {
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let name = app.file_name().unwrap().to_owned();
    std::fs::rename(app, home.join(".Trash").join(name)).unwrap();
}

#[test]
fn s05_trash_mode_unique_names_and_no_clobber() {
    let _s = serial();
    let (_g, home) = fake_home();
    let outside = tempfile::tempdir().unwrap();
    write(&outside.path().join("keep"), b"outside");
    let app = gone_app(&home, "com.acme.Widget", "Widget");
    mk(&home, "Library/Caches/com.acme.Widget/data");
    mk(&home, "Library/Containers/com.acme.Widget/data2");
    mk(&home, "Library/Preferences/com.acme.Widget.plist");
    let scan = leftover_scan(&home, &app);
    assert_eq!(scan.items.len(), 3);
    uninstall_by_hand(&home, &app);
    write(
        &home.join(".Trash/com.acme.Widget"),
        b"preexisting trash item",
    );

    let indexes: Vec<usize> = scan.items.iter().map(|item| item.index).collect();
    let report =
        apps_cmd::clean_app_leftovers_with_mode(scan.state_id, &indexes, Some(DisposalMode::Trash))
            .unwrap();
    assert_eq!(
        (report.moved_count, report.failed_count),
        (3, 0),
        "{:?}",
        report.issues
    );
    let names = trash_names(&home);
    eprintln!("[s05a] Çöp: {names:?}");
    assert_eq!(names.len(), 5, "Widget.app + eski öğe + 3 yeni");
    assert_eq!(
        std::fs::read(home.join(".Trash/com.acme.Widget")).unwrap(),
        b"preexisting trash item",
        "var olan Çöp öğesi ezilmedi"
    );
    assert_eq!(
        names
            .iter()
            .filter(|name| name.starts_with("maccare-") && name.ends_with("-com.acme.Widget"))
            .count(),
        2,
        "aynı yaprak adlı iki klasör farklı adlarla taşındı"
    );
    assert!(outside.path().join("keep").exists());
    assert!(!home.join("Library/Caches/com.acme.Widget").exists());
}

#[test]
fn s05_delete_and_secure_modes() {
    let _s = serial();
    // Kalıcı silme: .Trash yok, her şey gider.
    let (_g, home) = fake_home();
    let app = gone_app(&home, "com.acme.Widget", "Widget");
    mk(&home, "Library/Caches/com.acme.Widget/data");
    mk(&home, "Library/Preferences/com.acme.Widget.plist");
    let scan = leftover_scan(&home, &app);
    std::fs::remove_dir_all(&app).unwrap();
    let report =
        apps_cmd::clean_app_leftovers_with_mode(scan.state_id, &[0, 1], Some(DisposalMode::Delete))
            .unwrap();
    assert_eq!(report.moved_count, 2);
    assert!(!home.join(".Trash").exists());
    assert!(
        !home
            .join("Library/Preferences/com.acme.Widget.plist")
            .exists()
    );

    // Güvenli silme: sabit bağlantılı dosya bütün öğeyi reddettirir, öteki öğe silinir.
    let (_g2, home2) = fake_home();
    let app = gone_app(&home2, "com.acme.Widget", "Widget");
    mk(&home2, "Library/Caches/com.acme.Widget/a");
    std::fs::hard_link(
        home2.join("Library/Caches/com.acme.Widget/a"),
        home2.join("Library/Caches/com.acme.Widget/b"),
    )
    .unwrap();
    mk(&home2, "Library/Preferences/com.acme.Widget.plist");
    let scan = leftover_scan(&home2, &app);
    std::fs::remove_dir_all(&app).unwrap();
    let indexes: Vec<usize> = scan.items.iter().map(|item| item.index).collect();
    let report = apps_cmd::clean_app_leftovers_with_mode(
        scan.state_id,
        &indexes,
        Some(DisposalMode::SecureDelete),
    )
    .unwrap();
    eprintln!(
        "[s05b] güvenli silme: moved={} failed={} issues={:?}",
        report.moved_count, report.failed_count, report.issues
    );
    assert_eq!((report.moved_count, report.failed_count), (1, 1));
    assert!(report.issues[0].contains("dosyanın başka bağlantıları var; hiçbir şey silinmedi"));
    assert!(home2.join("Library/Caches/com.acme.Widget/a").exists());
    assert!(home2.join("Library/Caches/com.acme.Widget/b").exists());
    assert!(
        !home2
            .join("Library/Preferences/com.acme.Widget.plist")
            .exists()
    );
}

#[test]
fn s05_entry_swapped_for_symlink_after_scan_is_refused() {
    let _s = serial();
    let (_g, home) = fake_home();
    let outside = tempfile::tempdir().unwrap();
    write(&outside.path().join("precious"), b"outside data");
    let app = gone_app(&home, "com.acme.Widget", "Widget");
    mk(&home, "Library/Caches/com.acme.Widget/data");
    let scan = leftover_scan(&home, &app);
    std::fs::remove_dir_all(&app).unwrap();
    std::fs::remove_dir_all(home.join("Library/Caches/com.acme.Widget")).unwrap();
    symlink(outside.path(), home.join("Library/Caches/com.acme.Widget")).unwrap();

    let report =
        apps_cmd::clean_app_leftovers_with_mode(scan.state_id, &[0], Some(DisposalMode::Delete))
            .unwrap();
    eprintln!(
        "[s05c] symlink takası: {:?} / {:?}",
        report.moved_count, report.issues
    );
    assert_eq!((report.moved_count, report.failed_count), (0, 1));
    assert!(outside.path().join("precious").exists());
    assert!(
        std::fs::symlink_metadata(home.join("Library/Caches/com.acme.Widget"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
}

#[test]
fn s05_symlink_inside_a_leftover_is_never_followed() {
    let _s = serial();
    let (_g, home) = fake_home();
    let outside = tempfile::tempdir().unwrap();
    write(&outside.path().join("precious"), b"outside data");
    let app = gone_app(&home, "com.acme.Widget", "Widget");
    mk(&home, "Library/Caches/com.acme.Widget/data");
    symlink(
        outside.path(),
        home.join("Library/Caches/com.acme.Widget/escape"),
    )
    .unwrap();
    symlink(
        outside.path().join("precious"),
        home.join("Library/Caches/com.acme.Widget/escape-file"),
    )
    .unwrap();
    let scan = leftover_scan(&home, &app);
    std::fs::remove_dir_all(&app).unwrap();
    let report =
        apps_cmd::clean_app_leftovers_with_mode(scan.state_id, &[0], Some(DisposalMode::Delete))
            .unwrap();
    assert_eq!(
        (report.moved_count, report.failed_count),
        (1, 0),
        "{:?}",
        report.issues
    );
    assert!(
        outside.path().join("precious").exists(),
        "bağlantı hedefi silinmedi"
    );
    assert!(!home.join("Library/Caches/com.acme.Widget").exists());
}

#[test]
fn s05_leftover_directory_that_gets_a_new_child_after_scan() {
    let _s = serial();
    let (_g, home) = fake_home();
    let app = gone_app(&home, "com.acme.Widget", "Widget");
    mk(&home, "Library/Caches/com.acme.Widget/data");
    let scan = leftover_scan(&home, &app);
    uninstall_by_hand(&home, &app);
    // Uygulama kapanırken önbelleğine yeni bir dosya yazar: klasörün mtime'ı kendiliğinden değişir.
    std::thread::sleep(Duration::from_millis(20));
    mk(
        &home,
        "Library/Caches/com.acme.Widget/written-while-quitting",
    );

    let report =
        apps_cmd::clean_app_leftovers_with_mode(scan.state_id, &[0], Some(DisposalMode::Trash))
            .unwrap();
    eprintln!(
        "[s05d] klasörde yeni dosya: moved={} failed={} issues={:?}",
        report.moved_count, report.failed_count, report.issues
    );
    assert_eq!(
        (report.moved_count, report.failed_count),
        (1, 0),
        "yeni dosya klasör kimliğini (dev/ino) bozmaz; taşıma sürmeli"
    );
}

/// Klasör kimliği yalnız dev/ino'dur; dosya kalıntısı ise taramadan sonra değiştiyse yine reddedilir.
#[test]
fn s05_leftover_file_modified_after_scan_is_still_refused() {
    let _s = serial();
    let (_g, home) = fake_home();
    let app = gone_app(&home, "com.acme.Widget", "Widget");
    mk(&home, "Library/Preferences/com.acme.Widget.plist");
    let scan = leftover_scan(&home, &app);
    uninstall_by_hand(&home, &app);
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(
        home.join("Library/Preferences/com.acme.Widget.plist"),
        b"changed after the scan",
    )
    .unwrap();

    let report =
        apps_cmd::clean_app_leftovers_with_mode(scan.state_id, &[0], Some(DisposalMode::Trash))
            .unwrap();
    assert_eq!(
        (report.moved_count, report.failed_count),
        (0, 1),
        "{report:?}"
    );
    assert!(
        home.join("Library/Preferences/com.acme.Widget.plist")
            .exists()
    );
}

#[test]
fn s05_library_symlink_escape_finds_nothing_outside_home() {
    let _s = serial();
    let (_g, home) = fake_home();
    let outside = tempfile::tempdir().unwrap();
    write(
        &outside.path().join("Library/Caches/com.acme.Widget/data"),
        b"outside",
    );
    let app = gone_app(&home, "com.acme.Widget", "Widget");
    symlink(outside.path().join("Library"), home.join("Library")).unwrap();
    // Library is also the ancestor of the exclusion settings: no trustworthy review exists.
    let err =
        apps_cmd::scan_app_leftovers_at(&home, &roots(&home), app.to_str().unwrap()).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(err.to_string().contains("Hariç tutma listesi okunamadı"));
    assert_eq!(
        std::fs::read(outside.path().join("Library/Caches/com.acme.Widget/data")).unwrap(),
        b"outside"
    );

    // Yalnız Caches symlink.
    let (_g2, home2) = fake_home();
    let app = gone_app(&home2, "com.acme.Widget", "Widget");
    std::fs::create_dir_all(home2.join("Library")).unwrap();
    symlink(
        outside.path().join("Library/Caches"),
        home2.join("Library/Caches"),
    )
    .unwrap();
    mk(&home2, "Library/Preferences/com.acme.Widget.plist");
    let scan = leftover_scan(&home2, &app);
    assert_eq!(
        sorted_paths(&scan),
        vec!["~/Library/Preferences/com.acme.Widget.plist"]
    );
    assert_eq!(scan.issues.len(), 1, "{:?}", scan.issues);
}

#[test]
fn s05_state_is_single_use_and_single_slot() {
    let _s = serial();
    let (_g, home) = fake_home();
    let app = gone_app(&home, "com.acme.Widget", "Widget");
    mk(&home, "Library/Caches/com.acme.Widget/data");
    mk(&home, "Library/Preferences/com.acme.Widget.plist");

    let first = leftover_scan(&home, &app);
    let second = leftover_scan(&home, &app);
    std::fs::remove_dir_all(&app).unwrap();
    let error =
        apps_cmd::clean_app_leftovers_with_mode(first.state_id, &[0], Some(DisposalMode::Delete))
            .unwrap_err();
    eprintln!("[s05f] eski durum kimliği: {error}");
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);

    // Geçersiz indeks durumu tüketir.
    let error =
        apps_cmd::clean_app_leftovers_with_mode(second.state_id, &[9], Some(DisposalMode::Delete))
            .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    let error =
        apps_cmd::clean_app_leftovers_with_mode(second.state_id, &[0], Some(DisposalMode::Delete))
            .unwrap_err();
    assert_eq!(
        error.kind(),
        std::io::ErrorKind::NotFound,
        "hatalı indeks durumu yaktı"
    );
    assert!(home.join("Library/Caches/com.acme.Widget/data").exists());

    // Boş indeks listesi: başarı, hiçbir şey taşınmaz, istatistik yok.
    let app = gone_app(&home, "com.acme.Widget", "Widget");
    let third = leftover_scan(&home, &app);
    std::fs::remove_dir_all(&app).unwrap();
    let report =
        apps_cmd::clean_app_leftovers_with_mode(third.state_id, &[], Some(DisposalMode::Delete))
            .unwrap();
    assert_eq!((report.moved_count, report.failed_count), (0, 0));
    assert!(
        quick_cmd::get_statistics_at(&home)
            .unwrap()
            .history
            .is_empty()
    );
}

#[test]
fn s05_missing_mode_uses_the_saved_default() {
    let _s = serial();
    let (_g, home) = fake_home();
    let app = gone_app(&home, "com.acme.Widget", "Widget");
    mk(&home, "Library/Caches/com.acme.Widget/data");
    let scan = leftover_scan(&home, &app);
    uninstall_by_hand(&home, &app);
    let mut preferences = prefs_cmd::get_preferences_at(&home).unwrap();
    preferences.default_disposal = DisposalMode::Delete;
    prefs_cmd::save_preferences_at(&home, &preferences).unwrap();

    let report = apps_cmd::clean_app_leftovers_with_mode(scan.state_id, &[0], None).unwrap();
    assert_eq!(report.moved_count, 1);
    assert_eq!(
        trash_names(&home),
        vec!["Widget.app"],
        "mod gelmeyince kayıtlı varsayılan (kalıcı) uygulandı"
    );
}

#[test]
fn s05_uninstall_plus_leftovers_counts_as_one_operation() {
    let _s = serial();
    let (_g, home) = fake_home();
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let app = gone_app(&home, "com.acme.Widget", "Widget");
    mk(&home, "Library/Caches/com.acme.Widget/data");
    let scan = leftover_scan(&home, &app);
    let report = apps_cmd::uninstall_apps_with_mode(
        &home,
        &roots(&home),
        &[app.display().to_string()],
        DisposalMode::Trash,
    )
    .unwrap();
    assert_eq!(report.moved_count, 1);
    apps_cmd::clean_app_leftovers_with_mode(scan.state_id, &[0], Some(DisposalMode::Trash))
        .unwrap();
    let stats = quick_cmd::get_statistics_at(&home).unwrap();
    eprintln!(
        "[s05g] işlem sayısı={} kayıtlar={:?}",
        stats.task_count,
        stats
            .history
            .iter()
            .map(|h| (&h.operation, &h.category))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        stats.task_count, 1,
        "kullanıcının tek 'Kaldır' eylemi tek işlem sayılmalı"
    );
    // İki satır (paket + kalıntı) aynı işlem numarasını taşır.
    assert_eq!(stats.history.len(), 2);
    assert_eq!(stats.history[0].operation_id, stats.history[1].operation_id);
    assert_ne!(stats.history[0].operation_id, 0);
}

/// Kalıntılar yalnız EN SON kaldırmaya katılır: araya başka bir kaldırma girerse kalıntı temizliği
/// kendi işlemidir.
#[test]
fn s05_leftovers_join_only_the_most_recent_uninstall() {
    let _s = serial();
    let (_g, home) = fake_home();
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let first = gone_app(&home, "com.acme.Widget", "Widget");
    let second = gone_app(&home, "com.acme.Gadget", "Gadget");
    mk(&home, "Library/Caches/com.acme.Widget/data");
    let scan = leftover_scan(&home, &first);
    for app in [&first, &second] {
        apps_cmd::uninstall_apps_with_mode(
            &home,
            &roots(&home),
            &[app.display().to_string()],
            DisposalMode::Trash,
        )
        .unwrap();
    }
    apps_cmd::clean_app_leftovers_with_mode(scan.state_id, &[0], Some(DisposalMode::Trash))
        .unwrap();
    let stats = quick_cmd::get_statistics_at(&home).unwrap();
    assert_eq!(
        stats.task_count, 3,
        "iki kaldırma + kendi başına kalıntı temizliği"
    );
}

/// Kalıntı temizliği, kaldırma kaydı yazılamadıysa (gizlilik kapalı) yeni bir işlem açmaz.
#[test]
fn s05_leftovers_after_an_uninstall_with_statistics_off_record_nothing() {
    let _s = serial();
    let (_g, home) = fake_home();
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let mut preferences = prefs_cmd::get_preferences_at(&home).unwrap();
    preferences.keep_local_statistics = false;
    prefs_cmd::save_preferences_at(&home, &preferences).unwrap();
    let app = gone_app(&home, "com.acme.Widget", "Widget");
    mk(&home, "Library/Caches/com.acme.Widget/data");
    let scan = leftover_scan(&home, &app);
    apps_cmd::uninstall_apps_with_mode(
        &home,
        &roots(&home),
        &[app.display().to_string()],
        DisposalMode::Trash,
    )
    .unwrap();
    apps_cmd::clean_app_leftovers_with_mode(scan.state_id, &[0], Some(DisposalMode::Trash))
        .unwrap();
    let stats = quick_cmd::get_statistics_at(&home).unwrap();
    assert_eq!((stats.task_count, stats.history.len()), (0, 0));
}

// ---------------------------------------------------------------------------
// S6 — başlangıç öğeleri
// ---------------------------------------------------------------------------

fn agent_plist(label: &str, extra: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><plist version="1.0"><dict><key>Label</key><string>{label}</string>{extra}</dict></plist>"#
    )
}

#[derive(Default)]
struct FakeLaunchctl(Vec<Vec<String>>);

impl startup::Launchctl for FakeLaunchctl {
    fn run(&mut self, args: &[&str]) -> std::io::Result<String> {
        self.0.push(args.iter().map(|a| (*a).to_owned()).collect());
        Ok(String::new())
    }
}

#[test]
fn s06_startup_inventory_parsing() {
    let (_g, home) = fake_home();
    let dir = home.join("Library/LaunchAgents");
    write(
        &dir.join("good.plist"),
        agent_plist(
            "com.acme.good",
            "<key>RunAtLoad</key><true/><key>KeepAlive</key><true/><key>ProgramArguments</key><array><string>/Applications/Good.app/Contents/MacOS/g</string><string>--x</string></array>",
        )
        .as_bytes(),
    );
    write(
        &dir.join("keepdict.plist"),
        agent_plist(
            "com.acme.keepdict",
            "<key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>",
        )
        .as_bytes(),
    );
    write(
        &dir.join("keepfalse.plist"),
        agent_plist(
            "com.acme.keepfalse",
            "<key>KeepAlive</key><false/><key>RunAtLoad</key><false/>",
        )
        .as_bytes(),
    );
    write(&dir.join("nolabel.plist"), b"<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>RunAtLoad</key><true/></dict></plist>");
    write(
        &dir.join("emptylabel.plist"),
        agent_plist("", "").as_bytes(),
    );
    write(&dir.join("garbage.plist"), b"this is not xml or a plist");
    write(
        &dir.join("arrayroot.plist"),
        b"<?xml version=\"1.0\"?><plist version=\"1.0\"><array><string>x</string></array></plist>",
    );
    write(
        &dir.join("renamed-file.plist"),
        agent_plist("com.acme.real-label", "").as_bytes(),
    );
    write(&dir.join("notplist.txt"), b"ignored");
    write(
        &dir.join("apple.plist"),
        agent_plist("com.apple.fake", "").as_bytes(),
    );
    symlink(dir.join("good.plist"), dir.join("symlink.plist")).unwrap();
    write(
        &dir.join("dup1.plist"),
        agent_plist("com.acme.dup", "").as_bytes(),
    );
    write(
        &dir.join("dup2.plist"),
        agent_plist("com.acme.dup", "").as_bytes(),
    );
    let mut big = agent_plist("com.acme.big", "").into_bytes();
    big.extend(std::iter::repeat_n(b' ', 4 * 1024 * 1024 + 1));
    write(&dir.join("big.plist"), &big);

    let inventory = startup::scan_directory(&dir, "Kullanıcı LaunchAgents");
    let mut labels: Vec<String> = inventory.entries.iter().map(|e| e.label.clone()).collect();
    labels.sort();
    eprintln!("[s06a] etiketler: {labels:?}");
    for issue in &inventory.issues {
        eprintln!(
            "[s06a] sorun: {}",
            issue.replace(&home.display().to_string(), "~")
        );
    }
    assert_eq!(
        labels,
        vec![
            "com.acme.dup",
            "com.acme.dup",
            "com.acme.good",
            "com.acme.keepdict",
            "com.acme.keepfalse",
            "com.acme.real-label",
            "com.apple.fake",
        ]
    );
    assert_eq!(
        inventory.issues.len(),
        6,
        "nolabel, emptylabel, garbage, arrayroot, symlink, big beklenir: {:?}",
        inventory.issues
    );
    let by = |label: &str| inventory.entries.iter().find(|e| e.label == label).unwrap();
    let good = by("com.acme.good");
    assert!(good.run_at_load && good.keep_alive);
    assert_eq!(
        good.program.as_deref(),
        Some("/Applications/Good.app/Contents/MacOS/g")
    );
    assert!(
        by("com.acme.keepdict").keep_alive,
        "KeepAlive sözlüğü = sürekli"
    );
    assert!(!by("com.acme.keepfalse").keep_alive && !by("com.acme.keepfalse").run_at_load);
    assert!(startup::can_toggle(&inventory, good));
    assert!(!startup::can_toggle(&inventory, by("com.apple.fake")));
}

#[test]
fn s06_scan_startup_at_reports_enabled_and_toggleable_for_user_agents() {
    let (_g, home) = fake_home();
    let dir = home.join("Library/LaunchAgents");
    write(
        &dir.join("a.plist"),
        agent_plist("com.acme.a", "<key>RunAtLoad</key><true/>").as_bytes(),
    );
    write(
        &dir.join("b.plist"),
        agent_plist("com.acme.b", "<key>KeepAlive</key><true/>").as_bytes(),
    );
    write(
        &dir.join("c.plist"),
        agent_plist("com.apple.c", "").as_bytes(),
    );
    write(
        &dir.join("d.plist"),
        agent_plist("bad label", "").as_bytes(),
    );
    let disabled: HashSet<String> = ["com.acme.a".to_owned()].into();

    let scan = system_cmd::scan_startup_at(&home, &disabled);
    let mine: Vec<_> = scan
        .items
        .iter()
        .filter(|item| item.path.starts_with(&home.display().to_string()))
        .collect();
    let mut rows: Vec<(String, String, bool, bool, bool)> = mine
        .iter()
        .map(|i| {
            (
                i.label.clone(),
                i.kind.clone(),
                i.toggleable,
                i.enabled,
                i.keep_alive,
            )
        })
        .collect();
    rows.sort();
    eprintln!("[s06b] kullanıcı satırları: {rows:?}");
    assert_eq!(
        rows,
        vec![
            (
                "bad label".into(),
                "Kullanıcı LaunchAgents".into(),
                false,
                true,
                false
            ),
            (
                "com.acme.a".into(),
                "Kullanıcı LaunchAgents".into(),
                true,
                false,
                false
            ),
            (
                "com.acme.b".into(),
                "Kullanıcı LaunchAgents".into(),
                true,
                true,
                true
            ),
            (
                "com.apple.c".into(),
                "Kullanıcı LaunchAgents".into(),
                false,
                true,
                false
            ),
        ]
    );
}

#[test]
fn s06_toggle_uses_the_content_label_and_the_gui_domain() {
    let (_g, home) = fake_home();
    let dir = home.join("Library/LaunchAgents");
    write(
        &dir.join("file-name-differs.plist"),
        agent_plist("com.acme.real", "").as_bytes(),
    );
    write(
        &dir.join("dup1.plist"),
        agent_plist("com.acme.dup", "").as_bytes(),
    );
    write(
        &dir.join("dup2.plist"),
        agent_plist("com.acme.dup", "").as_bytes(),
    );
    write(
        &dir.join("apple.plist"),
        agent_plist("com.apple.fake", "").as_bytes(),
    );
    write(
        &dir.join("ws.plist"),
        agent_plist("has space", "").as_bytes(),
    );
    write(
        &dir.join("ctl.plist"),
        agent_plist("ctl&#10;label", "").as_bytes(),
    );
    let inventory = startup::scan_directory(&dir, "Kullanıcı LaunchAgents");
    let mut ctl = FakeLaunchctl::default();

    startup::set_agent_enabled(&inventory, 502, "com.acme.real", false, &mut ctl).unwrap();
    startup::set_agent_enabled(&inventory, 502, "com.acme.dup", true, &mut ctl).unwrap();
    assert_eq!(
        ctl.0,
        vec![
            vec!["disable".to_string(), "gui/502/com.acme.real".to_string()],
            vec!["enable".to_string(), "gui/502/com.acme.dup".to_string()],
        ]
    );
    for bad in [
        "file-name-differs",
        "com.apple.fake",
        "has space",
        "ctl\nlabel",
        "",
        "com.acme.nope",
        "../x",
    ] {
        assert!(
            startup::set_agent_enabled(&inventory, 502, bad, true, &mut ctl).is_err(),
            "{bad:?}"
        );
    }
    assert_eq!(ctl.0.len(), 2, "reddedilen etiket launchctl'e ulaşmadı");

    // Sistem LaunchAgents de gui/<uid> alanında açılıp kapanır; LaunchDaemons değil.
    let system_agents = startup::scan_directory(&dir, "Sistem LaunchAgents");
    startup::set_agent_enabled(&system_agents, 501, "com.acme.real", false, &mut ctl).unwrap();
    assert_eq!(
        ctl.0[2],
        vec!["disable".to_string(), "gui/501/com.acme.real".to_string()]
    );
    let daemons = startup::scan_directory(&dir, "Sistem LaunchDaemons");
    assert!(startup::set_agent_enabled(&daemons, 501, "com.acme.real", false, &mut ctl).is_err());
}

#[test]
fn s06_inventory_refuses_a_symlinked_directory() {
    let (_g, home) = fake_home();
    let outside = tempfile::tempdir().unwrap();
    write(
        &outside.path().join("x.plist"),
        agent_plist("com.acme.outside", "").as_bytes(),
    );
    std::fs::create_dir_all(home.join("Library")).unwrap();
    symlink(outside.path(), home.join("Library/LaunchAgents")).unwrap();
    let inventory =
        startup::scan_directory(&home.join("Library/LaunchAgents"), "Kullanıcı LaunchAgents");
    eprintln!(
        "[s06d] symlink klasör: entries={} issues={:?}",
        inventory.entries.len(),
        inventory
            .issues
            .iter()
            .map(|i| i.replace(&home.display().to_string(), "~"))
            .collect::<Vec<_>>()
    );
    assert!(inventory.entries.is_empty());
    assert!(!inventory.issues.is_empty());
}

#[test]
fn s06_parse_disabled_formats() {
    let output = "disabled services = {\n\t\"com.acme.a\" => disabled\n\t\"com.acme.b\" => enabled\n\tcom.acme.c => true\n\t\"com.acme.d\" => false\n}\n";
    let set = startup::parse_disabled(output);
    let mut labels: Vec<_> = set.into_iter().collect();
    labels.sort();
    eprintln!("[s06e] kapalı etiketler: {labels:?}");
    assert_eq!(labels, vec!["com.acme.a", "com.acme.c"]);
    assert!(startup::parse_disabled("").is_empty());
    assert!(startup::parse_disabled("garbage with no arrow").is_empty());
}

// ---------------------------------------------------------------------------
// S7 — tarayıcı taraması
// ---------------------------------------------------------------------------

const CHROME: &str = "Library/Application Support/Google/Chrome";
const FIREFOX: &str = "Library/Application Support/Firefox/Profiles";
const FIREFOX_CACHE: &str = "Library/Caches/Firefox/Profiles";

fn browser_fixture(home: &Path) -> tempfile::TempDir {
    let outside = tempfile::tempdir().unwrap();
    write(&outside.path().join("History"), b"outside");
    // Chrome
    filled(&home.join(format!("{CHROME}/Default/History")), 100);
    filled(&home.join(format!("{CHROME}/Default/Cookies")), 50);
    filled(&home.join(format!("{CHROME}/Default/Login Data")), 30);
    filled(&home.join(format!("{CHROME}/Default/Web Data")), 20);
    filled(
        &home.join(format!("{CHROME}/Default/Cache/Cache_Data/f1")),
        1000,
    );
    filled(
        &home.join(format!("{CHROME}/Default/Cache/Cache_Data/sub/f2")),
        500,
    );
    filled(
        &home.join(format!("{CHROME}/Default/Code Cache/js/f3")),
        300,
    );
    symlink(
        home.join(format!("{CHROME}/Default/History")),
        home.join(format!("{CHROME}/Default/Cache/Cache_Data/link")),
    )
    .unwrap();
    filled(&home.join(format!("{CHROME}/Profile 1/History")), 10);
    filled(&home.join(format!("{CHROME}/Profile 2/Cookies")), 11);
    filled(&home.join(format!("{CHROME}/Guest Profile/History")), 99);
    filled(&home.join(format!("{CHROME}/System Profile/History")), 98);
    filled(&home.join(format!("{CHROME}/.hidden/History")), 97);
    symlink(outside.path(), home.join(format!("{CHROME}/Profile 3"))).unwrap();
    filled(&home.join(format!("{CHROME}/Profile 4")), 5);
    filled(&home.join(format!("{CHROME}/Local State")), 5);
    // Firefox
    filled(
        &home.join(format!("{FIREFOX}/abc.default-release/places.sqlite")),
        800,
    );
    filled(
        &home.join(format!("{FIREFOX}/abc.default-release/cookies.sqlite")),
        400,
    );
    filled(
        &home.join(format!("{FIREFOX}/abc.default-release/logins.json")),
        40,
    );
    filled(
        &home.join(format!("{FIREFOX}/abc.default-release/key4.db")),
        60,
    );
    filled(
        &home.join(format!("{FIREFOX}/abc.default-release/formhistory.sqlite")),
        70,
    );
    filled(
        &home.join(format!("{FIREFOX}/def.dev-edition-default/places.sqlite")),
        5,
    );
    filled(
        &home.join(format!(
            "{FIREFOX_CACHE}/abc.default-release/cache2/entries/e1"
        )),
        2048,
    );
    filled(
        &home.join(format!(
            "{FIREFOX_CACHE}/abc.default-release/cache2/entries/e2"
        )),
        1024,
    );
    // Safari
    filled(&home.join("Library/Safari/History.db"), 600);
    filled(&home.join("Library/Safari/Cookies.binarycookies"), 300);
    filled(&home.join("Library/Safari/Form Values"), 90);
    filled(&home.join("Library/Safari/Bookmarks.plist"), 55);
    filled(&home.join("Library/Safari/LastSession.plist"), 77);
    filled(&home.join("Library/Caches/com.apple.Safari/Cache.db"), 4096);
    filled(
        &home.join("Library/Caches/com.apple.Safari/fsCachedData/x"),
        10,
    );
    outside
}

fn key(entry: &browser_cmd::BrowserEntryDto) -> (String, String, String, String) {
    (
        entry.browser.clone(),
        entry.profile.clone(),
        entry.category.clone(),
        entry.path.clone(),
    )
}

fn pick(
    entries: &[browser_cmd::BrowserEntryDto],
    keep: impl Fn(&browser_cmd::BrowserEntryDto) -> bool,
) -> Vec<browser_cmd::BrowserSelectionDto> {
    entries
        .iter()
        .filter(|entry| keep(entry))
        .map(|entry| browser_cmd::BrowserSelectionDto {
            browser: entry.browser.clone(),
            profile: entry.profile.clone(),
            category: entry.category.clone(),
            path: entry.path.clone(),
        })
        .collect()
}

#[test]
fn s07_browser_scan_matrix() {
    let _s = serial();
    let (_g, home) = fake_home();
    let _outside = browser_fixture(&home);
    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    assert!(scan.issues.is_empty(), "{:?}", scan.issues);
    let mut rows: Vec<(String, String, String, String, u64)> = scan
        .entries
        .iter()
        .map(|e| {
            (
                e.browser.clone(),
                e.profile.clone(),
                e.category.clone(),
                e.path.clone(),
                e.size_bytes,
            )
        })
        .collect();
    rows.sort();
    for row in &rows {
        eprintln!("[s07a] {row:?}");
    }
    let expect = |browser: &str, profile: &str, category: &str, path: &str, size: u64| {
        (
            browser.to_owned(),
            profile.to_owned(),
            category.to_owned(),
            path.to_owned(),
            size,
        )
    };
    let mut expected = vec![
        expect(
            "Chrome",
            "Default",
            "History",
            "Chrome Profilleri/Default/History",
            100,
        ),
        expect(
            "Chrome",
            "Default",
            "Cookies",
            "Chrome Profilleri/Default/Cookies",
            50,
        ),
        expect(
            "Chrome",
            "Default",
            "Cache",
            "Chrome Profilleri/Default/Cache/Cache_Data/f1",
            1000,
        ),
        expect(
            "Chrome",
            "Default",
            "Cache",
            "Chrome Profilleri/Default/Cache/Cache_Data/sub/f2",
            500,
        ),
        expect(
            "Chrome",
            "Default",
            "Cache",
            "Chrome Profilleri/Default/Code Cache/js/f3",
            300,
        ),
        expect(
            "Chrome",
            "Profile 1",
            "History",
            "Chrome Profilleri/Profile 1/History",
            10,
        ),
        expect(
            "Chrome",
            "Profile 2",
            "Cookies",
            "Chrome Profilleri/Profile 2/Cookies",
            11,
        ),
        expect(
            "Firefox",
            "abc.default-release",
            "History",
            "Firefox Profilleri/abc.default-release/places.sqlite",
            800,
        ),
        expect(
            "Firefox",
            "abc.default-release",
            "Cookies",
            "Firefox Profilleri/abc.default-release/cookies.sqlite",
            400,
        ),
        expect(
            "Firefox",
            "def.dev-edition-default",
            "History",
            "Firefox Profilleri/def.dev-edition-default/places.sqlite",
            5,
        ),
        expect(
            "Firefox",
            "abc.default-release",
            "Cache",
            "Firefox Önbelleği/abc.default-release/cache2/entries/e1",
            2048,
        ),
        expect(
            "Firefox",
            "abc.default-release",
            "Cache",
            "Firefox Önbelleği/abc.default-release/cache2/entries/e2",
            1024,
        ),
        expect(
            "Safari",
            "Safari",
            "History",
            "Safari Verileri/History.db",
            600,
        ),
        expect(
            "Safari",
            "Safari",
            "Cookies",
            "Safari Verileri/Cookies.binarycookies",
            300,
        ),
        expect(
            "Safari",
            "Safari",
            "Cache",
            "Safari Önbelleği/Cache.db",
            4096,
        ),
        expect(
            "Safari",
            "Safari",
            "Cache",
            "Safari Önbelleği/fsCachedData/x",
            10,
        ),
    ];
    expected.sort();
    assert_eq!(rows, expected);
    assert!(scan.entries.iter().all(|e| !e.locked_hint));
}

#[test]
fn s07_chrome_cookies_under_network_folder_are_scanned() {
    let _s = serial();
    let (_g, home) = fake_home();
    // Chrome 96'dan beri çerez veritabanı `<profil>/Network/Cookies` içindedir.
    filled(&home.join(format!("{CHROME}/Default/Network/Cookies")), 64);
    filled(&home.join(format!("{CHROME}/Default/History")), 10);
    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    let cookies: Vec<_> = scan
        .entries
        .iter()
        .filter(|e| e.category == "Cookies")
        .collect();
    eprintln!("[s07b] Network/Cookies bulundu mu: {}", !cookies.is_empty());
    assert!(!cookies.is_empty(), "Default/Network/Cookies taranmadı");
}

#[test]
fn s07_chrome_cache_under_library_caches_is_covered_by_quick_or_browser_scan() {
    let _s = serial();
    let (_g, home) = fake_home();
    let chrome_cache = home.join("Library/Caches/Google/Chrome/Default/Cache/Cache_Data/f");
    let control = home.join("Library/Caches/com.acme.control/c");
    support::own_cache_of(&control);
    filled(&chrome_cache, 4096);
    filled(&control, 2048);
    age(&chrome_cache, 30);
    age(&control, 30);

    let quick = quick_cmd::start_quick_scan_at(&home).unwrap();
    let quick_bytes = quick
        .categories
        .iter()
        .find(|c| c.category == "Caches")
        .map(|c| c.total_bytes)
        .unwrap_or(0);
    let browser = browser_cmd::scan_browser_at(&home).unwrap();
    let browser_bytes: u64 = browser
        .entries
        .iter()
        .filter(|e| e.category == "Cache")
        .map(|e| e.size_bytes)
        .sum();
    eprintln!(
        "[s07c] Hızlı Temizlik Caches={quick_bytes} B (kontrol dosyası 2048); Tarayıcı Cache={browser_bytes} B"
    );
    assert_eq!(
        quick_bytes, 2048,
        "kontrol dosyası Hızlı Temizlik'te görünmeli"
    );
    assert!(
        quick_bytes + browser_bytes >= 2048 + 4096,
        "Library/Caches/Google/Chrome ne Hızlı Temizlik'te ne Tarayıcı ekranında"
    );
}

/// Chromium belgeleri (docs/user_data_dir.md): macOS'ta kullanıcı önbellek klasörü
/// `~/Library/Caches/Google/Chrome/<profil>`; HTTP önbelleği onun altındaki `Cache`, çerez
/// veritabanı ise profilin `Network/Cookies` dosyasıdır (chrome_constants.h: kCacheDirname,
/// kNetworkDataDirname, kCookieFilename). Tarayıcı ekranı ikisini de listeler ve temizler.
#[test]
fn s07_chrome_real_cache_is_listed_by_profile_and_cleaned_without_touching_its_siblings() {
    let _s = serial();
    let (_g, home) = fake_home();
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let root = "Library/Caches/Google/Chrome";
    filled(
        &home.join(format!("{root}/Default/Cache/Cache_Data/f1")),
        4096,
    );
    filled(
        &home.join(format!("{root}/Profile 1/Cache/Cache_Data/g1")),
        100,
    );
    // Profil olmayan kardeş klasör ve üst dizindeki dosya listelenmez.
    filled(&home.join(format!("{root}/ShaderCache/s1")), 77);
    filled(&home.join(format!("{root}/loose.bin")), 5);
    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    let mut rows: Vec<(String, String, u64)> = scan
        .entries
        .iter()
        .filter(|e| e.path.starts_with("Chrome Önbelleği/"))
        .map(|e| (e.profile.clone(), e.category.clone(), e.size_bytes))
        .collect();
    rows.sort();
    assert_eq!(
        rows,
        [
            ("Default".to_owned(), "Cache".to_owned(), 4096),
            ("Profile 1".to_owned(), "Cache".to_owned(), 100),
        ]
    );

    let selection = pick(&scan.entries, |e| {
        e.path.starts_with("Chrome Önbelleği/") && e.profile == "Default"
    });
    let report =
        browser_cmd::clean_browser_with_mode(&home, &selection, DisposalMode::Trash).unwrap();
    assert_eq!(
        (report.moved_count, report.failed_count),
        (1, 0),
        "{:?}",
        report.issues
    );
    assert!(
        !home
            .join(format!("{root}/Default/Cache/Cache_Data/f1"))
            .exists()
    );
    for kept in [
        "Profile 1/Cache/Cache_Data/g1",
        "ShaderCache/s1",
        "loose.bin",
    ] {
        assert!(home.join(format!("{root}/{kept}")).exists(), "{kept}");
    }
}

#[test]
fn s07_chrome_network_cookies_are_cleaned_and_history_stays() {
    let _s = serial();
    let (_g, home) = fake_home();
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    filled(&home.join(format!("{CHROME}/Default/Network/Cookies")), 64);
    filled(&home.join(format!("{CHROME}/Default/Cookies")), 8);
    filled(&home.join(format!("{CHROME}/Default/History")), 10);
    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    let mut cookie_paths: Vec<_> = scan
        .entries
        .iter()
        .filter(|e| e.category == "Cookies")
        .map(|e| (e.path.clone(), e.size_bytes))
        .collect();
    cookie_paths.sort();
    assert_eq!(
        cookie_paths,
        [
            ("Chrome Profilleri/Default/Cookies".to_owned(), 8),
            ("Chrome Profilleri/Default/Network/Cookies".to_owned(), 64),
        ],
        "eski ve yeni yerleşim birlikte"
    );
    let selection = pick(&scan.entries, |e| e.category == "Cookies");
    let report =
        browser_cmd::clean_browser_with_mode(&home, &selection, DisposalMode::Trash).unwrap();
    assert_eq!(
        (report.moved_count, report.failed_count),
        (2, 0),
        "{:?}",
        report.issues
    );
    assert!(
        !home
            .join(format!("{CHROME}/Default/Network/Cookies"))
            .exists()
    );
    assert!(home.join(format!("{CHROME}/Default/History")).exists());
}

#[test]
fn s07_unreadable_browser_roots_say_nothing() {
    let _s = serial();
    let (_g, home) = fake_home();
    filled(&home.join("Library/Safari/History.db"), 600);
    filled(&home.join(format!("{CHROME}/Default/History")), 100);
    let safari = home.join("Library/Safari");
    let profile = home.join(format!("{CHROME}/Default"));
    std::fs::set_permissions(&safari, std::fs::Permissions::from_mode(0o000)).unwrap();
    std::fs::set_permissions(&profile, std::fs::Permissions::from_mode(0o000)).unwrap();
    let result = browser_cmd::scan_browser_at(&home);
    std::fs::set_permissions(&safari, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::set_permissions(&profile, std::fs::Permissions::from_mode(0o700)).unwrap();
    let scan = result.unwrap();
    eprintln!(
        "[s07d] okunamayan Safari/Chrome profili: entries={} issues={:?}",
        scan.entries.len(),
        scan.issues
    );
    assert!(scan.entries.is_empty());
    assert!(
        !scan.issues.is_empty(),
        "izin reddi hiçbir sorun satırı üretmedi; arayüzde '0 B' görünür"
    );
}

/// Kurulu olmayan tarayıcı bir sorun değildir: boş bir evde sorun satırı çıkmaz.
#[test]
fn s07_missing_browsers_are_silent_but_a_missing_permission_is_named() {
    let _s = serial();
    let (_g, home) = fake_home();
    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    assert!(scan.issues.is_empty(), "{:?}", scan.issues);

    // Okunamayan Firefox önbellek profili adıyla anılır ve Türkçe nedeni söylenir.
    filled(
        &home.join(format!(
            "{FIREFOX_CACHE}/abc.default-release/cache2/entries/e1"
        )),
        10,
    );
    let profile = home.join(format!("{FIREFOX_CACHE}/abc.default-release"));
    std::fs::set_permissions(&profile, std::fs::Permissions::from_mode(0o000)).unwrap();
    let result = browser_cmd::scan_browser_at(&home);
    std::fs::set_permissions(&profile, std::fs::Permissions::from_mode(0o700)).unwrap();
    let scan = result.unwrap();
    assert!(
        scan.issues.iter().any(|issue| issue.contains("Firefox")
            && issue.contains("abc.default-release")
            && issue.contains("izin")),
        "{:?}",
        scan.issues
    );
}

// ---------------------------------------------------------------------------
// S8 — tarayıcı temizliği
// ---------------------------------------------------------------------------

#[test]
fn s08_cache_selection_moves_only_cache_files() {
    let _s = serial();
    let (_g, home) = fake_home();
    let _outside = browser_fixture(&home);
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    let selection = pick(&scan.entries, |e| {
        e.browser == "Chrome" && e.category == "Cache"
    });
    assert_eq!(selection.len(), 3);

    let report =
        browser_cmd::clean_browser_with_mode(&home, &selection, DisposalMode::Trash).unwrap();
    assert_eq!(
        (report.moved_count, report.failed_count),
        (3, 0),
        "{:?}",
        report.issues
    );
    assert_eq!(report.freed_bytes, 1800);
    for kept in [
        format!("{CHROME}/Default/History"),
        format!("{CHROME}/Default/Cookies"),
        format!("{CHROME}/Default/Login Data"),
        format!("{CHROME}/Default/Web Data"),
        format!("{CHROME}/Profile 1/History"),
        format!("{FIREFOX}/abc.default-release/logins.json"),
        format!("{FIREFOX}/abc.default-release/key4.db"),
        "Library/Safari/Form Values".to_owned(),
        "Library/Safari/Bookmarks.plist".to_owned(),
        "Library/Caches/com.apple.Safari/Cache.db".to_owned(),
        format!("{FIREFOX_CACHE}/abc.default-release/cache2/entries/e1"),
    ] {
        assert!(home.join(&kept).exists(), "{kept} yerinde kalmalı");
    }
    for gone in ["f1", "sub/f2"] {
        assert!(
            !home
                .join(format!("{CHROME}/Default/Cache/Cache_Data/{gone}"))
                .exists()
        );
    }
    assert!(
        !home
            .join(format!("{CHROME}/Default/Code Cache/js/f3"))
            .exists()
    );
    eprintln!("[s08a] Çöp'teki adlar: {:?}", trash_names(&home));
    assert_eq!(trash_names(&home).len(), 3);

    let stats = quick_cmd::get_statistics_at(&home).unwrap();
    eprintln!(
        "[s08a] istatistik: işlem={} kayıt={:?}",
        stats.task_count,
        stats
            .history
            .iter()
            .map(|h| (&h.operation, &h.category))
            .collect::<Vec<_>>()
    );
    assert_eq!(stats.task_count, 1);

    let after = browser_cmd::scan_browser_at(&home).unwrap();
    assert!(
        after
            .entries
            .iter()
            .all(|e| !(e.browser == "Chrome" && e.category == "Cache"))
    );
    assert_eq!(after.entries.len(), scan.entries.len() - 3);
}

#[test]
fn s08_backend_refuses_password_files_even_when_the_selection_names_them() {
    // Eskiden bu test kusurun kanıtıydı: arka uç seçimle parola dosyalarını taşıyordu.
    // Artık tarama bu dosyaları listelemez ve elle kurulmuş seçim de reddedilir.
    let _s = serial();
    let (_g, home) = fake_home();
    let _outside = browser_fixture(&home);
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    assert!(pick(&scan.entries, |e| e.category == "Autofill").is_empty());
    let forged: Vec<browser_cmd::BrowserSelectionDto> = [
        ("Chrome", "Default", "Chrome Profilleri/Default/Login Data"),
        ("Chrome", "Default", "Chrome Profilleri/Default/Web Data"),
        (
            "Firefox",
            "abc.default-release",
            "Firefox Profilleri/abc.default-release/logins.json",
        ),
        (
            "Firefox",
            "abc.default-release",
            "Firefox Profilleri/abc.default-release/key4.db",
        ),
        ("Safari", "Safari", "Safari Verileri/Form Values"),
    ]
    .iter()
    .map(
        |(browser, profile, path)| browser_cmd::BrowserSelectionDto {
            browser: (*browser).to_owned(),
            profile: (*profile).to_owned(),
            category: "Autofill".to_owned(),
            path: (*path).to_owned(),
        },
    )
    .collect();
    let report = browser_cmd::clean_browser_with_mode(&home, &forged, DisposalMode::Trash).unwrap();
    assert_eq!(
        (report.moved_count, report.failed_count),
        (0, 5),
        "{report:?}"
    );
    assert!(home.join(format!("{CHROME}/Default/Login Data")).is_file());
    assert!(
        home.join(format!("{FIREFOX}/abc.default-release/key4.db"))
            .is_file()
    );
    assert!(home.join("Library/Safari/Form Values").is_file());
}

#[test]
fn s08_protected_cookie_domains_do_not_change_the_clean() {
    let _s = serial();
    let (_g, home) = fake_home();
    let _outside = browser_fixture(&home);
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let mut preferences = prefs_cmd::get_preferences_at(&home).unwrap();
    preferences.protected_cookie_domains =
        vec!["bank.example.com".into(), "mail.example.com".into()];
    prefs_cmd::save_preferences_at(&home, &preferences).unwrap();
    let saved = prefs_cmd::get_preferences_at(&home).unwrap();
    assert_eq!(saved.protected_cookie_domains.len(), 2);

    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    let selection = pick(&scan.entries, |e| {
        e.browser == "Chrome" && e.category == "Cookies"
    });
    let report =
        browser_cmd::clean_browser_with_mode(&home, &selection, DisposalMode::Trash).unwrap();
    eprintln!(
        "[s08c] koruma listesi 2 etki alanı; çerez temizliği: moved={} issues={:?}",
        report.moved_count, report.issues
    );
    assert_eq!(
        report.moved_count, 2,
        "Default ve Profile 2 çerez dosyaları tümden taşındı"
    );
    assert!(!home.join(format!("{CHROME}/Default/Cookies")).exists());
}

#[test]
fn s08_revalidation_mismatch_and_duplicates() {
    let _s = serial();
    let (_g, home) = fake_home();
    let _outside = browser_fixture(&home);
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    let cache_f1 = pick(&scan.entries, |e| e.path.ends_with("Cache_Data/f1"));
    let history = pick(&scan.entries, |e| {
        e.path == "Chrome Profilleri/Default/History"
    });
    let mut selection = Vec::new();
    selection.extend(cache_f1.clone());
    selection.extend(cache_f1.clone()); // yinelenen seçim
    selection.extend(history);
    selection.push(browser_cmd::BrowserSelectionDto {
        browser: "Chrome".into(),
        profile: "Profile 9".into(),
        category: "Cache".into(),
        path: "Chrome Profilleri/Profile 9/x".into(),
    });
    // Tarama sonrası History değişti.
    std::fs::write(home.join(format!("{CHROME}/Default/History")), [1u8; 333]).unwrap();

    let report =
        browser_cmd::clean_browser_with_mode(&home, &selection, DisposalMode::Trash).unwrap();
    eprintln!(
        "[s08d] moved={} failed={} issues={:?}",
        report.moved_count, report.failed_count, report.issues
    );
    assert_eq!(report.moved_count, 1);
    assert_eq!(report.failed_count, 3);
    assert!(
        home.join(format!("{CHROME}/Default/History")).exists(),
        "değişen dosya taşınmadı"
    );
    assert_eq!(
        std::fs::metadata(home.join(format!("{CHROME}/Default/History")))
            .unwrap()
            .len(),
        333
    );
    assert!(report.issues.iter().any(|i| i.contains("Seçim eşleşmedi")));

    // Başka bir evin taramasından kalan önbellek, bu evde hiçbir şey taşımaz.
    let (_g2, home2) = fake_home();
    let _outside2 = browser_fixture(&home2);
    std::fs::create_dir_all(home2.join(".Trash")).unwrap();
    let scan1 = browser_cmd::scan_browser_at(&home).unwrap();
    let selection = pick(&scan1.entries, |e| e.category == "Cache");
    let report =
        browser_cmd::clean_browser_with_mode(&home2, &selection, DisposalMode::Trash).unwrap();
    eprintln!(
        "[s08d] başka ev: moved={} failed={}",
        report.moved_count, report.failed_count
    );
    assert_eq!(
        report.moved_count, 0,
        "başka evin kimlikleri bu evde eşleşmez"
    );
    assert!(
        home2
            .join(format!("{CHROME}/Default/Cache/Cache_Data/f1"))
            .exists()
    );
}

#[test]
fn s08_delete_secure_and_trash_requirements() {
    let _s = serial();
    // Çöp yok: Trash modu hata, hiçbir şey taşınmaz.
    let (_g, home) = fake_home();
    let _outside = browser_fixture(&home);
    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    let selection = pick(&scan.entries, |e| {
        e.browser == "Chrome" && e.category == "Cache"
    });
    let error =
        browser_cmd::clean_browser_with_mode(&home, &selection, DisposalMode::Trash).unwrap_err();
    eprintln!("[s08e] .Trash yok: {error}");
    assert!(
        home.join(format!("{CHROME}/Default/Cache/Cache_Data/f1"))
            .exists()
    );

    // Kalıcı: .Trash olmadan çalışır ve oluşturmaz.
    let report =
        browser_cmd::clean_browser_with_mode(&home, &selection, DisposalMode::Delete).unwrap();
    assert_eq!(
        (report.moved_count, report.failed_count),
        (3, 0),
        "{:?}",
        report.issues
    );
    assert!(!home.join(".Trash").exists());
    assert!(
        !home
            .join(format!("{CHROME}/Default/Cache/Cache_Data/f1"))
            .exists()
    );

    // Güvenli silme (Firefox önbelleği).
    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    let selection = pick(&scan.entries, |e| {
        e.browser == "Firefox" && e.category == "Cache"
    });
    let report =
        browser_cmd::clean_browser_with_mode(&home, &selection, DisposalMode::SecureDelete)
            .unwrap();
    assert_eq!(
        (report.moved_count, report.failed_count),
        (2, 0),
        "{:?}",
        report.issues
    );
}

// ---------------------------------------------------------------------------
// S9 — kilitli / okunamayan tarayıcı dosyaları
// ---------------------------------------------------------------------------

fn trash_entries(home: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(home.join(".Trash"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect()
}

#[test]
fn s09_unreadable_file_is_flagged_and_all_modes_refuse_until_access_returns() {
    let _s = serial();
    let (_g, home) = fake_home();
    let _outside = browser_fixture(&home);
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let history = home.join(format!("{CHROME}/Default/History"));
    let original = std::fs::read(&history).unwrap();
    std::fs::set_permissions(&history, std::fs::Permissions::from_mode(0o000)).unwrap();

    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    let flagged: Vec<_> = scan
        .entries
        .iter()
        .filter(|e| e.locked_hint)
        .map(|e| e.path.clone())
        .collect();
    assert_eq!(flagged, vec!["Chrome Profilleri/Default/History"]);
    assert!(scan.entries.len() > 10, "tarama kilitli dosyada durmadı");
    let selection = pick(&scan.entries, |e| e.locked_hint);

    for mode in [
        DisposalMode::Trash,
        DisposalMode::Delete,
        DisposalMode::SecureDelete,
    ] {
        let report = browser_cmd::clean_browser_with_mode(&home, &selection, mode).unwrap();
        assert_eq!(
            (report.moved_count, report.failed_count, report.freed_bytes),
            (0, 1, 0),
            "{mode:?}: {report:?}"
        );
        assert_eq!(report.issues.len(), 1);
        assert!(
            report.issues[0].contains("izin yok"),
            "{mode:?}: {:?}",
            report.issues
        );
        assert_eq!(
            std::fs::metadata(&history).unwrap().len(),
            original.len() as u64
        );
        assert!(trash_entries(&home).is_empty());
        assert!(
            !home
                .join("Library/Application Support/MacCare/statistics.toml")
                .exists()
        );
    }

    // Gerçek erişim geri gelince, yeni tarama ve seçimle normal temizlik mümkündür.
    std::fs::set_permissions(&history, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(std::fs::read(&history).unwrap(), original);
    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    let selection = pick(&scan.entries, |e| {
        e.path.ends_with("Default/History") && !e.locked_hint
    });
    assert_eq!(selection.len(), 1);
    let report =
        browser_cmd::clean_browser_with_mode(&home, &selection, DisposalMode::Trash).unwrap();
    assert_eq!(
        (report.moved_count, report.failed_count),
        (1, 0),
        "{report:?}"
    );
    assert!(report.issues.is_empty());
    assert!(!history.exists());
    let items = trash_entries(&home);
    assert_eq!(items.len(), 1);
    assert_eq!(std::fs::read(&items[0]).unwrap(), original);
}

#[test]
fn s09_running_browser_holds_a_record_lock_and_all_modes_refuse_until_released() {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};

    let _s = serial();
    let (_g, home) = fake_home();
    let _outside = browser_fixture(&home);
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let history = home.join(format!("{CHROME}/Default/History"));
    let original = std::fs::read(&history).unwrap();

    // SQLite uses POSIX byte-range locks; use a separate process because F_GETLK
    // checks conflicts with other owners, not the caller's own record locks.
    let first = browser_cmd::scan_browser_at(&home).unwrap();
    let selection = pick(&first.entries, |e| {
        e.path.ends_with("Default/History") && !e.locked_hint
    });
    assert_eq!(selection.len(), 1);
    let mut owner = Command::new("python3")
        .args(["-c", "import fcntl,sys; f=open(sys.argv[1],'r+'); fcntl.lockf(f,fcntl.LOCK_EX,1,32); print('locked',flush=True); sys.stdin.read()"])
        .arg(&history)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut ready = String::new();
    BufReader::new(owner.stdout.take().unwrap())
        .read_line(&mut ready)
        .unwrap();
    assert_eq!(ready.trim(), "locked");

    for mode in [
        DisposalMode::Trash,
        DisposalMode::Delete,
        DisposalMode::SecureDelete,
    ] {
        let report = browser_cmd::clean_browser_with_mode(&home, &selection, mode).unwrap();
        assert_eq!(
            (report.moved_count, report.failed_count, report.freed_bytes),
            (0, 1, 0),
            "{mode:?}: {report:?}"
        );
        assert_eq!(report.issues.len(), 1);
        assert!(
            report.issues[0].contains("Tarayıcı dosyası kullanımda"),
            "{mode:?}: {:?}",
            report.issues
        );
        assert_eq!(std::fs::read(&history).unwrap(), original);
        assert!(trash_entries(&home).is_empty());
        assert!(
            !home
                .join("Library/Application Support/MacCare/statistics.toml")
                .exists()
        );
    }
    let busy = browser_cmd::scan_browser_at(&home).unwrap();
    assert!(
        busy.entries
            .iter()
            .any(|e| e.path.ends_with("Default/History") && e.locked_hint)
    );
    drop(owner.stdin.take());
    assert!(owner.wait().unwrap().success());

    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    let selection = pick(&scan.entries, |e| {
        e.path.ends_with("Default/History") && !e.locked_hint
    });
    assert_eq!(selection.len(), 1, "kilit kalkınca yeniden seçilebilir");
    let report =
        browser_cmd::clean_browser_with_mode(&home, &selection, DisposalMode::Trash).unwrap();
    assert_eq!(
        (report.moved_count, report.failed_count),
        (1, 0),
        "{report:?}"
    );
    assert!(report.issues.is_empty());
    assert!(!history.exists());
    let items = trash_entries(&home);
    assert_eq!(items.len(), 1);
    assert_eq!(std::fs::read(&items[0]).unwrap(), original);
}

// ---------------------------------------------------------------------------
// Ek senaryolar: ikili (bplist) plist, paket içi bağlantılar
// ---------------------------------------------------------------------------

fn binary_plist(path: &Path, entries: &[(&str, plist::Value)]) {
    let mut dictionary = plist::Dictionary::new();
    for (key, value) in entries {
        dictionary.insert((*key).into(), value.clone());
    }
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    plist::Value::Dictionary(dictionary)
        .to_file_binary(path)
        .unwrap();
}

#[test]
fn s04_binary_info_plist_is_read_for_leftovers() {
    let _s = serial();
    let (_g, home) = fake_home();
    let app = home.join("Applications/Binary.app");
    binary_plist(
        &app.join("Contents/Info.plist"),
        &[
            (
                "CFBundleIdentifier",
                plist::Value::String("com.acme.binary".into()),
            ),
            ("CFBundleName", plist::Value::String("Binary".into())),
        ],
    );
    // Aynı dosya plist kütüphanesinin kendi okuyucusuyla sorunsuz açılır.
    let direct = plist::Value::from_file(app.join("Contents/Info.plist")).unwrap();
    assert!(direct.as_dictionary().is_some());
    mk(&home, "Library/Caches/com.acme.binary/db");

    let result = apps_cmd::scan_app_leftovers_at(&home, &roots(&home), &app.display().to_string());
    eprintln!(
        "[s04d] ikili Info.plist: {:?}",
        result
            .as_ref()
            .map(|s| s.items.len())
            .map_err(|e| e.to_string())
    );
    assert_eq!(result.unwrap().items.len(), 1, "ikili Info.plist okunmalı");
}

#[test]
fn s04_binary_launch_agent_running_from_the_app_is_matched() {
    let _s = serial();
    let (_g, home) = fake_home();
    let app = home.join("Applications/Widget.app");
    make_app(&app, "com.acme.Widget", "Widget", 10);
    binary_plist(
        &home.join("Library/LaunchAgents/org.thirdparty.updater.plist"),
        &[
            (
                "Label",
                plist::Value::String("org.thirdparty.updater".into()),
            ),
            (
                "Program",
                plist::Value::String(format!("{}/Contents/MacOS/updater", app.display())),
            ),
        ],
    );
    // Başlangıç envanteri aynı dosyayı okuyabiliyor (dosya tutamacı aranabilir).
    let inventory =
        startup::scan_directory(&home.join("Library/LaunchAgents"), "Kullanıcı LaunchAgents");
    assert_eq!(inventory.entries.len(), 1, "{:?}", inventory.issues);

    let scan = leftover_scan(&home, &app);
    eprintln!("[s04e] ikili LaunchAgent: {:?}", sorted_paths(&scan));
    assert_eq!(
        sorted_paths(&scan),
        vec!["~/Library/LaunchAgents/org.thirdparty.updater.plist"],
        "programı uygulama içinde olan ikili plist eşleşmeli"
    );
}

#[test]
fn s02_symlinks_and_hard_links_inside_a_bundle_never_reach_outside() {
    let _s = serial();
    let (_g, home) = fake_home();
    let outside = tempfile::tempdir().unwrap();
    write(&outside.path().join("precious"), b"outside data");
    let apps = home.join("Applications");
    make_app(&apps.join("Alpha.app"), "com.vendor.alpha", "Alpha", 10);
    symlink(outside.path(), apps.join("Alpha.app/Contents/escape-dir")).unwrap();
    symlink(
        outside.path().join("precious"),
        apps.join("Alpha.app/Contents/escape-file"),
    )
    .unwrap();
    std::fs::hard_link(
        outside.path().join("precious"),
        apps.join("Alpha.app/Contents/linked"),
    )
    .unwrap();

    let scan = apps_cmd::scan_apps_roots(&roots(&home)).unwrap();
    assert!(
        !scan.apps[0].complete,
        "paket içi sembolik bağlantılar işaretlendi"
    );
    let report = apps_cmd::uninstall_apps_with_mode(
        &home,
        &roots(&home),
        &[scan.apps[0].path.clone()],
        DisposalMode::Delete,
    )
    .unwrap();
    eprintln!(
        "[s02f] moved={} failed={} issues={:?}",
        report.moved_count, report.failed_count, report.issues
    );
    assert_eq!(report.moved_count, 1);
    assert!(!apps.join("Alpha.app").exists());
    assert_eq!(
        std::fs::read(outside.path().join("precious")).unwrap(),
        b"outside data"
    );
}

#[test]
fn s01_dot_app_and_odd_names_are_not_listed() {
    let _s = serial();
    let (_g, home) = fake_home();
    let apps = home.join("Applications");
    filled(&apps.join(".app/Contents/x"), 5);
    filled(&apps.join("UPPER.APP/Contents/x"), 5);
    filled(&apps.join("Ok.app/Contents/x"), 5);
    let scan = apps_cmd::scan_apps_roots(&roots(&home)).unwrap();
    let names: Vec<_> = scan.apps.iter().map(|a| a.name.clone()).collect();
    eprintln!("[s01c] adlar: {names:?} sorunlar: {:?}", scan.issues);
    assert_eq!(
        names,
        vec!["Ok"],
        ".app (adsız) ve büyük harfli .APP listelenmez, sorun da yazılmaz"
    );
    assert!(scan.issues.is_empty());
}

#[test]
fn s06_disabled_key_in_the_plist_is_reflected_in_enabled() {
    let (_g, home) = fake_home();
    let dir = home.join("Library/LaunchAgents");
    write(
        &dir.join("off.plist"),
        agent_plist(
            "com.acme.off",
            "<key>Disabled</key><true/><key>RunAtLoad</key><true/>",
        )
        .as_bytes(),
    );
    let scan = system_cmd::scan_startup_at(&home, &HashSet::new());
    let item = scan
        .items
        .iter()
        .find(|i| i.label == "com.acme.off" && i.path.starts_with(&home.display().to_string()))
        .unwrap();
    eprintln!(
        "[s06f] Disabled=true plist: enabled={} toggleable={}",
        item.enabled, item.toggleable
    );
    assert!(
        !item.enabled,
        "plist'te Disabled=true; arayüz 'Açık' gösteriyor"
    );
}

/// Apple'ın launchd.plist kılavuzu: `Disabled` "varsayılan olarak yüklensin mi"yi söyler ve
/// `launchctl enable/disable` ile geçersiz kılınır (durum artık plist'te değil, dışarıda tutulur).
/// Etkin durum: geçersiz kılma varsa o, yoksa plist'in `Disabled` anahtarı.
#[test]
fn s06_launchctl_override_beats_the_plist_disabled_key() {
    let (_g, home) = fake_home();
    let dir = home.join("Library/LaunchAgents");
    for (file, label, extra) in [
        ("a.plist", "com.acme.a", "<key>Disabled</key><true/>"),
        ("b.plist", "com.acme.b", "<key>Disabled</key><true/>"),
        ("c.plist", "com.acme.c", "<key>Disabled</key><false/>"),
        ("d.plist", "com.acme.d", ""),
    ] {
        write(&dir.join(file), agent_plist(label, extra).as_bytes());
    }
    let disabled: HashSet<String> = ["com.acme.c".to_owned()].into();
    let enabled: HashSet<String> = ["com.acme.a".to_owned()].into();
    let scan = system_cmd::scan_startup_with(&home, &disabled, &enabled);
    let state = |label: &str| {
        scan.items
            .iter()
            .find(|i| i.label == label && i.path.starts_with(&home.display().to_string()))
            .unwrap()
            .enabled
    };
    assert!(
        state("com.acme.a"),
        "plist kapalı ama launchctl enable ile açık"
    );
    assert!(
        !state("com.acme.b"),
        "plist Disabled=true, geçersiz kılma yok"
    );
    assert!(!state("com.acme.c"), "launchctl disable plist'i geçer");
    assert!(state("com.acme.d"), "anahtar yok: açık");
}

#[test]
fn s06_print_disabled_output_gives_both_override_sets() {
    let output = "\tdisabled services = {\n\t\t\"com.a\" => enabled\n\t\t\"com.b\" => disabled\n\t\t\"com.c\" => true\n\t\t\"com.d\" => false\n\t}\n";
    let disabled = startup::parse_disabled(output);
    let enabled = startup::parse_enabled_overrides(output);
    assert_eq!(
        disabled,
        HashSet::from(["com.b".to_owned(), "com.c".to_owned()])
    );
    assert_eq!(
        enabled,
        HashSet::from(["com.a".to_owned(), "com.d".to_owned()])
    );
}

#[test]
fn s01_bundle_with_more_than_200k_entries_reports_its_full_size() {
    let _s = serial();
    let (_g, home) = fake_home();
    let app = home.join("Applications/Huge.app");
    let mut total = 0u64;
    for dir in 0..101 {
        let folder = app.join(format!("Contents/Resources/d{dir}"));
        std::fs::create_dir_all(&folder).unwrap();
        for file in 0..2_000 {
            std::fs::write(folder.join(format!("f{file}")), b"x").unwrap();
            total += 1;
        }
    }
    let scan = apps_cmd::scan_apps_roots(&roots(&home)).unwrap();
    let huge = scan.apps.iter().find(|a| a.name == "Huge").unwrap();
    eprintln!(
        "[s01d] gerçek boyut={total} B, bildirilen={} B, complete={}",
        huge.size_bytes, huge.complete
    );
    assert_eq!(
        huge.size_bytes, total,
        "paket boyutu eksik; arayüz bunu göstermiyor"
    );
}

#[test]
fn cross_owner_preview_omits_only_weak_names_across_nested_roots() {
    let _guard = serial();
    for other in ["École", "ÉCOLE", "E\u{301}COLE"] {
        let (_temp, home) = fake_home();
        let app = home.join("Applications/First.app");
        make_app(&app, "org.first.editor", "École", 4);
        make_app(
            &home.join("SharedApps/Utilities/Second.APP"),
            "org.second.editor",
            other,
            4,
        );
        mk(&home, "Library/Logs/École/data");
        mk(&home, "Library/Application Support/École/data");
        mk(&home, "Library/Logs/org.first.editor/data");
        mk(&home, "Library/Caches/org.first.editor/data");
        let scan = leftover_scan(&home, &app);
        assert_eq!(
            sorted_paths(&scan),
            [
                "~/Library/Caches/org.first.editor",
                "~/Library/Logs/org.first.editor"
            ],
            "{other:?}"
        );
        assert!(!scan.issues.is_empty());
    }
}

#[test]
fn cross_owner_late_arrival_refuses_full_batch_before_first_move() {
    let _guard = serial();
    for mode in [
        DisposalMode::Trash,
        DisposalMode::Delete,
        DisposalMode::SecureDelete,
    ] {
        let (_temp, home) = fake_home();
        std::fs::create_dir(home.join(".Trash")).unwrap();
        let app = gone_app(&home, "com.fixture.editor", "École");
        let other = home.join("SharedApps/Studio.app");
        make_app(&other, "com.other.editor", "Different", 2);
        mk(&home, "Library/Logs/École/user");
        mk(&home, "Library/Caches/com.fixture.editor/user");
        let scan = leftover_scan(&home, &app);
        assert_eq!(scan.items.len(), 2);
        let strong = scan
            .items
            .iter()
            .position(|row| row.path.contains("/Caches/"))
            .unwrap();
        std::fs::rename(app, home.join("MovedAside.app")).unwrap();
        make_app(&other, "com.other.editor", "E\u{301}COLE", 2);
        let error = apps_cmd::clean_app_leftovers_with_mode(
            scan.state_id,
            &[strong, 1 - strong],
            Some(mode),
        )
        .expect_err("a new owner must abort the entire preflight");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(home.join("Library/Logs/École/user").is_file());
        assert!(
            home.join("Library/Caches/com.fixture.editor/user")
                .is_file()
        );
    }
}

#[test]
fn cross_owner_unreadable_bundle_disables_only_name_ownership() {
    let _guard = serial();
    let (_temp, home) = fake_home();
    let app = gone_app(&home, "com.fixture.editor", "Notebook");
    write(
        &home.join("SharedApps/Unreadable.app/Contents/Info.plist"),
        b"not a plist",
    );
    mk(&home, "Library/Logs/Notebook/user");
    mk(&home, "Library/Application Support/com.fixture.editor/user");
    let scan = leftover_scan(&home, &app);
    assert_eq!(
        sorted_paths(&scan),
        ["~/Library/Application Support/com.fixture.editor"]
    );
    assert!(!scan.issues.is_empty());
}

#[test]
fn cross_owner_late_distinct_folder_spelling_invalidates_name_proof() {
    let _guard = serial();
    let (_temp, home) = fake_home();
    std::fs::create_dir(home.join(".Trash")).unwrap();
    let app = gone_app(&home, "com.fixture.editor", "Notebook");
    mk(&home, "Library/Logs/Notebook/user");
    let scan = leftover_scan(&home, &app);
    assert_eq!(scan.items.len(), 1);
    std::fs::rename(app, home.join("MovedAside.app")).unwrap();
    match std::fs::create_dir(home.join("Library/Logs/NOTEBOOK")) {
        Ok(()) => {
            let err = apps_cmd::clean_app_leftovers_with_mode(
                scan.state_id,
                &[0],
                Some(DisposalMode::Delete),
            )
            .expect_err("ambiguous spelling must refuse");
            assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
            assert!(home.join("Library/Logs/Notebook/user").is_file());
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn cross_owner_name_claim_never_overrides_exact_bundle_identifier() {
    let _guard = serial();
    let (_temp, home) = fake_home();
    let app = gone_app(&home, "org.first.editor", "org.first.editor");
    make_app(
        &home.join("SharedApps/SameName.app"),
        "org.second.editor",
        "ORG.FIRST.EDITOR",
        4,
    );
    mk(&home, "Library/Logs/org.first.editor/user");
    assert_eq!(
        sorted_paths(&leftover_scan(&home, &app)),
        ["~/Library/Logs/org.first.editor"]
    );
}

#[test]
fn cross_owner_second_label_is_deny_only_even_when_not_primary_display_name() {
    let _guard = serial();
    let (_temp, home) = fake_home();
    let app = gone_app(&home, "org.first.editor", "Straße");
    let other = home.join("SharedApps/Second.app/Contents/Info.plist");
    let xml = plist_xml("org.second.editor", "STRASSE").replace(
        "</dict>",
        "<key>CFBundleDisplayName</key><string>Studio</string></dict>",
    );
    write(&other, xml.as_bytes());
    mk(&home, "Library/Application Support/Straße/user");
    mk(&home, "Library/Logs/org.first.editor/user");
    assert_eq!(
        sorted_paths(&leftover_scan(&home, &app)),
        ["~/Library/Logs/org.first.editor"]
    );
}
