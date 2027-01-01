//! `~/Library/Caches` klasör klasör: her klasör bir satırdır, MacCare'in tanımadığı klasör işaretsiz
//! gelir ve adı verilmeden temizlenmez. Yalnız geçici klasör ve sahte Çöp Sepeti kullanır; testler
//! küresel tarama durumuna dokunduğu için sıralıdır.
#![allow(dead_code)]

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
#[path = "support/mod.rs"]
mod support;
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[path = "../src/tauri_commands/mod.rs"]
mod tauri_commands;
#[path = "../src/theme.rs"]
mod theme;

use std::{
    ffi::CString,
    fs,
    os::unix::{
        ffi::OsStringExt,
        fs::{PermissionsExt, symlink},
    },
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, atomic::AtomicBool},
    time::{Duration, SystemTime},
};

use model::DisposalMode;
use support::install_app;
use tauri_commands::quick::{
    self, CacheFolderDto, CleanReportDto, QuickScanResultDto, perform_quick_clean_for,
};

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Boş bir ev: sahte Çöp Sepeti ve önbellek klasörü.
fn empty_home() -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    fs::create_dir_all(home.join(".Trash")).unwrap();
    fs::create_dir_all(home.join("Library/Caches")).unwrap();
    (guard, home)
}

const fn days(count: u64) -> Duration {
    Duration::from_secs(count * 86_400)
}

/// Testlerin saati gerçek saatten ileridir. Dosyanın diske konduğu an geriye alınamaz; saat ileride
/// olunca o an eskide kalır ve yaşı yalnız `cached`in verdiği değişiklik tarihi belirler.
fn later() -> SystemTime {
    SystemTime::now() + days(1_000)
}

/// Önbellekte bu tarihte değişmiş dosya.
fn cached_on(home: &Path, path: &str, bytes: usize, modified: SystemTime) -> PathBuf {
    let file = home.join("Library/Caches").join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, vec![7u8; bytes]).unwrap();
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    file
}

/// Önbellekte `age` gün önce değişmiş dosya.
fn cached(home: &Path, path: &str, bytes: usize, age: u64) -> PathBuf {
    let modified = later() - days(age) - Duration::from_secs(60);
    cached_on(home, path, bytes, modified)
}

fn scan_at(home: &Path, now: SystemTime) -> QuickScanResultDto {
    let apps = [home.join("Applications")];
    quick::start_quick_scan_with(home, &apps, now, &AtomicBool::new(false), |_| {}).unwrap()
}

fn scan(home: &Path) -> QuickScanResultDto {
    scan_at(home, later())
}

fn row<'a>(scan: &'a QuickScanResultDto, key: &str) -> &'a CacheFolderDto {
    scan.cache_folders
        .iter()
        .find(|row| row.key == key)
        .unwrap_or_else(|| panic!("{key} satırı yok: {:?}", scan.cache_folders))
}

fn keys(scan: &QuickScanResultDto) -> Vec<&str> {
    let mut keys: Vec<&str> = scan
        .cache_folders
        .iter()
        .map(|row| row.key.as_str())
        .collect();
    keys.sort_unstable();
    keys
}

/// Önbellek kategorisini temizler; `rows` yoksa arayüzün işaretli getirdikleri gider.
fn clean_in(
    scan: &QuickScanResultDto,
    rows: Option<&[&str]>,
    mode: DisposalMode,
) -> CleanReportDto {
    let rows = rows.map(|rows| rows.iter().map(|row| (*row).to_owned()).collect::<Vec<_>>());
    perform_quick_clean_for(
        Some(scan.state_id),
        &["Caches".to_owned()],
        rows.as_deref(),
        Some(mode),
    )
    .unwrap()
}

fn clean(scan: &QuickScanResultDto, rows: Option<&[&str]>) -> CleanReportDto {
    clean_in(scan, rows, DisposalMode::Trash)
}

/// Sahte Çöp Sepeti'ne `leaf` adıyla taşınmış öğe.
fn in_trash(home: &Path, leaf: &str) -> PathBuf {
    let found: Vec<PathBuf> = fs::read_dir(home.join(".Trash"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with(&format!("-{leaf}"))
        })
        .collect();
    assert_eq!(found.len(), 1, "Çöp Sepeti'nde bir {leaf}: {found:?}");
    found[0].clone()
}

#[test]
fn every_folder_is_one_row_named_after_its_owner() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    install_app(&home, "Vendor Tool", "com.vendor.tool");
    cached(&home, "com.vendor.tool/a.bin", 1_000, 30);
    cached(&home, "com.vendor.tool/alt/b.bin", 500, 30);
    cached(&home, "com.vendor.tool.ShipIt/update.zip", 200, 30);
    cached(&home, "vendor tool/c.bin", 300, 30);
    cached(&home, "com.apple.helpd/d.bin", 400, 30);
    cached(&home, "CocoaPods/Pods/e.bin", 600, 30);
    cached(&home, "yedeklerim/rapor.pages", 700, 30);
    cached(&home, "com.removed.app/f.bin", 800, 30);
    cached(&home, "dosya.bin", 900, 30);

    let scan = scan(&home);
    assert!(scan.issues.is_empty(), "{:?}", scan.issues);
    let owner = |key: &str| row(&scan, key).owner.as_deref();
    assert_eq!(owner("com.vendor.tool"), Some("Vendor Tool"));
    assert_eq!(owner("com.vendor.tool.ShipIt"), Some("Vendor Tool"));
    assert_eq!(owner("vendor tool"), Some("Vendor Tool"));
    assert_eq!(owner("com.apple.helpd"), Some("Apple"));
    assert_eq!(owner("CocoaPods"), Some("CocoaPods"));
    assert_eq!(owner("yedeklerim"), None, "tanınmaz: işaretsiz gelir");
    assert_eq!(owner("com.removed.app"), None, "uygulaması kaldırılmış");
    assert_eq!(owner("."), None, "klasör dışındaki dosya");
    assert_eq!(scan.cache_folders.len(), 8);

    let tool = row(&scan, "com.vendor.tool");
    assert_eq!((tool.file_count, tool.total_bytes), (2, 1_500));
    assert_eq!(tool.path, "~/Library/Caches/com.vendor.tool");
    assert!(!tool.whole, "uygulamanın yalnız eski dosyaları gider");
    let pods = row(&scan, "CocoaPods");
    assert!(pods.whole);
    assert_eq!(pods.unchanged_days, Some(30));
    assert!(row(&scan, "yedeklerim").whole);
    assert!(!row(&scan, ".").whole);
    assert_eq!(scan.minimum_age_days, 7);

    // Satırların toplamı kategorinin toplamıdır; bütün klasör bir öğedir.
    let caches = &scan.categories[0];
    assert_eq!(caches.category, "Caches");
    let bytes: u64 = scan.cache_folders.iter().map(|row| row.total_bytes).sum();
    assert_eq!((caches.total_bytes, scan.total_bytes), (bytes, bytes));
    assert_eq!(
        caches.item_count, 9,
        "6 eski dosya, 3 bütün klasör: {caches:?}"
    );
    assert_eq!(scan.total_items, 9);
}

#[test]
fn a_folder_nobody_owns_stays_until_the_user_names_it() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    install_app(&home, "Vendor Tool", "com.vendor.tool");
    let app_file = cached(&home, "com.vendor.tool/a.bin", 1_000, 30);
    let mine = cached(&home, "yedeklerim/2024/rapor.pages", 700, 300);
    cached(&home, "yedeklerim/liste.txt", 50, 90);
    let loose = cached(&home, "dosya.bin", 900, 30);
    let scan = scan(&home);

    let first = clean(&scan, None);
    assert_eq!((first.moved_count, first.freed_bytes), (1, 1_000));
    assert!(!app_file.exists());
    assert!(mine.is_file() && loose.is_file(), "{first:?}");

    // Aynı tarama: seçilmeyen satırlar temizlenebilir kalır ve klasör bütün olarak gider.
    let second = clean(&scan, Some(&["yedeklerim"]));
    assert_eq!((second.moved_count, second.failed_count), (1, 0));
    assert_eq!(second.freed_bytes, 750);
    assert!(!home.join("Library/Caches/yedeklerim").exists());
    let moved = in_trash(&home, "yedeklerim");
    assert!(moved.join("2024/rapor.pages").is_file());
    assert!(moved.join("liste.txt").is_file());
    assert!(loose.is_file());

    let third = clean(&scan, Some(&["."]));
    assert_eq!(third.moved_count, 1, "{third:?}");
    assert!(!loose.exists());
}

#[test]
fn an_empty_choice_takes_nothing_and_keeps_the_scan() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    install_app(&home, "Vendor Tool", "com.vendor.tool");
    let file = cached(&home, "com.vendor.tool/a.bin", 1_000, 30);
    let scan = scan(&home);
    assert_eq!(clean(&scan, Some(&[])).moved_count, 0);
    assert!(file.is_file());
    assert_eq!(clean(&scan, Some(&["com.vendor.tool"])).moved_count, 1);
    assert!(!file.exists());
}

#[test]
fn an_installed_apps_folder_keeps_its_recent_files() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    install_app(&home, "Vendor Tool", "com.vendor.tool");
    let old = cached(&home, "com.vendor.tool/old.bin", 1_000, 30);
    let recent = cached(&home, "com.vendor.tool/recent.bin", 400, 1);
    let scan = scan(&home);
    assert_eq!(row(&scan, "com.vendor.tool").file_count, 1);
    assert_eq!(clean(&scan, None).moved_count, 1);
    assert!(!old.exists() && recent.is_file());
}

#[test]
fn a_tool_folder_goes_whole_or_not_at_all() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    cached(&home, "CocoaPods/Pods/Alamofire/a.swift", 1_000, 30);
    cached(
        &home,
        "CocoaPods/Pods/Specs/Alamofire.podspec.json",
        100,
        30,
    );
    cached(&home, "org.swift.swiftpm/repositories/old.pack", 500, 30);
    let used = cached(&home, "org.swift.swiftpm/repositories/new.pack", 500, 2);
    let scan = scan(&home);

    // Araç klasörü bu hafta kullandı: eski dosyası tek başına alınmaz, klasör listelenmez.
    assert_eq!(keys(&scan), ["CocoaPods"]);
    let report = clean(&scan, None);
    assert_eq!((report.moved_count, report.freed_bytes), (1, 1_100));
    assert!(
        in_trash(&home, "CocoaPods")
            .join("Pods/Specs/Alamofire.podspec.json")
            .is_file()
    );
    assert!(used.is_file());
    assert!(used.with_file_name("old.pack").is_file());
}

#[test]
fn a_recently_changed_folder_nobody_owns_is_not_listed() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    cached(&home, "yedeklerim/eski.pages", 1_000, 300);
    cached(&home, "yedeklerim/derin/yeni.pages", 10, 1);
    // Finder'ın görünüm dosyası kullanım sayılmaz.
    cached(&home, "arsiv/eski.pages", 1_000, 300);
    cached(&home, "arsiv/.DS_Store", 10, 0);
    cached(&home, ".DS_Store", 10, 30);
    fs::create_dir_all(home.join("Library/Caches/bos/alt")).unwrap();
    let scan = scan(&home);
    assert_eq!(keys(&scan), ["arsiv"], "{:?}", scan.cache_folders);
    assert_eq!(row(&scan, "arsiv").unchanged_days, Some(300));
}

/// Taşınan, kopyalanan ve arşivden açılan dosya eski değişiklik tarihini korur.
#[test]
fn a_file_put_there_today_makes_its_folder_new() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    let long_ago = SystemTime::now() - days(300);
    cached_on(&home, "yedeklerim/eski.pages", 1_000, long_ago);
    cached_on(&home, "node-gyp/22/include/node.h", 500, long_ago);
    let put = SystemTime::now();

    let today = scan_at(&home, put);
    assert!(today.cache_folders.is_empty(), "{:?}", today.cache_folders);

    let month_later = scan_at(&home, put + days(30));
    assert_eq!(keys(&month_later), ["node-gyp", "yedeklerim"]);
    assert_eq!(row(&month_later, "yedeklerim").unchanged_days, Some(30));
}

#[test]
fn a_file_swapped_for_one_of_the_same_size_is_noticed() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    let now = SystemTime::now();
    cached_on(&home, "arsiv/a.bin", 1_000, now - days(100));
    let old = cached_on(&home, "arsiv/b.bin", 1_000, now - days(300));
    let scan = scan_at(&home, now + days(30));
    fs::remove_file(old).unwrap();
    let mine = cached_on(&home, "arsiv/tek-kopya.bin", 1_000, now - days(200));

    let report = clean(&scan, Some(&["arsiv"]));
    assert_eq!((report.moved_count, report.failed_count), (0, 1));
    assert!(mine.is_file());
}

#[test]
fn a_folder_that_changed_after_the_scan_is_left_alone() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    cached(&home, "yedeklerim/eski.pages", 1_000, 300);
    cached(&home, "arsiv/eski.pages", 1_000, 300);
    cached(&home, "gitti/eski.pages", 1_000, 300);
    let scan = scan(&home);
    // Eski tarihli bir dosya da sayılır: kopyalanan dosya tarihini korur.
    let added = cached(&home, "yedeklerim/sonradan.pages", 20, 500);
    // Kullanıcı karar vermek için klasörü Finder'da açar; bu bir değişiklik değildir.
    cached(&home, "arsiv/.DS_Store", 6_148, 0);
    fs::remove_dir_all(home.join("Library/Caches/gitti")).unwrap();

    let report = clean(&scan, Some(&["yedeklerim", "arsiv", "gitti"]));
    assert_eq!((report.moved_count, report.failed_count), (1, 1));
    assert_eq!(
        report.issues,
        ["yedeklerim: klasör taramadan sonra değişti; dokunulmadı, yeniden tarayın"]
    );
    assert!(added.is_file() && added.with_file_name("eski.pages").is_file());
    in_trash(&home, "arsiv");
}

#[test]
fn folders_of_other_screens_never_go_along_with_their_parent() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    let chrome = cached(&home, "Google/Chrome/Default/Cache/a", 1_000, 30);
    cached(&home, "Google/AndroidStudio2026.1/caches/b", 500, 30);
    let environment = cached(&home, "pypoetry/virtualenvs/p/pyvenv.cfg", 10, 300);
    cached(&home, "pypoetry/artifacts/c", 200, 30);
    cached(&home, "pypoetry/not.txt", 5, 30);
    let local_history = cached(&home, "JetBrains/IDEA/LocalHistory/d", 10, 300);
    let scan = scan(&home);
    assert_eq!(
        keys(&scan),
        [".", "Google/AndroidStudio2026.1", "pypoetry/artifacts"]
    );
    assert_eq!(
        row(&scan, "pypoetry/artifacts").owner.as_deref(),
        Some("Poetry")
    );
    assert_eq!(
        row(&scan, "Google/AndroidStudio2026.1").path,
        "~/Library/Caches/Google/AndroidStudio2026.1"
    );
    let report = clean(
        &scan,
        Some(&["Google/AndroidStudio2026.1", "pypoetry/artifacts"]),
    );
    assert_eq!((report.moved_count, report.failed_count), (2, 0));
    in_trash(&home, "AndroidStudio2026.1");
    assert!(chrome.is_file() && environment.is_file() && local_history.is_file());
}

fn exclude(home: &Path, paths: &[&str]) {
    let store = persistence::LocalStore::for_home(home).unwrap();
    let mut preferences = store.load_preferences().value;
    preferences.excluded_paths = paths.iter().map(|path| (*path).to_owned()).collect();
    store.save_preferences(&preferences).unwrap();
}

/// Soket ya da FIFO gibi özel dosya önbellek değildir: ne aday olur ne klasörün dosyası sayılır.
#[test]
fn only_regular_files_are_offered() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    install_app(&home, "Slack", "com.tinyspeck.slackmacgap");
    for folder in ["com.tinyspeck.slackmacgap", "yedeklerim"] {
        let file = cached(&home, &format!("{folder}/eski.bin"), 10, 30);
        let pipe = file.with_file_name("kuyruk").into_os_string().into_vec();
        let pipe = CString::new(pipe).unwrap();
        // SAFETY: NUL ile biten geçici klasör yolu.
        assert_eq!(unsafe { libc::mkfifo(pipe.as_ptr(), 0o600) }, 0);
    }
    let scan = scan(&home);
    for folder in ["com.tinyspeck.slackmacgap", "yedeklerim"] {
        assert_eq!(row(&scan, folder).file_count, 1);
    }
}

/// Klasör sessizce kaybolmaz: kaçının yakınlarda değiştiği için listelenmediği söylenir.
#[test]
fn folders_left_out_because_they_changed_are_counted() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    cached(&home, "go-build/eski", 1_000, 90);
    cached(&home, "go-build/trim.txt", 10, 0);
    cached(&home, "yedeklerim/yeni.pages", 10, 1);
    cached(&home, "arsiv/eski.pages", 10, 30);
    cached(&home, "gizli/yeni.pages", 10, 1);
    fs::create_dir_all(home.join("Library/Caches/bos")).unwrap();
    exclude(&home, &["~/Library/Caches/gizli"]);
    let scan = scan(&home);
    assert_eq!(keys(&scan), ["arsiv"]);
    assert_eq!(scan.recent_cache_folders, 2);
}

/// Yalnız yollar sınanır; gerçek `/Applications` okunmaz.
#[test]
fn owners_are_looked_up_where_the_apps_screen_looks() {
    let (_guard, home) = empty_home();
    assert_eq!(
        quick::app_folders(&home),
        [PathBuf::from("/Applications"), home.join("Applications")]
    );
}

#[test]
fn an_excluded_path_keeps_the_whole_folder_out() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    install_app(&home, "Vendor Tool", "com.vendor.tool");
    let kept = cached(&home, "yedeklerim/2024/rapor.pages", 700, 300);
    cached(&home, "arsiv/eski.pages", 1_000, 300);
    cached(&home, "com.vendor.tool/a.bin", 1_000, 30);
    cached(&home, "com.vendor.tool/sakla/b.bin", 10, 30);
    exclude(
        &home,
        &[
            "~/Library/Caches/yedeklerim/2024",
            "~/Library/Caches/com.vendor.tool/sakla",
        ],
    );
    let scan = scan(&home);
    assert_eq!(keys(&scan), ["arsiv", "com.vendor.tool"]);
    assert_eq!(row(&scan, "com.vendor.tool").file_count, 1);

    // Taramadan sonra hariç tutulan klasör de temizlenmez.
    exclude(&home, &["~/Library/Caches/arsiv"]);
    let report = clean(&scan, Some(&["arsiv"]));
    assert_eq!((report.moved_count, report.failed_count), (0, 1));
    assert_eq!(
        report.issues,
        ["arsiv: hariç tutma listesinde, temizlenmedi"]
    );
    assert!(home.join("Library/Caches/arsiv/eski.pages").is_file());
    assert!(kept.is_file());
}

#[test]
fn a_folder_that_cannot_be_read_completely_is_named_and_not_listed() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    cached(&home, "yedeklerim/eski.pages", 1_000, 300);
    cached(&home, "yedeklerim/kilitli/a", 10, 300);
    cached(&home, "arsiv/eski.pages", 1_000, 300);
    let locked = home.join("Library/Caches/yedeklerim/kilitli");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let scan = scan(&home);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(keys(&scan), ["arsiv"]);
    assert_eq!(
        scan.issues,
        [
            "yedeklerim/kilitli: izin yok (dosya ya da klasör için erişim izni gerekiyor); \
             yedeklerim listelenmedi"
        ]
    );
}

#[test]
fn without_an_installed_app_its_folder_is_not_ticked() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    let file = cached(&home, "com.vendor.tool/a.bin", 1_000, 30);
    // `~/Applications` yok: tarama yine çalışır, yalnız kimse klasöre sahip çıkmaz.
    let none = scan(&home);
    assert!(none.issues.is_empty(), "{:?}", none.issues);
    assert_eq!(row(&none, "com.vendor.tool").owner, None);
    assert_eq!(clean(&none, None).moved_count, 0);
    assert!(file.is_file());

    // Alt klasördeki uygulama da yüklüdür.
    install_app(&home, "Vendor/Vendor Tool", "com.vendor.tool");
    let nested = scan(&home);
    assert_eq!(
        row(&nested, "com.vendor.tool").owner.as_deref(),
        Some("Vendor Tool")
    );
}

#[test]
fn a_common_word_is_not_proof_of_an_owner() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    install_app(&home, "Photos", "com.vendor.photos");
    install_app(&home, "Bir", "com.vendor.bir");
    install_app(&home, "Taslaklar", "com.vendor.drafts");
    for folder in ["Photos", "Bir", "Google", "Taslaklar 2", "com.vendor"] {
        cached(&home, &format!("{folder}/a.bin"), 10, 30);
    }
    cached(&home, "Taslaklar/a.bin", 10, 30);
    let scan = scan(&home);
    for folder in ["Photos", "Bir", "Taslaklar 2", "com.vendor"] {
        assert_eq!(row(&scan, folder).owner, None, "{folder}");
    }
    assert_eq!(row(&scan, "Taslaklar").owner.as_deref(), Some("Taslaklar"));
}

#[test]
fn a_name_is_proof_only_for_an_app_with_its_own_id() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    // Apple'ın uygulaması önbelleğini `com.apple.…` altında tutar; adını taşıyan klasör kullanıcınındır.
    install_app(&home, "Numbers", "com.apple.iWork.Numbers");
    install_app(&home, "Taslaklar", "taslaklar");
    let mine = cached(&home, "Numbers/butce 2024.numbers", 1_000, 300);
    cached(&home, "Taslaklar/a.txt", 10, 300);
    cached(&home, "com.apple.iWork.Numbers/b.bin", 20, 300);
    let scan = scan(&home);
    for folder in ["Numbers", "Taslaklar"] {
        assert_eq!(row(&scan, folder).owner, None, "{folder}");
    }
    assert_eq!(
        row(&scan, "com.apple.iWork.Numbers").owner.as_deref(),
        Some("Apple")
    );
    assert_eq!(clean(&scan, None).moved_count, 1);
    assert!(mine.is_file());
}

#[test]
fn links_are_neither_listed_nor_followed() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    let outside = home.join("Belgeler/önemli.txt");
    fs::create_dir_all(outside.parent().unwrap()).unwrap();
    fs::write(&outside, b"veri").unwrap();
    symlink(home.join("Belgeler"), home.join("Library/Caches/baglanti")).unwrap();
    cached(&home, "arsiv/eski.pages", 1_000, 300);
    symlink(
        home.join("Belgeler"),
        home.join("Library/Caches/arsiv/baglanti"),
    )
    .unwrap();
    let scan = scan(&home);
    assert_eq!(keys(&scan), ["arsiv"]);
    assert_eq!(row(&scan, "arsiv").file_count, 1);
    let report = clean_in(&scan, Some(&["arsiv"]), DisposalMode::Delete);
    assert_eq!(report.moved_count, 1, "{report:?}");
    assert!(!home.join("Library/Caches/arsiv").exists());
    assert_eq!(fs::read(&outside).unwrap(), b"veri");
}

#[test]
fn the_files_of_one_row_are_listed_alone() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    install_app(&home, "Vendor Tool", "com.vendor.tool");
    cached(&home, "com.vendor.tool/a.bin", 1_000, 30);
    cached(&home, "com.vendor.tool.ShipIt/b.bin", 1_000, 30);
    cached(&home, "dosya.bin", 900, 30);
    let scan = scan(&home);
    let paths = |folder: Option<&str>| {
        let page = quick::quick_files_page(
            scan.state_id,
            "Caches".to_owned(),
            0,
            folder.map(str::to_owned),
        )
        .unwrap();
        let mut paths: Vec<String> = page.items.into_iter().map(|item| item.path).collect();
        paths.sort();
        paths
    };
    assert_eq!(
        paths(Some("com.vendor.tool")),
        ["~/Library/Caches/com.vendor.tool/a.bin"]
    );
    assert_eq!(paths(Some(".")), ["~/Library/Caches/dosya.bin"]);
    assert_eq!(paths(None).len(), 3);
}

#[test]
fn one_hard_linked_file_is_counted_once_in_its_folder() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    let first = cached(&home, "arsiv/a.bin", 4_096, 300);
    fs::hard_link(&first, home.join("Library/Caches/arsiv/b.bin")).unwrap();
    let scan = scan(&home);
    let folder = row(&scan, "arsiv");
    assert_eq!((folder.file_count, folder.total_bytes), (2, 4_096));
}

/// Dışarıda bağlantısı kalan dosyanın verisi silinmez; iki bağlantısı da klasörde olanınki silinir.
#[test]
fn data_that_stays_linked_elsewhere_is_not_reported_as_freed() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    let film = cached(&home, "arsiv/film.mov", 40_960, 300);
    fs::create_dir_all(home.join("Movies")).unwrap();
    fs::hard_link(&film, home.join("Movies/film.mov")).unwrap();
    let pair = cached(&home, "arsiv/a.bin", 4_096, 300);
    fs::hard_link(&pair, home.join("Library/Caches/arsiv/b.bin")).unwrap();
    let scan = scan(&home);
    assert_eq!(row(&scan, "arsiv").total_bytes, 45_056);

    let report = clean_in(&scan, Some(&["arsiv"]), DisposalMode::Delete);
    assert_eq!((report.moved_count, report.freed_bytes), (1, 4_096));
    assert!(home.join("Movies/film.mov").is_file());
    let recorded = quick::get_statistics_at(&home).unwrap();
    assert_eq!(recorded.freed_bytes, 4_096);
}

#[test]
fn the_deep_scan_lists_the_same_rows() {
    let _serial = serial();
    let (_guard, home) = empty_home();
    cached(&home, "yedeklerim/eski.pages", 1_000, 300);
    let scan = quick::start_deep_scan_with(
        &home,
        &[],
        &quick::DeepScanOptions {
            downloads: true,
            large_files: true,
        },
        later(),
        &AtomicBool::new(false),
        |_| {},
    )
    .unwrap();
    assert_eq!(keys(&scan), ["yedeklerim"]);
    assert_eq!(clean(&scan, None).moved_count, 0);
}
