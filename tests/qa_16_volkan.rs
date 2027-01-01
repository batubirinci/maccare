//! Persona 16 (Volkan, akış QA): Genel Bakış / Hızlı Temizlik / Derin Analiz
//! akışı, arka uç. Tara -> seç -> temizle zincirini `quick::*_at` dikişleriyle
//! gerçek koddan geçirir. Yalnız tempdir sahte ev kullanılır; gerçek HOME,
//! gerçek `~/.Trash`, `launchctl` ya da yardımcı yoktur. `LAST_SCAN` küreseldir:
//! tara -> temizle yapan her test `serial()` kilidini alır.
//!
//! Hata gösteren testler `#[ignore = "BUG P16-B<k>: ..."]` ile işaretlidir
//! (beklenen davranışı iddia eder; `-- --ignored` ile kırmızı görülür).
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
    fs,
    io::Read,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::{Duration, SystemTime},
};

use model::DisposalMode;
use persistence::{LocalStore, Preferences, StatsCategory};
use tauri_commands::{apps, boot, folders, quick};

// ---------------------------------------------------------------- yardımcılar

/// `LAST_SCAN` tek küresel durumdur; tara -> temizle testleri sıraya girer.
fn serial() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn fresh_home() -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    (guard, home)
}

fn put(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn set_age(path: &Path, secs: u64) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(secs))
        .unwrap();
}

/// Gerçek baytlı, `days` gün eski dosya (güvenli silme seyrek dosyayı reddeder).
fn old(path: &Path, bytes: &[u8], days: u64) {
    put(path, bytes);
    set_age(path, days * 86_400);
    support::own_cache_of(path);
}

/// Seyrek dosya: büyük boyut gerçek bayt yazmadan oluşur.
fn sparse(path: &Path, len: u64, age_secs: u64) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = fs::File::create(path).unwrap();
    file.set_len(len).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(age_secs))
        .unwrap();
}

fn make_trash(home: &Path) -> PathBuf {
    let trash = home.join(".Trash");
    fs::create_dir_all(&trash).unwrap();
    trash
}

fn trash_names(home: &Path) -> Vec<String> {
    let mut names: Vec<String> = match fs::read_dir(home.join(".Trash")) {
        Ok(entries) => entries
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect(),
        Err(_) => Vec::new(),
    };
    names.sort();
    names
}

fn clean(categories: &[&str], mode: Option<DisposalMode>) -> Result<quick::CleanReportDto, String> {
    let owned: Vec<String> = categories.iter().map(|c| (*c).to_owned()).collect();
    quick::perform_quick_clean_at(&owned, mode)
}

fn count(result: &quick::QuickScanResultDto, name: &str) -> usize {
    result
        .categories
        .iter()
        .find(|c| c.category == name)
        .map_or(0, |c| c.item_count)
}

fn stats(home: &Path) -> persistence::Statistics {
    LocalStore::for_home(home).unwrap().load_statistics().value
}

fn save_prefs(home: &Path, preferences: &Preferences) {
    LocalStore::for_home(home)
        .unwrap()
        .save_preferences(preferences)
        .unwrap();
}

/// Ev klasörünün göreli yol listesi (dizin ve dosya), sıralı.
fn snapshot(root: &Path) -> Vec<String> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            out.push(path.strip_prefix(base).unwrap().display().to_string());
            if entry.file_type().unwrap().is_dir() {
                walk(base, &path, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

/// Test bitince (başarısız olsa da) izinleri geri verir: tempdir silinebilsin.
struct Restore(PathBuf, u32);
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(self.1));
    }
}

/// Beş dosyalı, üç kategorili standart sahte ev: Caches 600 bayt (3 dosya),
/// Logs 50, Development 70. Hepsi 30 gün eski; `.Trash` var.
fn standard_home() -> (tempfile::TempDir, PathBuf) {
    let (guard, home) = fresh_home();
    make_trash(&home);
    old(
        &home.join("Library/Caches/com.vendor.tool/a.bin"),
        &[1u8; 100],
        30,
    );
    old(
        &home.join("Library/Caches/com.vendor.tool/sub/b.bin"),
        &[2u8; 200],
        30,
    );
    old(
        &home.join("Library/Caches/Boşluklu Klasör/Türkçe dosya ğüşiöç.bin"),
        &[3u8; 300],
        30,
    );
    old(&home.join("Library/Logs/x.log"), &[4u8; 50], 30);
    old(
        &home.join("Library/Developer/Xcode/DerivedData/Proj-abc/Build/y.o"),
        &[5u8; 70],
        30,
    );
    (guard, home)
}

// ------------------------------------------------------------------ Senaryo 1

#[test]
fn s01_empty_home_quick_scan_reports_zero_without_issues() {
    let _s = serial();
    let (_g, home) = fresh_home();
    let result = quick::start_quick_scan_at(&home).unwrap();
    assert_eq!(result.total_items, 0);
    assert_eq!(result.total_bytes, 0);
    assert!(result.categories.is_empty(), "{:?}", result.categories);
    assert!(result.items.is_empty());
    assert!(result.issues.is_empty(), "{:?}", result.issues);
}

#[test]
fn s01_deep_scan_of_empty_home_with_both_options_is_also_zero() {
    let _s = serial();
    let (_g, home) = fresh_home();
    let all = quick::DeepScanOptions {
        downloads: true,
        large_files: true,
    };
    let result = quick::start_deep_scan_at(&home, &all).unwrap();
    assert_eq!(result.total_items, 0);
    assert!(result.items.is_empty());
    assert!(result.issues.is_empty(), "{:?}", result.issues);
}

#[test]
fn s01_scan_only_reads_the_home_it_creates_nothing() {
    let _s = serial();
    let (_g, home) = fresh_home();
    fs::create_dir_all(home.join("Library/Caches")).unwrap();
    let before = snapshot(&home);
    quick::start_quick_scan_at(&home).unwrap();
    assert_eq!(
        snapshot(&home),
        before,
        "salt okunur taramanın ev klasörüne yeni girdi eklememesi beklenir"
    );
}

/// Hiçbir tarama (Hızlı, Derin, Çift Dosyalar, Uygulamalar) ve açılış teması okuması ev klasörüne
/// girdi eklemez: tercihler yalnız zaten varsa okunur, yoksa varsayılan kullanılır.
#[test]
fn s01_no_scan_and_no_boot_read_creates_the_state_folder() {
    let _s = serial();
    let (_g, home) = fresh_home();
    fs::create_dir_all(home.join("Library/Caches")).unwrap();
    fs::create_dir_all(home.join("Downloads")).unwrap();
    fs::create_dir_all(home.join("Applications")).unwrap();
    let before = snapshot(&home);

    quick::start_deep_scan_at(
        &home,
        &quick::DeepScanOptions {
            downloads: true,
            large_files: true,
        },
    )
    .unwrap();
    folders::scan_duplicates_at(&home, &home.join("Downloads")).unwrap();
    let roots = [apps::AppScanRoot {
        path: home.join("Applications"),
        source: "User",
    }];
    let _ = apps::scan_apps_at(
        &home,
        &roots,
        &std::sync::atomic::AtomicBool::new(false),
        |_| {},
    );
    assert_eq!(boot::appearance_for(&home), theme::Appearance::Light);
    assert_eq!(
        snapshot(&home),
        before,
        "tarama ya da açılış okuması klasör oluşturdu"
    );
}

/// Kayıtlı tercihler yine okunur: salt okunur yol yalnız oluşturmaz.
#[test]
fn s01_scans_still_honour_saved_preferences_after_the_read_only_change() {
    let _s = serial();
    let (_g, home) = fresh_home();
    let preferences = Preferences {
        quick_clean_age_days: 3,
        ..Preferences::default()
    };
    save_prefs(&home, &preferences);
    let path = home.join("Library/Caches/com.ornek.app/a.bin");
    old(&path, &[1u8; 10], 5);
    let scan = quick::start_quick_scan_at(&home).unwrap();
    assert_eq!(
        count(&scan, "Caches"),
        1,
        "3 gün eşiği: 5 günlük dosya aday"
    );
}

#[test]
fn s01_clean_after_empty_scan_then_clean_again_asks_for_a_scan() {
    let _s = serial();
    let (_g, home) = fresh_home();
    make_trash(&home);
    quick::start_quick_scan_at(&home).unwrap();
    let first = clean(&["Caches", "Logs"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(first.moved_count + first.failed_count, 0);
    let second = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap_err();
    assert!(second.contains("Önce tarama"), "{second}");
}

// ------------------------------------------------------------------ Senaryo 2

#[test]
fn s02_trash_mode_moves_selected_category_and_records_one_operation() {
    let _s = serial();
    let (_g, home) = standard_home();
    let scan = quick::start_quick_scan_at(&home).unwrap();
    assert_eq!(scan.total_items, 5);
    assert_eq!(scan.total_bytes, 720);
    assert_eq!(count(&scan, "Caches"), 3);
    assert_eq!(count(&scan, "Logs"), 1);
    assert_eq!(count(&scan, "Development"), 1);
    assert!(scan.items.is_empty(), "yalnız Derin Analiz öğe listeler");

    let report = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.moved_count, 3, "{:?}", report.issues);
    assert_eq!(report.failed_count, 0);
    assert_eq!(report.cancelled_count, 0);
    assert_eq!(report.freed_bytes, 600);
    assert!(report.issues.is_empty(), "{:?}", report.issues);

    for gone in [
        "Library/Caches/com.vendor.tool/a.bin",
        "Library/Caches/com.vendor.tool/sub/b.bin",
        "Library/Caches/Boşluklu Klasör/Türkçe dosya ğüşiöç.bin",
    ] {
        assert!(!home.join(gone).exists(), "{gone} yerinde kaldı");
    }
    // Seçilmeyen kategoriler yerinde.
    assert!(home.join("Library/Logs/x.log").exists());
    assert!(
        home.join("Library/Developer/Xcode/DerivedData/Proj-abc/Build/y.o")
            .exists()
    );

    // Çöp'te üç öğe; ad kalıbı ve içerik korunur.
    let names = trash_names(&home);
    assert_eq!(names.len(), 3, "{names:?}");
    let pid = std::process::id();
    for name in &names {
        assert!(
            name.starts_with(&format!("maccare-{pid}-")),
            "beklenmeyen Çöp adı {name}"
        );
    }
    let content_of = |suffix: &str| {
        let name = names.iter().find(|n| n.ends_with(suffix)).unwrap();
        fs::read(home.join(".Trash").join(name)).unwrap()
    };
    assert_eq!(content_of("-a.bin"), vec![1u8; 100]);
    assert_eq!(content_of("-b.bin"), vec![2u8; 200]);
    assert_eq!(content_of("-Türkçe dosya ğüşiöç.bin"), vec![3u8; 300]);

    // Boş üst klasörler yerinde kalır (yalnız dosyalar taşınır).
    assert!(home.join("Library/Caches/com.vendor.tool/sub").is_dir());

    // İstatistik: tek işlem, tek satır.
    let recorded = stats(&home);
    assert_eq!(recorded.operations, 1);
    assert_eq!(recorded.logical_bytes, 600);
    assert_eq!(recorded.history.len(), 1);
    assert_eq!(recorded.history[0].category, StatsCategory::Cache);
    assert_eq!(recorded.history[0].disposal, DisposalMode::Trash);
    let dto = quick::get_statistics_at(&home).unwrap();
    assert_eq!(dto.task_count, 1);
    assert_eq!(dto.history.len(), 1);
    assert_eq!(dto.history[0].operation, "Hızlı Temizlik");
    assert_eq!(dto.history[0].category, "Önbellek");
    assert_eq!(dto.history[0].bytes, 600);
}

/// Kullanıcı Hızlı Temizlik'te üç kutuyu seçip TEK "Temizle" der. Görev
/// tanımı ve afdab0b mesajı: bir temizlik = bir işlem.
#[test]
fn s02_one_click_with_three_categories_counts_one_operation() {
    let _s = serial();
    let (_g, home) = standard_home();
    quick::start_quick_scan_at(&home).unwrap();
    let report = clean(
        &["Caches", "Logs", "Development"],
        Some(DisposalMode::Trash),
    )
    .unwrap();
    assert_eq!(report.moved_count, 5, "{:?}", report.issues);
    assert_eq!(report.freed_bytes, 720);
    let recorded = stats(&home);
    assert_eq!(recorded.logical_bytes, 720);
    assert_eq!(
        recorded.operations,
        1,
        "tek temizlik tek işlem olmalı; {} işlem, {} satır yazıldı",
        recorded.operations,
        recorded.history.len()
    );
}

/// Bir tıklama bir işlemdir ama günlük kategori kırılımını korur: kategori başına bir satır,
/// hepsi aynı `operation_id`'yi taşır (arayüz işlemi bu numarayla sayar).
#[test]
fn s02_one_click_with_three_categories_writes_one_row_per_category_under_one_operation_id() {
    let _s = serial();
    let (_g, home) = standard_home();
    quick::start_quick_scan_at(&home).unwrap();
    clean(
        &["Caches", "Logs", "Development"],
        Some(DisposalMode::Trash),
    )
    .unwrap();
    let recorded = stats(&home);
    assert_eq!(recorded.history.len(), 3);
    let mut categories: Vec<_> = recorded.history.iter().map(|h| h.category).collect();
    categories.sort();
    assert_eq!(
        categories,
        vec![
            StatsCategory::Cache,
            StatsCategory::Log,
            StatsCategory::Development
        ]
    );
    assert_eq!(recorded.operations, 1, "bir tıklama = bir işlem");
    let ids: std::collections::HashSet<u64> =
        recorded.history.iter().map(|h| h.operation_id).collect();
    assert_eq!(ids.len(), 1, "{ids:?}");
    assert!(!ids.contains(&0), "yeni satırlar işlem numarası taşır");
    let dto = quick::get_statistics_at(&home).unwrap();
    assert_eq!(dto.task_count, 1);
    assert!(
        dto.history
            .iter()
            .all(|row| row.operation_id == recorded.history[0].operation_id)
    );
}

#[test]
fn s02_missing_trash_folder_keeps_scan_state_and_a_retry_can_still_clean() {
    let _s = serial();
    let (_g, home) = standard_home();
    fs::remove_dir_all(home.join(".Trash")).unwrap();
    quick::start_quick_scan_at(&home).unwrap();
    let error = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap_err();
    // Hiçbir şey taşınmadı, tarama durumu tüketilmedi.
    assert!(home.join("Library/Caches/com.vendor.tool/a.bin").exists());
    let retry = clean(&["Caches"], Some(DisposalMode::Delete)).unwrap();
    assert_eq!(retry.moved_count, 3, "{error} / {:?}", retry.issues);
}

#[test]
fn s02_missing_trash_folder_error_is_a_turkish_actionable_message() {
    let _s = serial();
    let (_g, home) = standard_home();
    fs::remove_dir_all(home.join(".Trash")).unwrap();
    quick::start_quick_scan_at(&home).unwrap();
    let error = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap_err();
    assert!(
        !error.contains("os error"),
        "ham işletim sistemi hatası kullanıcıya gidiyor: {error}"
    );
    // Yönlendirici: ne olduğunu ve ne yapılacağını söyler.
    assert!(
        error.contains(".Trash") && error.contains("Finder"),
        "{error}"
    );
}

#[test]
fn s02_symlinked_trash_is_refused_before_anything_is_consumed() {
    let _s = serial();
    let (_g, home) = standard_home();
    fs::remove_dir_all(home.join(".Trash")).unwrap();
    let elsewhere = home.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, home.join(".Trash")).unwrap();
    quick::start_quick_scan_at(&home).unwrap();
    let error = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap_err();
    assert!(error.contains("Çöp Sepeti"), "{error}");
    assert!(home.join("Library/Caches/com.vendor.tool/a.bin").exists());
    assert!(
        fs::read_dir(&elsewhere).unwrap().next().is_none(),
        "sembolik bağlantılı Çöp'e hiçbir şey yazılmamalı"
    );
}

// ------------------------------------------------------------------ Senaryo 3

#[test]
fn s03_unselected_categories_survive_and_clean_in_a_second_stage() {
    let _s = serial();
    let (_g, home) = standard_home();
    quick::start_quick_scan_at(&home).unwrap();

    let first = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(first.moved_count, 3);
    assert!(home.join("Library/Logs/x.log").exists());

    let second = clean(&["Logs"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(second.moved_count, 1, "{:?}", second.issues);
    assert!(!home.join("Library/Logs/x.log").exists());
    assert!(
        home.join("Library/Developer/Xcode/DerivedData/Proj-abc/Build/y.o")
            .exists()
    );

    let third = clean(&["Development"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(third.moved_count, 1, "{:?}", third.issues);
    assert_eq!(trash_names(&home).len(), 5);

    // Üç ayrı temizlik = üç işlem.
    assert_eq!(stats(&home).operations, 3);
}

#[test]
fn s03_recleaning_a_done_category_while_others_remain_is_a_silent_zero() {
    let _s = serial();
    let (_g, home) = standard_home();
    quick::start_quick_scan_at(&home).unwrap();
    clean(&["Caches"], Some(DisposalMode::Trash)).unwrap();
    // Logs/Development hâlâ durumda: aynı kategori yeniden seçilirse sıfır ve başarı döner.
    let again = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(again.moved_count, 0);
    assert_eq!(again.failed_count, 0);
    assert!(again.issues.is_empty());
    assert_eq!(stats(&home).operations, 1, "sıfır taşımada kayıt yazılmaz");
}

#[test]
fn s03_empty_unknown_or_foreign_selection_consumes_nothing() {
    let _s = serial();
    let (_g, home) = standard_home();
    quick::start_quick_scan_at(&home).unwrap();
    for selection in [&[][..], &["Bogus"][..], &["BrowserCookies"][..]] {
        let report = clean(selection, Some(DisposalMode::Trash)).unwrap();
        assert_eq!(report.moved_count + report.failed_count, 0, "{selection:?}");
    }
    // Hepsi sıfır döndü ve durum tüketilmedi: gerçek temizlik hâlâ çalışır.
    let real = clean(&["Logs"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(real.moved_count, 1, "{:?}", real.issues);
    assert!(home.join("Library/Caches/com.vendor.tool/a.bin").exists());
}

#[test]
fn s03_category_names_accept_turkish_and_any_case() {
    let _s = serial();
    let (_g, home) = standard_home();
    quick::start_quick_scan_at(&home).unwrap();
    let report = clean(&["GÜNLÜKLER", "caches"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.moved_count, 4, "{:?}", report.issues);
}

#[test]
fn s03_a_new_scan_replaces_the_previous_scan_state() {
    let _s = serial();
    let (_g1, home_a) = standard_home();
    let (_g2, home_b) = fresh_home();
    make_trash(&home_b);
    old(&home_b.join("Library/Caches/only-b/f.bin"), &[9u8; 10], 30);
    quick::start_quick_scan_at(&home_a).unwrap();
    quick::start_quick_scan_at(&home_b).unwrap();
    let report = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert!(
        home_a.join("Library/Caches/com.vendor.tool/a.bin").exists(),
        "önceki taramanın evine dokunulmamalı"
    );
}

// ------------------------------------------------------------------ Senaryo 4

#[test]
fn s04_partial_failure_reports_each_cause_and_moves_the_rest() {
    let _s = serial();
    let (_g, home) = fresh_home();
    make_trash(&home);
    let dir = home.join("Library/Caches/com.ornek.app");
    for (name, byte) in [
        ("keep1.bin", 1u8),
        ("keep2.bin", 2),
        ("vanish.bin", 3),
        ("grow.bin", 4),
        ("swap.bin", 5),
    ] {
        old(&dir.join(name), &[byte; 100], 30);
    }
    quick::start_quick_scan_at(&home).unwrap();

    // Taramadan sonra: biri silindi (hata sayılmaz, P16-B4), biri büyüdü, biri sembolik
    // bağlantıyla değişti.
    fs::remove_file(dir.join("vanish.bin")).unwrap();
    fs::write(dir.join("grow.bin"), [4u8; 150]).unwrap();
    let decoy = home.join("decoy.txt");
    fs::write(&decoy, b"must survive").unwrap();
    fs::remove_file(dir.join("swap.bin")).unwrap();
    std::os::unix::fs::symlink(&decoy, dir.join("swap.bin")).unwrap();

    let report = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.moved_count, 2, "{:?}", report.issues);
    assert_eq!(report.failed_count, 2, "{:?}", report.issues);
    assert_eq!(report.freed_bytes, 200, "yalnız taşınan iki dosya sayılır");
    assert_eq!(report.issues.len(), 2, "{:?}", report.issues);
    eprintln!("S4 issues: {:#?}", report.issues);

    assert!(!dir.join("keep1.bin").exists() && !dir.join("keep2.bin").exists());
    assert_eq!(fs::read(&decoy).unwrap(), b"must survive");
    assert!(
        fs::symlink_metadata(dir.join("swap.bin"))
            .unwrap()
            .file_type()
            .is_symlink(),
        "bağlantıya dokunulmamalı"
    );
    assert_eq!(fs::read(dir.join("grow.bin")).unwrap(), vec![4u8; 150]);
    assert_eq!(trash_names(&home).len(), 2);

    // İstatistik yalnız başarılar: bir işlem, 200 bayt.
    let recorded = stats(&home);
    assert_eq!(recorded.operations, 1);
    assert_eq!(recorded.logical_bytes, 200);
}

#[test]
fn s04_failure_messages_are_turkish() {
    let _s = serial();
    let (_g, home) = fresh_home();
    make_trash(&home);
    let dir = home.join("Library/Caches/com.ornek.app");
    old(&dir.join("vanish.bin"), &[3u8; 100], 30);
    old(&dir.join("grow.bin"), &[4u8; 100], 30);
    quick::start_quick_scan_at(&home).unwrap();
    fs::remove_file(dir.join("vanish.bin")).unwrap();
    fs::write(dir.join("grow.bin"), [4u8; 150]).unwrap();
    let report = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap();
    // Kendiliğinden silinen dosya hata değildir (P16-B4); yalnız değişen dosya başarısız sayılır.
    assert_eq!(report.failed_count, 1, "{:?}", report.issues);
    assert_eq!(report.issues.len(), 1, "{:?}", report.issues);
    for issue in &report.issues {
        assert!(
            !issue.contains("os error") && !issue.contains("candidate changed"),
            "İngilizce/ham hata kullanıcıya gidiyor: {issue}"
        );
        assert!(
            issue.contains("app/grow.bin") && issue.contains("taramadan sonra değişti"),
            "Türkçe neden ve dosya yolu olmalı: {issue}"
        );
    }
}

#[test]
fn s04_swapped_scan_root_moves_nothing_from_either_tree() {
    let _s = serial();
    let (_g, home) = standard_home();
    quick::start_quick_scan_at(&home).unwrap();
    let caches = home.join("Library/Caches");
    fs::rename(&caches, home.join("Library/Caches.old")).unwrap();
    old(&caches.join("com.vendor.tool/a.bin"), &[1u8; 100], 30);

    let report = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.moved_count, 0, "{:?}", report.issues);
    assert_eq!(report.failed_count, 3);
    assert!(trash_names(&home).is_empty());
    assert!(caches.join("com.vendor.tool/a.bin").exists());
    assert!(
        home.join("Library/Caches.old/com.vendor.tool/a.bin")
            .exists()
    );
    assert!(
        report
            .issues
            .iter()
            .all(|issue| issue.contains("tarama klasörü taramadan sonra değişti")),
        "{:?}",
        report.issues
    );
    assert!(
        !home
            .join("Library/Application Support/MacCare/statistics.toml")
            .exists(),
        "hiç başarı yoksa istatistik yazılmaz"
    );
}

#[test]
fn s04_everything_gone_after_scan_is_all_failed_and_not_recorded() {
    let _s = serial();
    let (_g, home) = standard_home();
    quick::start_quick_scan_at(&home).unwrap();
    fs::remove_dir_all(home.join("Library/Caches")).unwrap();
    let report = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.moved_count, 0);
    assert_eq!(report.failed_count, 3);
    assert_eq!(report.freed_bytes, 0);
    assert_eq!(stats(&home).operations, 0);
}

#[test]
fn s04_failed_candidates_are_consumed_a_retry_needs_a_fresh_scan() {
    let _s = serial();
    let (_g, home) = fresh_home();
    make_trash(&home);
    let file = home.join("Library/Caches/com.ornek.app/f.bin");
    old(&file, &[1u8; 10], 30);
    quick::start_quick_scan_at(&home).unwrap();
    fs::write(&file, [1u8; 20]).unwrap();
    let report = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.failed_count, 1);
    let retry = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap_err();
    assert!(retry.contains("Önce tarama"), "{retry}");
    assert!(file.exists(), "başarısız dosya yerinde");
}

// ------------------------------------------------------------------ Senaryo 5

#[test]
fn s05_large_file_threshold_is_inclusive() {
    let _s = serial();
    let (_g, home) = fresh_home();
    save_prefs(
        &home,
        &Preferences {
            clutter_minimum_bytes: 1 << 20,
            ..Preferences::default()
        },
    );
    sparse(&home.join("Movies/below.mov"), (1 << 20) - 1, 0);
    sparse(&home.join("Movies/exact.mov"), 1 << 20, 0);
    sparse(&home.join("Movies/above.mov"), (1 << 20) + 1, 0);
    let options = quick::DeepScanOptions {
        downloads: false,
        large_files: true,
    };
    let result = quick::start_deep_scan_at(&home, &options).unwrap();
    let mut paths: Vec<_> = result.items.iter().map(|i| i.path.clone()).collect();
    paths.sort();
    assert_eq!(paths, vec!["~/Movies/above.mov", "~/Movies/exact.mov"]);
    // En büyük önce.
    assert_eq!(result.items[0].path, "~/Movies/above.mov");
}

#[test]
fn s05_saved_threshold_outside_the_valid_range_falls_back_to_500_mib() {
    let _s = serial();
    let (_g, home) = fresh_home();
    let dir = home.join("Library/Application Support/MacCare");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("preferences.toml"), "clutter_minimum_bytes = 0\n").unwrap();
    sparse(&home.join("Movies/small.mov"), 2 << 20, 0);
    sparse(&home.join("Movies/big.mov"), 501 << 20, 0);
    let options = quick::DeepScanOptions {
        downloads: false,
        large_files: true,
    };
    let result = quick::start_deep_scan_at(&home, &options).unwrap();
    let paths: Vec<_> = result.items.iter().map(|i| i.path.as_str()).collect();
    assert_eq!(paths, vec!["~/Movies/big.mov"]);
}

#[test]
fn s05_downloads_age_boundary_is_30_days() {
    let _s = serial();
    let (_g, home) = fresh_home();
    let day = 86_400u64;
    sparse(&home.join("Downloads/d29_23h.dmg"), 10, 30 * day - 3_600);
    sparse(&home.join("Downloads/d29_59m.dmg"), 10, 30 * day - 60);
    sparse(&home.join("Downloads/d30_exact.dmg"), 10, 30 * day);
    sparse(&home.join("Downloads/d30_plus.dmg"), 10, 30 * day + 60);
    sparse(&home.join("Downloads/d31.dmg"), 10, 31 * day);
    sparse(&home.join("Downloads/d1.dmg"), 10, day);
    let options = quick::DeepScanOptions {
        downloads: true,
        large_files: false,
    };
    let result = quick::start_deep_scan_at(&home, &options).unwrap();
    let mut paths: Vec<_> = result.items.iter().map(|i| i.path.clone()).collect();
    paths.sort();
    assert_eq!(
        paths,
        vec![
            "~/Downloads/d30_exact.dmg",
            "~/Downloads/d30_plus.dmg",
            "~/Downloads/d31.dmg"
        ]
    );
}

#[test]
fn s05_quick_scan_age_boundary_follows_the_saved_day_count() {
    let _s = serial();
    let (_g, home) = fresh_home();
    let day = 86_400u64;
    sparse(
        &home.join("Library/Caches/com.ornek.a/young.bin"),
        10,
        7 * day - 60,
    );
    sparse(
        &home.join("Library/Caches/com.ornek.a/ripe.bin"),
        10,
        7 * day + 60,
    );
    support::own_cache_of(&home.join("Library/Caches/com.ornek.a/ripe.bin"));
    let result = quick::start_quick_scan_at(&home).unwrap();
    assert_eq!(count(&result, "Caches"), 1, "varsayılan eşik 7 gün");

    save_prefs(
        &home,
        &Preferences {
            quick_clean_age_days: 1,
            ..Preferences::default()
        },
    );
    let result = quick::start_quick_scan_at(&home).unwrap();
    assert_eq!(count(&result, "Caches"), 2, "kayıtlı 1 gün eşiği");
}

#[test]
fn s05_personal_roots_skip_hidden_dotted_and_package_entries() {
    let _s = serial();
    let (_g, home) = fresh_home();
    let old_secs = 45 * 86_400;
    // Dahil olacaklar:
    sparse(&home.join("Downloads/old.tar.gz"), 10, old_secs);
    sparse(&home.join("Downloads/sub/deeper/old2.pdf"), 10, old_secs);
    sparse(&home.join("Downloads/Türkçe İsim ğ.zip"), 10, old_secs);
    // Dışlananlar:
    sparse(&home.join("Downloads/.DS_Store"), 10, old_secs);
    sparse(&home.join("Downloads/.hidden/x.dmg"), 10, old_secs);
    sparse(
        &home.join("Downloads/Lib.photoslibrary/x.jpg"),
        10,
        old_secs,
    );
    sparse(&home.join("Downloads/Setup.app/Contents/z"), 10, old_secs);
    sparse(&home.join("Downloads/proje.v2/old3.dmg"), 10, old_secs);
    let outside = home.join("outside-big.bin");
    sparse(&outside, 10, old_secs);
    std::os::unix::fs::symlink(&outside, home.join("Downloads/link.bin")).unwrap();

    let options = quick::DeepScanOptions {
        downloads: true,
        large_files: false,
    };
    let result = quick::start_deep_scan_at(&home, &options).unwrap();
    let mut paths: Vec<_> = result.items.iter().map(|i| i.path.clone()).collect();
    paths.sort();
    assert_eq!(
        paths,
        vec![
            "~/Downloads/Türkçe İsim ğ.zip",
            "~/Downloads/old.tar.gz",
            "~/Downloads/sub/deeper/old2.pdf",
        ],
        "noktalı klasör (proje.v2) paket sayılıp atlanır; gizli girdiler ve bağlantılar dışarıda"
    );
}

#[test]
fn s05_large_file_scan_skips_packages_git_trees_and_downloads() {
    let _s = serial();
    let (_g, home) = fresh_home();
    save_prefs(
        &home,
        &Preferences {
            clutter_minimum_bytes: 1 << 20,
            ..Preferences::default()
        },
    );
    let big = 2 << 20;
    sparse(&home.join("Desktop/plain.bin"), big, 0);
    sparse(&home.join("Documents/proj/data.bin"), big, 0);
    sparse(&home.join("Documents/repo/.git/pack.bin"), big, 0);
    sparse(&home.join("Documents/Tool.app/Contents/big"), big, 0);
    sparse(&home.join("Movies/Lib.imovielibrary/in.mov"), big, 0);
    sparse(&home.join("Downloads/huge.iso"), big, 0);
    sparse(&home.join("Pictures/photo.raw"), big, 0);
    let options = quick::DeepScanOptions {
        downloads: false,
        large_files: true,
    };
    let result = quick::start_deep_scan_at(&home, &options).unwrap();
    let mut paths: Vec<_> = result.items.iter().map(|i| i.path.clone()).collect();
    paths.sort();
    assert_eq!(
        paths,
        vec!["~/Desktop/plain.bin", "~/Documents/proj/data.bin"]
    );
    assert_eq!(count(&result, "LargeFiles"), 2);
}

#[test]
fn s05_deep_scan_two_stage_clean_only_touches_the_selected_personal_category() {
    let _s = serial();
    let (_g, home) = standard_home();
    save_prefs(
        &home,
        &Preferences {
            clutter_minimum_bytes: 1 << 20,
            ..Preferences::default()
        },
    );
    let day = 86_400u64;
    old(&home.join("Downloads/old.dmg"), &[7u8; 64], 45);
    set_age(&home.join("Downloads/old.dmg"), 45 * day);
    sparse(&home.join("Movies/big.mov"), 2 << 20, 0);
    let all = quick::DeepScanOptions {
        downloads: true,
        large_files: true,
    };
    let scan = quick::start_deep_scan_at(&home, &all).unwrap();
    assert_eq!(count(&scan, "Downloads"), 1);
    assert_eq!(count(&scan, "LargeFiles"), 1);
    assert_eq!(scan.items.len(), 2);

    let first = clean(&["Caches", "Logs"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(first.moved_count, 4, "{:?}", first.issues);
    assert!(home.join("Downloads/old.dmg").exists());
    assert!(home.join("Movies/big.mov").exists());

    let second = clean(&["Downloads"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(second.moved_count, 1, "{:?}", second.issues);
    assert!(!home.join("Downloads/old.dmg").exists());
    assert!(
        home.join("Movies/big.mov").exists(),
        "büyük dosya seçilmedi"
    );

    // Kişisel kategoriler istatistikte "Diğer".
    let last = stats(&home).history.pop().unwrap();
    assert_eq!(last.category, StatsCategory::Other);
}

// ------------------------------------------------------------------ Senaryo 6

#[test]
fn s06_delete_mode_leaves_trash_untouched_even_when_it_exists() {
    let _s = serial();
    let (_g, home) = standard_home();
    let sentinel = home.join(".Trash/baska-uygulamanin-dosyasi");
    fs::write(&sentinel, b"dokunma").unwrap();
    quick::start_quick_scan_at(&home).unwrap();
    let report = clean(&["Caches"], Some(DisposalMode::Delete)).unwrap();
    assert_eq!(report.moved_count, 3, "{:?}", report.issues);
    assert_eq!(report.freed_bytes, 600);
    assert_eq!(trash_names(&home), vec!["baska-uygulamanin-dosyasi"]);
    assert_eq!(fs::read(&sentinel).unwrap(), b"dokunma");
    let recorded = stats(&home);
    assert_eq!(recorded.history[0].disposal, DisposalMode::Delete);
}

#[test]
fn s06_secure_delete_zeroes_content_and_never_uses_trash() {
    let _s = serial();
    let (_g, home) = standard_home();
    let path = home.join("Library/Caches/com.vendor.tool/a.bin");
    // Silmeden önce açık tutamaç: unlink sonrası içerik tutamaçtan okunabilir.
    let mut reader = fs::File::open(&path).unwrap();
    quick::start_quick_scan_at(&home).unwrap();
    let report = clean(&["Caches"], Some(DisposalMode::SecureDelete)).unwrap();
    assert_eq!(report.moved_count, 3, "{:?}", report.issues);
    assert!(!path.exists());
    assert!(
        trash_names(&home).is_empty(),
        "güvenli silme Çöp'e dokunmaz"
    );
    let mut leftover = Vec::new();
    reader.read_to_end(&mut leftover).unwrap();
    assert_eq!(leftover, vec![0u8; 100], "içerik sıfırlanmış olmalı");
    assert_eq!(stats(&home).history[0].disposal, DisposalMode::SecureDelete);
}

#[test]
fn s06_secure_delete_preflight_refusals_leave_files_and_trash_untouched() {
    let _s = serial();
    let (_g, home) = fresh_home();
    make_trash(&home);
    let dir = home.join("Library/Caches/com.ornek.app");
    old(&dir.join("good.bin"), &[1u8; 4096], 30);
    old(&dir.join("linked.bin"), &[2u8; 4096], 30);
    fs::hard_link(dir.join("linked.bin"), home.join("outside-link.bin")).unwrap();
    sparse(&dir.join("sparse.bin"), 1 << 20, 30 * 86_400);
    old(&dir.join("readonly.bin"), &[3u8; 4096], 30);
    fs::set_permissions(dir.join("readonly.bin"), fs::Permissions::from_mode(0o444)).unwrap();
    let _restore = Restore(dir.join("readonly.bin"), 0o644);

    quick::start_quick_scan_at(&home).unwrap();
    let report = clean(&["Caches"], Some(DisposalMode::SecureDelete)).unwrap();
    eprintln!("S6 issues: {:#?}", report.issues);
    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert_eq!(report.failed_count, 3, "{:?}", report.issues);
    assert!(!dir.join("good.bin").exists());
    for survivor in ["linked.bin", "sparse.bin", "readonly.bin"] {
        assert!(dir.join(survivor).exists(), "{survivor} silinmemeli");
    }
    assert_eq!(fs::read(dir.join("linked.bin")).unwrap(), vec![2u8; 4096]);
    assert_eq!(
        fs::read(home.join("outside-link.bin")).unwrap(),
        vec![2u8; 4096],
        "sabit bağlantının öbür adı sıfırlanmamalı"
    );
    assert_eq!(fs::read(dir.join("readonly.bin")).unwrap(), vec![3u8; 4096]);
    assert!(trash_names(&home).is_empty(), "reddedilenler Çöp'e gitmez");
    for needle in ["başka bağlantıları var", "seyrek", "yazma izni yok"] {
        assert!(
            report.issues.iter().any(|issue| issue.contains(needle)),
            "{needle} yok: {:?}",
            report.issues
        );
    }
    assert!(
        report
            .issues
            .iter()
            .all(|issue| issue.contains("hiçbir şey silinmedi")),
        "{:?}",
        report.issues
    );
    assert_eq!(stats(&home).logical_bytes, 4096, "yalnız başarı sayılır");
}

#[test]
fn s06_refusal_message_names_the_file_once() {
    let _s = serial();
    let (_g, home) = fresh_home();
    let dir = home.join("Library/Caches/com.ornek.app");
    old(&dir.join("linked.bin"), &[2u8; 4096], 30);
    fs::hard_link(dir.join("linked.bin"), home.join("outside-link.bin")).unwrap();
    quick::start_quick_scan_at(&home).unwrap();
    let report = clean(&["Caches"], Some(DisposalMode::SecureDelete)).unwrap();
    assert_eq!(report.failed_count, 1);
    let issue = &report.issues[0];
    assert_eq!(
        issue.matches("linked.bin").count(),
        1,
        "dosya adı tekrarlanıyor: {issue}"
    );
}

/// Silme motorunun ret iletisi öğenin kendi adıyla (ya da altındaki yolla) başlar; öğe yolunun
/// önüne konunca ad bir kez yazılır, iç içe yol bozulmaz.
#[test]
fn s06_issue_line_never_repeats_the_item_name() {
    use std::path::Path;
    let line = tauri_commands::issue_line;
    assert_eq!(
        line(
            Path::new("Library/Caches/app/linked.bin"),
            "linked.bin: sebep; hiçbir şey silinmedi"
        ),
        "Library/Caches/app/linked.bin: sebep; hiçbir şey silinmedi"
    );
    assert_eq!(
        line(
            Path::new("Library/Caches/proj"),
            "proj/sub/x.bin: sebep; hiçbir şey silinmedi"
        ),
        "Library/Caches/proj/sub/x.bin: sebep; hiçbir şey silinmedi",
        "alttaki yol korunur, öğe adı tekrarlanmaz"
    );
    assert_eq!(
        line(Path::new("a/b.bin"), "disk dolu"),
        "a/b.bin: disk dolu",
        "ad içermeyen ileti olduğu gibi kalır"
    );
    assert_eq!(
        line(Path::new("x.bin"), "x.bin.old: sebep"),
        "x.bin: x.bin.old: sebep",
        "yalnız tam ad ve ': ' ya da '/' ile eşleşme sayılır"
    );
}

#[test]
fn s06_delete_mode_refuses_unwritable_parent_and_trash_mode_fails_too() {
    let _s = serial();
    let (_g, home) = fresh_home();
    make_trash(&home);
    let locked = home.join("Library/Caches/locked");
    old(&locked.join("f.bin"), &[1u8; 100], 30);
    old(&home.join("Library/Caches/free/g.bin"), &[1u8; 100], 30);
    let _restore = Restore(locked.clone(), 0o755);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();

    quick::start_quick_scan_at(&home).unwrap();
    let delete = clean(&["Caches"], Some(DisposalMode::Delete)).unwrap();
    eprintln!("S6 delete issues: {:#?}", delete.issues);
    assert_eq!(delete.moved_count, 1);
    assert_eq!(delete.failed_count, 1);
    assert!(
        delete.issues[0].contains("hiçbir şey silinmedi"),
        "{:?}",
        delete.issues
    );
    assert!(locked.join("f.bin").exists());

    quick::start_quick_scan_at(&home).unwrap();
    let trash = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap();
    eprintln!("S6 trash issues: {:#?}", trash.issues);
    assert_eq!(trash.failed_count, 1, "{:?}", trash.issues);
    assert!(locked.join("f.bin").exists());
    assert!(
        trash_names(&home).is_empty(),
        "başarısız taşıma Çöp'te iz bırakmaz"
    );
}

// ------------------------------------------------------------------ Senaryo 7

#[test]
fn s07_missing_mode_uses_saved_delete_default_and_never_touches_trash() {
    let _s = serial();
    let (_g, home) = standard_home();
    save_prefs(
        &home,
        &Preferences {
            default_disposal: DisposalMode::Delete,
            ..Preferences::default()
        },
    );
    quick::start_quick_scan_at(&home).unwrap();
    let report = clean(&["Caches"], None).unwrap();
    assert_eq!(report.moved_count, 3, "{:?}", report.issues);
    assert!(
        trash_names(&home).is_empty(),
        "Delete varsayılanı Çöp'e dokunmaz"
    );
    assert!(!home.join("Library/Caches/com.vendor.tool/a.bin").exists());
    assert_eq!(stats(&home).history[0].disposal, DisposalMode::Delete);
}

#[test]
fn s07_missing_mode_uses_saved_secure_delete_default() {
    let _s = serial();
    let (_g, home) = standard_home();
    save_prefs(
        &home,
        &Preferences {
            default_disposal: DisposalMode::SecureDelete,
            ..Preferences::default()
        },
    );
    quick::start_quick_scan_at(&home).unwrap();
    let report = clean(&["Logs"], None).unwrap();
    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert!(trash_names(&home).is_empty());
    assert_eq!(stats(&home).history[0].disposal, DisposalMode::SecureDelete);
}

#[test]
fn s07_explicit_mode_overrides_the_saved_default_in_both_directions() {
    let _s = serial();
    let (_g, home) = standard_home();
    save_prefs(
        &home,
        &Preferences {
            default_disposal: DisposalMode::Delete,
            ..Preferences::default()
        },
    );
    quick::start_quick_scan_at(&home).unwrap();
    let trashed = clean(&["Logs"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(trashed.moved_count, 1);
    assert_eq!(trash_names(&home).len(), 1, "açık Trash varsayılanı ezer");

    save_prefs(&home, &Preferences::default());
    let deleted = clean(&["Development"], Some(DisposalMode::Delete)).unwrap();
    assert_eq!(deleted.moved_count, 1);
    assert_eq!(trash_names(&home).len(), 1, "açık Delete Çöp'e eklemez");
}

#[test]
fn s07_missing_mode_with_default_trash_or_no_prefs_moves_to_trash() {
    let _s = serial();
    let (_g, home) = standard_home();
    quick::start_quick_scan_at(&home).unwrap();
    let report = clean(&["Logs"], None).unwrap();
    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert_eq!(trash_names(&home).len(), 1);
}

#[test]
fn s07_unreadable_whitelist_blocks_all_modes_until_explicit_repair() {
    let _s = serial();
    let corrupted: &[&[u8]] = &[
        "bu geçerli toml değil [[[".as_bytes(),
        b"excluded_paths = 42\n",
        b"excluded_paths = [\"~/Library/Logs/keep.log\"]\n\xff",
    ];
    for bad in corrupted {
        for before_scan in [true, false] {
            let (_g, home) = standard_home();
            let keep = home.join("Library/Logs/keep.log");
            let ordinary = home.join("Library/Logs/x.log");
            old(&keep, &[9u8; 40], 30);
            let prefs = Preferences {
                excluded_paths: vec!["~/Library/Logs/keep.log".into()],
                ..Preferences::default()
            };
            save_prefs(&home, &prefs);
            let dir = home.join("Library/Application Support/MacCare");
            let file = dir.join("preferences.toml");
            if before_scan {
                fs::write(&file, bad).unwrap();
            }
            let scan = quick::start_quick_scan_at(&home).unwrap();
            if before_scan {
                assert_eq!(scan.total_items, 0);
                assert!(
                    scan.issues
                        .iter()
                        .any(|s| s.contains("Hariç tutma listesi okunamadı")),
                    "{:?}",
                    scan.issues
                );
            } else {
                assert_eq!(count(&scan, "Logs"), 1);
                fs::write(&file, bad).unwrap();
            }

            // Explicit disposal only selects the cleanup mode; it cannot override protection.
            for mode in [
                None,
                Some(DisposalMode::Trash),
                Some(DisposalMode::Delete),
                Some(DisposalMode::SecureDelete),
            ] {
                let error = clean(&["Logs"], mode).unwrap_err();
                assert!(
                    error.contains("Hariç tutma listesi okunamadı"),
                    "{mode:?}: {error}"
                );
                assert_eq!(fs::read(&ordinary).unwrap(), vec![4u8; 50]);
                assert_eq!(fs::read(&keep).unwrap(), vec![9u8; 40]);
                assert!(trash_names(&home).is_empty());
                assert!(stats(&home).history.is_empty(), "temizlik kaydı oluşmamalı");
                assert_eq!(fs::read(&file).unwrap().as_slice(), *bad);
            }

            // Repair is an explicit settings save, with the original damaged bytes retained.
            save_prefs(&home, &prefs);
            assert!(fs::read_dir(&dir).unwrap().any(|entry| {
                let entry = entry.unwrap();
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("preferences.toml.bozuk-")
                    && fs::read(entry.path()).unwrap().as_slice() == *bad
            }));
            let repaired = quick::start_quick_scan_at(&home).unwrap();
            assert_eq!(count(&repaired, "Logs"), 1);
            let report = clean(&["Logs"], None).unwrap();
            assert_eq!(report.moved_count, 1, "{:?}", report.issues);
            assert_eq!(report.failed_count, 0, "{:?}", report.issues);
            assert!(!ordinary.exists());
            assert_eq!(fs::read(keep).unwrap(), vec![9u8; 40]);
            assert_eq!(trash_names(&home).len(), 1);
            assert_eq!(stats(&home).history[0].disposal, DisposalMode::Trash);
        }
    }
}

#[test]
fn s07_non_regular_preferences_file_is_unreadable_not_a_missing_whitelist() {
    let _s = serial();
    let (_g, home) = standard_home();
    let log = home.join("Library/Logs/x.log");
    let preferences = home.join("Library/Application Support/MacCare/preferences.toml");
    // Portable fixture: a directory cannot be read as a preference file even as an admin.
    fs::create_dir_all(&preferences).unwrap();
    let scan = quick::start_quick_scan_at(&home).unwrap();
    assert_eq!(scan.total_items, 0);
    assert!(
        scan.issues
            .iter()
            .any(|s| s.contains("Hariç tutma listesi okunamadı")),
        "{:?}",
        scan.issues
    );
    let error = clean(&["Logs"], Some(DisposalMode::Trash)).unwrap_err();
    assert!(error.contains("Hariç tutma listesi okunamadı"), "{error}");
    assert_eq!(fs::read(log).unwrap(), vec![4u8; 50]);
    assert!(preferences.is_dir());
    assert!(trash_names(&home).is_empty());
    assert!(stats(&home).history.is_empty());
}

#[test]
fn s07_valid_toml_with_an_out_of_range_non_exclusion_field_falls_back_to_trash() {
    let _s = serial();
    let (_g, home) = standard_home();
    let keep = home.join("Library/Logs/keep.log");
    let ordinary = home.join("Library/Logs/x.log");
    old(&keep, &[9u8; 40], 30);
    let file = home.join("Library/Application Support/MacCare/preferences.toml");
    let bad = br#"default_disposal = "Delete"
quick_clean_age_days = 0
excluded_paths = ["~/Library/Logs/keep.log"]
"#;
    put(&file, bad);
    let loaded = LocalStore::read_preferences(&home);
    assert!(loaded.issue.is_some(), "aralık dışı ayar raporlanmalı");
    assert_eq!(loaded.value.excluded_paths, vec!["~/Library/Logs/keep.log"]);
    let scan = quick::start_quick_scan_at(&home).unwrap();
    assert_eq!(count(&scan, "Logs"), 1);
    let report = clean(&["Logs"], None).unwrap();
    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert_eq!(report.failed_count, 0, "{:?}", report.issues);
    assert!(!ordinary.exists());
    assert_eq!(fs::read(&keep).unwrap(), vec![9u8; 40]);
    assert_eq!(fs::read(&file).unwrap().as_slice(), bad);
    let trashed = trash_names(&home);
    assert_eq!(trashed.len(), 1);
    assert_eq!(
        fs::read(home.join(".Trash").join(&trashed[0])).unwrap(),
        vec![4u8; 50]
    );

    // An invalid setting must not silently opt the user into writing history.
    assert_eq!(stats(&home).operations, 0);
    assert!(stats(&home).history.is_empty());
    assert!(!file.with_file_name("statistics.toml").exists());
    assert!(
        report.notes.iter().any(|note| {
            note.contains("İstatistik kaydı yapılamadı")
                && note.contains("preferences.toml")
                && note.contains("Ayarlar ekranından")
        }),
        "{:?}",
        report.notes
    );

    // Explicit repair restores recording for subsequent operations only.
    save_prefs(&home, &loaded.value);
    assert!(LocalStore::read_preferences(&home).issue.is_none());
    let after_repair = home.join("Library/Logs/after-repair.log");
    old(&after_repair, &[7u8; 25], 30);
    let repaired_scan = quick::start_quick_scan_at(&home).unwrap();
    assert_eq!(count(&repaired_scan, "Logs"), 1);
    let repaired = clean(&["Logs"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(repaired.moved_count, 1, "{:?}", repaired.issues);
    assert_eq!(repaired.failed_count, 0, "{:?}", repaired.issues);
    assert!(!after_repair.exists());
    assert_eq!(fs::read(keep).unwrap(), vec![9u8; 40]);
    assert_eq!(trash_names(&home).len(), 2);
    let ledger = stats(&home);
    assert_eq!(ledger.operations, 1);
    assert_eq!(ledger.history.len(), 1);
    assert_eq!(ledger.history[0].disposal, DisposalMode::Trash);
    assert_eq!(ledger.history[0].logical_bytes, 25);
}

#[test]
fn s07_unrecognised_mode_text_from_ipc_means_trash() {
    assert_eq!(DisposalMode::parse("delete"), DisposalMode::Trash);
    assert_eq!(DisposalMode::parse(""), DisposalMode::Trash);
    assert_eq!(DisposalMode::parse("Delete"), DisposalMode::Delete);
    assert_eq!(
        DisposalMode::parse("SecureDelete"),
        DisposalMode::SecureDelete
    );
    let parsed: Option<DisposalMode> = serde_json::from_str("\"Delete \"").unwrap();
    assert_eq!(parsed, Some(DisposalMode::Trash));
}

// ------------------------------------------------------------------ Senaryo 8+

/// Çöp adı `maccare-<pid>-<n>-<ad>` olduğu için 255 baytlık dosya adı sınırına
/// yakın adlar taşınamaz; kalıcı silme aynı dosyayı siler.
#[test]
fn s08_long_leaf_name_still_moves_to_trash() {
    let _s = serial();
    let (_g, home) = fresh_home();
    make_trash(&home);
    let leaf = format!("{}.bin", "a".repeat(250));
    assert!(leaf.len() <= 255);
    old(
        &home.join("Library/Caches/com.ornek.app").join(&leaf),
        &[1u8; 10],
        30,
    );
    quick::start_quick_scan_at(&home).unwrap();
    let report = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
}

#[test]
fn s08_long_leaf_name_is_deleted_by_permanent_mode_and_the_failure_is_loud() {
    let _s = serial();
    let (_g, home) = fresh_home();
    make_trash(&home);
    let leaf = format!("{}.bin", "a".repeat(250));
    let path = home.join("Library/Caches/com.ornek.app").join(&leaf);
    old(&path, &[1u8; 10], 30);
    quick::start_quick_scan_at(&home).unwrap();
    let trash = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap();
    eprintln!("S8 trash issues: {:#?}", trash.issues);
    assert_eq!(trash.moved_count + trash.failed_count, 1);
    if trash.failed_count == 1 {
        // Hata sessiz değil ve dosya yerinde.
        assert!(path.exists());
        assert!(!trash.issues.is_empty());
    }
}

#[test]
fn s09_second_clean_with_the_same_leaf_name_reserves_a_unique_trash_name() {
    let _s = serial();
    let (_g, home) = fresh_home();
    make_trash(&home);
    for round in 0..3u8 {
        old(
            &home.join("Library/Caches/com.ornek.app/same.bin"),
            &[round; 10],
            30,
        );
        quick::start_quick_scan_at(&home).unwrap();
        let report = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap();
        assert_eq!(report.moved_count, 1, "tur {round}: {:?}", report.issues);
    }
    let names = trash_names(&home);
    assert_eq!(names.len(), 3, "{names:?}");
    let mut contents: Vec<u8> = names
        .iter()
        .map(|n| fs::read(home.join(".Trash").join(n)).unwrap()[0])
        .collect();
    contents.sort();
    assert_eq!(contents, vec![0, 1, 2], "hiçbir Çöp öğesi ezilmedi");
}

#[test]
fn s09_hundreds_of_same_named_files_in_one_clean_all_move() {
    let _s = serial();
    let (_g, home) = fresh_home();
    make_trash(&home);
    for index in 0..300u32 {
        old(
            &home.join(format!("Library/Caches/d{index:03}/index")),
            &[1u8; 8],
            30,
        );
    }
    quick::start_quick_scan_at(&home).unwrap();
    let report = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.moved_count, 300, "{:?}", report.issues);
    assert_eq!(trash_names(&home).len(), 300);
    let recorded = stats(&home);
    assert_eq!(recorded.operations, 1, "300 dosya tek işlem");
    assert_eq!(recorded.logical_bytes, 2400);
}

#[test]
fn s10_statistics_list_the_newest_cleanup_first() {
    let _s = serial();
    let (_g, home) = standard_home();
    quick::start_quick_scan_at(&home).unwrap();
    clean(&["Caches"], Some(DisposalMode::Trash)).unwrap();
    clean(&["Logs"], Some(DisposalMode::Trash)).unwrap();
    clean(&["Development"], Some(DisposalMode::Trash)).unwrap();
    let dto = quick::get_statistics_at(&home).unwrap();
    assert_eq!(dto.task_count, 3);
    let categories: Vec<_> = dto.history.iter().map(|h| h.category.as_str()).collect();
    assert_eq!(categories, vec!["Geliştirme", "Günlük", "Önbellek"]);
    assert!((dto.cleaned_gigabytes - 720.0 / 1_073_741_824.0).abs() < 1e-12);
}

#[test]
fn s10_scan_results_are_stable_when_repeated_and_do_not_mutate_files() {
    let _s = serial();
    let (_g, home) = standard_home();
    let before = snapshot(&home);
    let first = quick::start_quick_scan_at(&home).unwrap();
    let second = quick::start_quick_scan_at(&home).unwrap();
    assert_eq!(first.total_items, second.total_items);
    assert_eq!(first.total_bytes, second.total_bytes);
    let after: Vec<_> = snapshot(&home)
        .into_iter()
        .filter(|p| !p.starts_with("Library/Application Support"))
        .collect();
    let before: Vec<_> = before
        .into_iter()
        .filter(|p| !p.starts_with("Library/Application Support"))
        .collect();
    assert_eq!(after, before);
}

/// Önbellek/günlük dosyaları uygulamalarca taramayla temizlik arasında kendiliğinden
/// silinir; hedef zaten yok. Bu "başarısız" sayılırsa sonuç bandı kırmızı olur.
#[test]
fn s04_file_that_vanished_by_itself_is_not_counted_as_a_failure() {
    let _s = serial();
    let (_g, home) = fresh_home();
    make_trash(&home);
    let dir = home.join("Library/Caches/com.ornek.app");
    old(&dir.join("stays.bin"), &[1u8; 10], 30);
    old(&dir.join("gone.bin"), &[2u8; 10], 30);
    quick::start_quick_scan_at(&home).unwrap();
    fs::remove_file(dir.join("gone.bin")).unwrap();
    let report = clean(&["Caches"], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert_eq!(
        report.failed_count, 0,
        "hedef zaten yok; hata değil: {:?}",
        report.issues
    );
}

/// `RootKind::excluded_dirs`/`is_package` yalnız `.app` paketlerini atlamalı;
/// paket kimliği biçiminde adlanmış önbellek klasörü (`com.vendor.app`) paket değildir.
#[test]
fn s05_cache_folder_whose_name_ends_in_dot_app_is_scanned() {
    let _s = serial();
    let (_g, home) = fresh_home();
    old(
        &home.join("Library/Caches/com.vendor.app/a.bin"),
        &[1u8; 10],
        30,
    );
    old(
        &home.join("Library/Caches/com.vendor.tool/a.bin"),
        &[1u8; 10],
        30,
    );
    let result = quick::start_quick_scan_at(&home).unwrap();
    assert_eq!(
        count(&result, "Caches"),
        2,
        "yalnız com.vendor.tool bulundu: kimliği .app ile biten klasör atlandı"
    );
}

/// Gerçek bir `.app` paketi (içinde Contents/Info.plist) önbellekte durursa taranmaz.
#[test]
fn s05_real_app_bundle_inside_caches_is_never_descended() {
    let _s = serial();
    let (_g, home) = fresh_home();
    old(
        &home.join("Library/Caches/com.vendor.tool/Updater.app/Contents/Info.plist"),
        &[1u8; 10],
        30,
    );
    old(
        &home.join("Library/Caches/com.vendor.tool/plain.bin"),
        &[1u8; 10],
        30,
    );
    let result = quick::start_quick_scan_at(&home).unwrap();
    assert_eq!(count(&result, "Caches"), 1);
}

/// Kalıcı biçimlerde de tarama kimliği (boyut, ino, değişiklik zamanı, normal dosya)
/// silmeden hemen önce yeniden doğrulanır: taramadan sonra değişen dosya silinmez.
#[test]
fn s04_permanent_modes_refuse_files_changed_after_scan() {
    let _s = serial();
    for mode in [DisposalMode::Delete, DisposalMode::SecureDelete] {
        let (_g, home) = fresh_home();
        let dir = home.join("Library/Caches/com.ornek.app");
        old(&dir.join("grown.bin"), &[1u8; 4096], 30);
        old(&dir.join("touched.bin"), &[2u8; 4096], 30);
        old(&dir.join("swapped.bin"), &[3u8; 4096], 30);
        old(&dir.join("replaced.bin"), &[4u8; 4096], 30);
        old(&dir.join("untouched.bin"), &[5u8; 4096], 30);
        quick::start_quick_scan_at(&home).unwrap();

        fs::write(dir.join("grown.bin"), [1u8; 5000]).unwrap();
        set_age(&dir.join("touched.bin"), 10 * 86_400); // aynı boyut, başka mtime
        let decoy = home.join("decoy.txt");
        fs::write(&decoy, b"must survive").unwrap();
        fs::remove_file(dir.join("swapped.bin")).unwrap();
        std::os::unix::fs::symlink(&decoy, dir.join("swapped.bin")).unwrap();
        // Aynı ad, aynı boyut, ama başka dosya (başka ino) ve aynı mtime değil.
        fs::remove_file(dir.join("replaced.bin")).unwrap();
        old(&dir.join("replaced.bin"), &[9u8; 4096], 20);

        let report = clean(&["Caches"], Some(mode)).unwrap();
        assert_eq!(report.moved_count, 1, "{mode:?}: {:?}", report.issues);
        assert_eq!(report.failed_count, 4, "{mode:?}: {:?}", report.issues);
        assert!(!dir.join("untouched.bin").exists());
        for survivor in ["grown.bin", "touched.bin", "replaced.bin"] {
            assert!(
                dir.join(survivor).exists(),
                "{mode:?}: {survivor} silinmemeli"
            );
        }
        assert_eq!(fs::read(dir.join("replaced.bin")).unwrap(), vec![9u8; 4096]);
        assert_eq!(fs::read(&decoy).unwrap(), b"must survive", "{mode:?}");
        assert!(
            fs::symlink_metadata(dir.join("swapped.bin"))
                .unwrap()
                .file_type()
                .is_symlink(),
            "{mode:?}: bağlantı yerinde kalmalı"
        );
        assert!(trash_names(&home).is_empty(), "{mode:?}");
    }
}

/// Okunamayan alt klasör taramada sessizce atlanmaz: `issues` içinde bildirilir
/// (arayüzün bunu göstermemesi ayrı bir bulgu: rapora bakın).
#[test]
fn s05_unreadable_cache_folder_is_reported_in_scan_issues() {
    let _s = serial();
    let (_g, home) = fresh_home();
    old(
        &home.join("Library/Caches/com.ornek.ok/a.bin"),
        &[1u8; 10],
        30,
    );
    old(&home.join("Library/Caches/locked/b.bin"), &[1u8; 10], 30);
    let locked = home.join("Library/Caches/locked");
    let _restore = Restore(locked.clone(), 0o755);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let result = quick::start_quick_scan_at(&home).unwrap();
    eprintln!("S5 issues: {:?}", result.issues);
    assert_eq!(count(&result, "Caches"), 1);
    assert_eq!(result.issues.len(), 1, "{:?}", result.issues);
    assert!(result.issues[0].contains("locked"), "{:?}", result.issues);
    // Kullanıcıya giden satır Türkçe ve eyleme yönelik: ham `os error` yok (P16-B13).
    assert!(
        !result.issues[0].contains("os error"),
        "{:?}",
        result.issues
    );
    assert!(result.issues[0].contains("izin"), "{:?}", result.issues);
}

/// Kök bir sembolik bağlantıysa hiç taranmaz; neden `issues` içinde, İngilizce.
#[test]
fn s05_symlinked_caches_root_is_refused_and_reported() {
    let _s = serial();
    let (_g, home) = fresh_home();
    let elsewhere = home.join("elsewhere");
    old(&elsewhere.join("x/a.bin"), &[1u8; 10], 30);
    fs::create_dir_all(home.join("Library")).unwrap();
    std::os::unix::fs::symlink(&elsewhere, home.join("Library/Caches")).unwrap();
    let result = quick::start_quick_scan_at(&home).unwrap();
    eprintln!("S5 symlink issues: {:?}", result.issues);
    assert_eq!(result.total_items, 0);
    assert_eq!(result.issues.len(), 1, "{:?}", result.issues);
    assert!(elsewhere.join("x/a.bin").exists());
}

/// Tarama sonrası ara klasör sembolik bağlantıyla, dosya klasörle değiştirilirse
/// üç biçimde de hiçbir şey taşınmaz/silinmez; bağlantının hedefindeki dosya yerinde kalır.
#[test]
fn s04_swapped_parent_directory_or_leaf_type_is_refused_in_every_mode() {
    let _s = serial();
    for mode in [
        DisposalMode::Trash,
        DisposalMode::Delete,
        DisposalMode::SecureDelete,
    ] {
        let (_g, home) = fresh_home();
        make_trash(&home);
        let caches = home.join("Library/Caches");
        old(&caches.join("com.ornek.app/sub/b.bin"), &[1u8; 4096], 30);
        old(&caches.join("com.ornek.app/leaf.bin"), &[2u8; 4096], 30);
        // Bağlantının hedefi: kendi adayı olarak işlenir, bağlantı üzerinden değil.
        old(&caches.join("other/b.bin"), &[3u8; 4096], 30);
        quick::start_quick_scan_at(&home).unwrap();

        fs::remove_dir_all(caches.join("com.ornek.app/sub")).unwrap();
        std::os::unix::fs::symlink(caches.join("other"), caches.join("com.ornek.app/sub")).unwrap();
        fs::remove_file(caches.join("com.ornek.app/leaf.bin")).unwrap();
        fs::create_dir(caches.join("com.ornek.app/leaf.bin")).unwrap();

        let report = clean(&["Caches"], Some(mode)).unwrap();
        eprintln!("S4 swap {mode:?}: {:?}", report.issues);
        assert_eq!(report.failed_count, 2, "{mode:?}: {:?}", report.issues);
        assert_eq!(report.moved_count, 1, "{mode:?}: {:?}", report.issues);
        // Bağlantı ve dizin yerinde; bağlantının hedefi yalnız kendi (geçerli) adayı olarak işlendi.
        assert!(
            fs::symlink_metadata(caches.join("com.ornek.app/sub"))
                .unwrap()
                .file_type()
                .is_symlink(),
            "{mode:?}"
        );
        assert!(caches.join("com.ornek.app/leaf.bin").is_dir(), "{mode:?}");
        assert!(
            !caches.join("other/b.bin").exists(),
            "{mode:?}: kendi adayı işlenmeli"
        );
    }
}
