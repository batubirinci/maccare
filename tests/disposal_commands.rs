//! Temizlik komutlarında silme biçimi ve Çöp'ü boşaltma. Yalnız tempdir ve
//! sahte HOME; `.Trash` bilerek yok bırakılan testler kalıcı biçimin Çöp'e hiç
//! dokunmadığını kanıtlar. `LAST_SCAN` küreseli yalnız bir testte kullanılır.
#![allow(dead_code)]

#[path = "../src/cleanup.rs"]
mod cleanup;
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
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, atomic::AtomicBool},
};

use model::DisposalMode;
use tauri_commands::{
    disk_map as disk_cmd, folders as folders_cmd, quick as quick_cmd, system as system_cmd,
};

/// Disk Haritası yalnız son iki taramayı tutar; paralel testler birbirinin
/// durumunu düşürmesin diye sıraya girer.
fn disk_map_serial() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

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
    let cache = home.join("Library/Caches/com.ornek.app/old.bin");
    support::own_cache_of(&cache);
    write(&cache, &[1u8; 64]);
    age_days(&cache, 30);

    quick_cmd::start_quick_scan_at(&home).unwrap();
    let report =
        quick_cmd::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Delete))
            .unwrap();

    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert_eq!(report.freed_bytes, 64);
    assert!(!cache.exists());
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
    let _serial = disk_map_serial();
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
    let statistics = persistence::LocalStore::for_home(&home)
        .unwrap()
        .load_statistics()
        .value;
    assert_eq!(
        statistics.history.last().map(|entry| entry.disposal),
        Some(DisposalMode::Delete),
        "Hızlı Temizlik dışı yol da biçimi kaydeder"
    );
}

#[test]
fn disk_map_secure_delete_refuses_hard_linked_file() {
    let _serial = disk_map_serial();
    let (_guard, home) = home();
    write(&home.join("Downloads/x.bin"), &[3u8; 4096]);
    fs::hard_link(home.join("Downloads/x.bin"), home.join("other.bin")).unwrap();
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
        &[vec!["x.bin".to_owned()]],
        DisposalMode::SecureDelete,
    )
    .unwrap();

    assert_eq!(report.moved_count, 0);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.contains("başka bağlantıları var")),
        "{:?}",
        report.issues
    );
    assert_eq!(fs::read(home.join("Downloads/x.bin")).unwrap(), [3u8; 4096]);
}

#[test]
fn browser_delete_mode_needs_no_trash() {
    let (_guard, home) = home();
    let history = home.join("Library/Application Support/Google/Chrome/Default/History");
    write(&history, &[7u8; 512]);
    let scan = tauri_commands::browser::scan_browser_at(&home).unwrap();
    let selection = scan
        .entries
        .iter()
        .map(|entry| tauri_commands::browser::BrowserSelectionDto {
            browser: entry.browser.clone(),
            profile: entry.profile.clone(),
            category: entry.category.clone(),
            path: entry.path.clone(),
        })
        .collect::<Vec<_>>();

    let report =
        tauri_commands::browser::clean_browser_with_mode(&home, &selection, DisposalMode::Delete)
            .unwrap();

    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert!(!history.exists());
    assert!(!home.join(".Trash").exists());
}

#[test]
fn photos_delete_mode_needs_no_trash() {
    let (_guard, home) = home();
    let downloads = home.join("Downloads");
    fs::create_dir_all(&downloads).unwrap();
    let image = image::DynamicImage::ImageLuma8(image::ImageBuffer::from_fn(64, 64, |x, y| {
        image::Luma([if (x / 8 + y / 8) % 2 == 0 { 0 } else { 255 }])
    }));
    image
        .save_with_format(downloads.join("a.png"), image::ImageFormat::Png)
        .unwrap();
    let scan = folders_cmd::scan_photos_at(&home, &home).unwrap();

    let report = folders_cmd::clean_photos_with_mode(
        &home,
        &home,
        scan.state_id,
        &[0],
        DisposalMode::Delete,
    )
    .unwrap();

    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert!(!downloads.join("a.png").exists());
    assert!(!home.join(".Trash").exists());
}

#[test]
fn leftovers_delete_mode_needs_no_trash() {
    let (_guard, home) = home();
    let app = home.join("Applications/Foo Bar.app");
    write(
        &app.join("Contents/Info.plist"),
        br#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>com.vendor.FooBar</string>
<key>CFBundleName</key><string>Foo Bar</string>
</dict></plist>"#,
    );
    write(&home.join("Library/Caches/com.vendor.FooBar/c.bin"), b"1");
    let apps = tauri_commands::apps::app_roots(&home);
    let scan =
        tauri_commands::apps::scan_app_leftovers_at(&home, &apps, &app.display().to_string())
            .unwrap();
    fs::remove_dir_all(&app).unwrap();
    let indexes: Vec<usize> = scan.items.iter().map(|item| item.index).collect();

    let report = tauri_commands::apps::clean_app_leftovers_with_mode(
        scan.state_id,
        &indexes,
        Some(DisposalMode::Delete),
    )
    .unwrap();

    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert!(!home.join("Library/Caches/com.vendor.FooBar").exists());
    assert!(!home.join(".Trash").exists());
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

#[test]
fn disk_map_refuses_parent_of_protected_tree_in_every_mode() {
    let _serial = disk_map_serial();
    for mode in [DisposalMode::Delete, DisposalMode::Trash] {
        let (_guard, home) = home();
        fs::create_dir(home.join(".Trash")).unwrap();
        let kept = home.join("Library/Application Support/MacCare/preferences.toml");
        write(&kept, b"keep");
        write(&home.join("Library/Application Support/Other/x.bin"), b"x");
        let dto = disk_cmd::scan_disk_map_at(
            &home,
            Path::new("Library"),
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();

        let report = disk_cmd::trash_disk_map_items_with_mode(
            &home,
            dto.scan_id,
            &[vec!["Application Support".to_owned()]],
            mode,
        )
        .unwrap();

        assert_eq!(report.moved_count, 0, "{mode:?}: {:?}", report.issues);
        assert!(
            report
                .issues
                .iter()
                .any(|issue| issue.contains("korunan konum")),
            "{mode:?}: {:?}",
            report.issues
        );
        assert_eq!(fs::read(&kept).unwrap(), b"keep", "{mode:?}");
        assert!(
            home.join("Library/Application Support/Other/x.bin")
                .exists()
        );
    }
}

/// Ev, tempdir'in içindeki `u` klasörüdür; böylece evin üstü ve kardeşi de
/// yalnız bu testin geçici klasörüdür.
fn nested_home() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let base = guard.path().canonicalize().unwrap();
    let home = base.join("u");
    fs::create_dir_all(home.join(".Trash")).unwrap();
    write(&home.join(".ssh/id_rsa"), b"key");
    write(&home.join("Library/Keychains/login.keychain-db"), b"kc");
    write(&home.join("Downloads/free.bin"), b"free");
    (guard, base, home)
}

fn seg(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| (*part).to_owned()).collect()
}

/// Seçimlerin hepsi "korunan konum" ile reddedilmeli ve dosyalar yerinde kalmalı.
fn assert_refused(home: &Path, root: &Path, selections: &[Vec<String>]) {
    for mode in [DisposalMode::Delete, DisposalMode::Trash] {
        let dto = disk_cmd::scan_disk_map_at(home, root, &AtomicBool::new(false), |_| {}).unwrap();
        let report =
            disk_cmd::trash_disk_map_items_with_mode(home, dto.scan_id, selections, mode).unwrap();
        assert_eq!(report.moved_count, 0, "{mode:?}: {:?}", report.issues);
        assert_eq!(
            report
                .issues
                .iter()
                .filter(|issue| issue.contains("korunan konum"))
                .count(),
            selections.len(),
            "{mode:?}: {:?}",
            report.issues
        );
        assert_eq!(fs::read(home.join(".ssh/id_rsa")).unwrap(), b"key");
        assert_eq!(
            fs::read(home.join("Library/Keychains/login.keychain-db")).unwrap(),
            b"kc"
        );
    }
}

#[test]
fn disk_map_root_above_home_protects_home_and_its_trees() {
    let _serial = disk_map_serial();
    let (_guard, base, home) = nested_home();

    assert_refused(
        &home,
        &base,
        &[
            seg(&["u"]),
            seg(&["u", ".ssh"]),
            seg(&["u", "Library", "Keychains"]),
            seg(&["u", "Library"]),
            seg(&["u", ".Trash"]),
        ],
    );

    let dto = disk_cmd::scan_disk_map_at(&home, &base, &AtomicBool::new(false), |_| {}).unwrap();
    let report = disk_cmd::trash_disk_map_items_with_mode(
        &home,
        dto.scan_id,
        &[seg(&["u", "Downloads", "free.bin"])],
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
}

#[test]
fn disk_map_root_inside_home_with_other_spelling_keeps_protection() {
    let _serial = disk_map_serial();
    let (_guard, _base, home) = nested_home();
    // Aynı Data birimine firmlink'siz ikinci yazım (sembolik bağlantı yok).
    let alias = Path::new("/System/Volumes/Data").join(home.strip_prefix("/").unwrap());
    let same = |a: &Path, b: &Path| {
        use std::os::unix::fs::MetadataExt as _;
        match (fs::symlink_metadata(a), fs::symlink_metadata(b)) {
            (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
            _ => false,
        }
    };
    if !same(&alias, &home) {
        eprintln!("atlandı: {} ev ile aynı klasör değil", alias.display());
        return;
    }

    assert_refused(
        &home,
        &alias.join("Library"),
        &[
            seg(&["Keychains"]),
            seg(&["Keychains", "login.keychain-db"]),
        ],
    );
}

#[test]
fn scope_locates_home_under_volume_root_by_identity() {
    let (_guard, base, home) = nested_home();
    let (_, home_chain) = scanner::open_verified_chain(&home).unwrap();
    let locate = |root: &Path| {
        disk_cmd::Scope::locate(
            &home_chain,
            &scanner::selected::SelectedRoot::open(root).unwrap(),
        )
    };

    let above = locate(&base);
    assert!(above.is_protected(&seg(&["u", "Library", "Keychains", "x"])));
    assert!(!above.is_protected(&seg(&["u", "Downloads", "free.bin"])));
    assert!(!locate(&base.join("u/Downloads")).is_protected(&seg(&["free.bin"])));

    // Firmlink: `/System/Volumes/Data` ne evin yol yürüyüşünde ne de `..`
    // zincirinde görünür; yalnız açılıp kimlikle yerleştirilir (taranmaz).
    let data = Path::new("/System/Volumes/Data");
    if !home.starts_with("/private") || !data.is_dir() {
        eprintln!("atlandı: Data birimi yok");
        return;
    }
    let mut via_data: Vec<String> = home
        .components()
        .skip(1)
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    let scope = locate(data);
    assert!(scope.is_protected(&via_data), "ev klasörü");
    assert!(scope.is_protected(&via_data[..2]), "eve giden zincir");
    via_data.push(".ssh".to_owned());
    assert!(scope.is_protected(&via_data));
    via_data.pop();
    via_data.extend(seg(&["Downloads", "free.bin"]));
    assert!(!scope.is_protected(&via_data));
}

/// Dosya sistemi büyük-küçük harf duyarsız mı (APFS varsayılanı)?
fn case_insensitive(path: &Path) -> bool {
    let upper = path.with_file_name(
        path.file_name()
            .unwrap()
            .to_string_lossy()
            .to_ascii_uppercase(),
    );
    upper != path && upper.is_dir()
}

#[test]
fn disk_map_protection_ignores_letter_case() {
    let _serial = disk_map_serial();
    let (_guard, base, home) = nested_home();
    if !case_insensitive(&home) {
        eprintln!("atlandı: dosya sistemi harf duyarlı");
        return;
    }

    // Kök, `Library`'nin küçük harf yazımı.
    assert_refused(&home, &home.join("library"), &[seg(&["Keychains"])]);
    // HOME diskteki addan farklı harfle: ev klasörü yine korunur.
    let home_upper = base.join("U");
    assert_refused(
        &home_upper,
        &base,
        &[seg(&["u"]), seg(&["u", ".ssh"]), seg(&["u", "Library"])],
    );
}

#[test]
fn disk_map_root_beside_home_stays_cleanable() {
    let _serial = disk_map_serial();
    let (_guard, base, home) = nested_home();
    write(&base.join("Shared/x.bin"), b"x");
    let dto =
        disk_cmd::scan_disk_map_at(&home, &base.join("Shared"), &AtomicBool::new(false), |_| {})
            .unwrap();
    assert!(dto.writable);

    let report = disk_cmd::trash_disk_map_items_with_mode(
        &home,
        dto.scan_id,
        &[seg(&["x.bin"])],
        DisposalMode::Delete,
    )
    .unwrap();

    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert!(!base.join("Shared/x.bin").exists());
}

#[test]
fn empty_trash_removes_contents_and_keeps_folder() {
    let (_guard, home) = home();
    write(&home.join(".Trash/a.bin"), &[1u8; 10]);
    write(&home.join(".Trash/folder/b.bin"), &[1u8; 5]);
    write(&home.join("outside/keep.txt"), b"keep");
    std::os::unix::fs::symlink(home.join("outside"), home.join(".Trash/link")).unwrap();

    let report = system_cmd::empty_trash_at(&home, false).unwrap();

    assert_eq!(report.removed_count, 3, "{:?}", report.issues);
    assert_eq!(report.freed_bytes, 15);
    assert!(home.join(".Trash").is_dir(), ".Trash klasörü kalmalı");
    assert_eq!(fs::read_dir(home.join(".Trash")).unwrap().count(), 0);
    assert_eq!(fs::read(home.join("outside/keep.txt")).unwrap(), b"keep");
}

#[test]
fn empty_trash_without_full_disk_access_changes_nothing() {
    if unsafe { libc::geteuid() } == 0 {
        return; // root izin bitlerini aşar
    }
    let (_guard, home) = home();
    write(&home.join(".Trash/a.bin"), b"x");
    fs::set_permissions(home.join(".Trash"), fs::Permissions::from_mode(0o300)).unwrap();

    let error = system_cmd::empty_trash_at(&home, false).unwrap_err();

    fs::set_permissions(home.join(".Trash"), fs::Permissions::from_mode(0o755)).unwrap();
    assert!(error.to_string().contains("Tam Disk Erişimi"), "{error}");
    assert!(home.join(".Trash/a.bin").exists());
}

#[test]
fn empty_trash_skips_a_failing_entry_and_reports_it() {
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let (_guard, home) = home();
    write(&home.join(".Trash/ok.bin"), &[1u8; 4]);
    write(&home.join(".Trash/locked/inner.bin"), b"x");
    // 0o500 (salt okunur) klasörün yazma biti artık açılıp silinir (P20-B7); girilemeyen
    // (0o000) klasör ise ön denetimde reddedilir ve öteki girdiler yine silinir.
    fs::set_permissions(
        home.join(".Trash/locked"),
        fs::Permissions::from_mode(0o000),
    )
    .unwrap();

    let report = system_cmd::empty_trash_at(&home, false).unwrap();

    fs::set_permissions(
        home.join(".Trash/locked"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    assert_eq!(report.removed_count, 1, "{:?}", report.issues);
    assert_eq!(report.freed_bytes, 4);
    assert_eq!(report.issues.len(), 1, "{:?}", report.issues);
    assert!(
        report.issues[0].starts_with("locked: "),
        "{:?}",
        report.issues
    );
    assert!(report.issues[0].contains("hiçbir şey silinmedi"));
    assert!(home.join(".Trash/locked/inner.bin").exists());
    assert!(!home.join(".Trash/ok.bin").exists());
}

#[test]
fn empty_trash_without_a_trash_folder_has_nothing_to_do() {
    let (_guard, home) = home();

    let report = system_cmd::empty_trash_at(&home, false).unwrap();

    assert_eq!(report.removed_count, 0);
    assert_eq!(report.freed_bytes, 0);
    assert!(report.issues.is_empty());
}

#[test]
fn empty_trash_refuses_a_symlinked_trash_folder() {
    let (_guard, home) = home();
    write(&home.join("elsewhere/keep.txt"), b"keep");
    std::os::unix::fs::symlink(home.join("elsewhere"), home.join(".Trash")).unwrap();

    let error = system_cmd::empty_trash_at(&home, false).unwrap_err();

    assert!(error.to_string().contains("Çöp Sepeti"), "{error}");
    assert_eq!(fs::read(home.join("elsewhere/keep.txt")).unwrap(), b"keep");
}

#[test]
fn trash_on_another_device_than_home_is_refused() {
    // Gerçek bir bağlama yapılamaz; kapı saf karşılaştırma olarak sınanır
    // (open_trash aynı işlevi çağırır, mevcut testler aynı aygıtta geçer).
    assert!(scanner::trash_probe::require_same_device(7, 7).is_ok());
    let error = scanner::trash_probe::require_same_device(7, 8).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    assert!(error.to_string().contains("başka bir diskte"), "{error}");
}

/// K9 izin penceresinin yoklaması: yalnız `~/.Trash`'in açılıp açılamadığına
/// bakar; hiçbir şeyi listelemez, taşımaz ya da silmez. Çöp yoksa kapı da yok.
#[test]
fn full_disk_access_probe_is_read_only() {
    let (_guard, home) = home();
    assert!(
        system_cmd::full_disk_access_at(&home).unwrap(),
        "Çöp yok: izin sorunu yok"
    );
    write(&home.join(".Trash/a.bin"), b"x");
    assert!(system_cmd::full_disk_access_at(&home).unwrap());
    if unsafe { libc::geteuid() } != 0 {
        fs::set_permissions(home.join(".Trash"), fs::Permissions::from_mode(0o300)).unwrap();
        let denied = system_cmd::full_disk_access_at(&home).unwrap();
        fs::set_permissions(home.join(".Trash"), fs::Permissions::from_mode(0o755)).unwrap();
        assert!(!denied, "okunamayan Çöp: izin yok");
    }
    assert_eq!(
        fs::read(home.join(".Trash/a.bin")).unwrap(),
        b"x",
        "dokunulmaz"
    );
}

/// Arayüz `defaultDisposal` göndermezse Çöp Sepeti; seçilen biçim DTO →
/// `preferences.toml` → DTO yolunda (`to_preferences` / `From<&Preferences>`)
/// aynen geri gelir.
#[test]
fn preferences_dto_maps_default_disposal_both_ways() {
    use tauri_commands::prefs as prefs_cmd;
    let (_guard, home) = home();
    let mut json = serde_json::to_value(prefs_cmd::get_preferences_at(&home).unwrap()).unwrap();
    assert_eq!(json["defaultDisposal"], "Trash");
    json.as_object_mut().unwrap().remove("defaultDisposal");
    let legacy: prefs_cmd::PreferencesDto = serde_json::from_value(json).unwrap();
    assert_eq!(legacy.default_disposal, DisposalMode::Trash);

    let mut dto = legacy;
    dto.default_disposal = DisposalMode::SecureDelete;
    prefs_cmd::save_preferences_at(&home, &dto).unwrap();
    assert_eq!(
        prefs_cmd::get_preferences_at(&home)
            .unwrap()
            .default_disposal,
        DisposalMode::SecureDelete
    );
}

/// Günlükteki "İşlem Türü" ekranın adıdır (P14-E14): Çift Dosyalar, Fotoğraflar ve Disk Haritası
/// "Seçilen Klasör", Tarayıcı temizliği "Hızlı Temizlik" diye yazılmaz.
fn last_operation(home: &Path) -> String {
    quick_cmd::get_statistics_at(home)
        .unwrap()
        .history
        .first()
        .map(|item| item.operation.clone())
        .expect("günlükte satır olmalı")
}

#[test]
fn history_names_the_browser_screen_for_browser_cleanups() {
    let (_guard, home) = home();
    write(
        &home.join("Library/Application Support/Google/Chrome/Default/History"),
        &[7u8; 512],
    );
    let scan = tauri_commands::browser::scan_browser_at(&home).unwrap();
    let selection = scan
        .entries
        .iter()
        .map(|entry| tauri_commands::browser::BrowserSelectionDto {
            browser: entry.browser.clone(),
            profile: entry.profile.clone(),
            category: entry.category.clone(),
            path: entry.path.clone(),
        })
        .collect::<Vec<_>>();
    tauri_commands::browser::clean_browser_with_mode(&home, &selection, DisposalMode::Delete)
        .unwrap();
    assert_eq!(last_operation(&home), "Tarayıcı Temizliği");
}

#[test]
fn history_names_the_duplicates_screen() {
    let (_guard, home) = home();
    write(&home.join("Downloads/a.txt"), &[9u8; 1_100_000]);
    write(&home.join("Downloads/b.txt"), &[9u8; 1_100_000]);
    let scan = folders_cmd::scan_duplicates_at(&home, &home.join("Downloads")).unwrap();
    let selection = vec![folders_cmd::DuplicateCleanSelection {
        group_index: 0,
        keep_index: 0,
        remove_indexes: vec![1],
    }];
    folders_cmd::clean_duplicates_with_mode(
        &home,
        &home,
        scan.state_id,
        &selection,
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(last_operation(&home), "Çift Dosyalar");
}

#[test]
fn history_names_the_photos_screen() {
    let (_guard, home) = home();
    let downloads = home.join("Downloads");
    fs::create_dir_all(&downloads).unwrap();
    let image = image::DynamicImage::ImageLuma8(image::ImageBuffer::from_fn(64, 64, |x, y| {
        image::Luma([if (x / 8 + y / 8) % 2 == 0 { 0 } else { 255 }])
    }));
    image
        .save_with_format(downloads.join("a.png"), image::ImageFormat::Png)
        .unwrap();
    let scan = folders_cmd::scan_photos_at(&home, &home).unwrap();
    folders_cmd::clean_photos_with_mode(&home, &home, scan.state_id, &[0], DisposalMode::Delete)
        .unwrap();
    assert_eq!(last_operation(&home), "Fotoğraflar");
}

#[test]
fn history_names_the_disk_map_screen() {
    let _serial = disk_map_serial();
    let (_guard, home) = home();
    write(&home.join("Downloads/sub/x.bin"), &[1u8; 300]);
    let dto = disk_cmd::scan_disk_map_at(
        &home,
        Path::new("Downloads"),
        &AtomicBool::new(false),
        |_| {},
    )
    .unwrap();
    disk_cmd::trash_disk_map_items_with_mode(
        &home,
        dto.scan_id,
        &[vec!["sub".to_owned()]],
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(last_operation(&home), "Disk Haritası");
}

#[test]
fn system_location_cleanups_have_their_own_operation_name() {
    assert_eq!(
        persistence::OperationKind::SystemLocations.title(),
        "Sistem Konumları"
    );
}
