//! Hızlı/Derin tarama durumu tek ve küreseldir (`LAST_SCAN`): Genel Bakış ile Hızlı Temizlik
//! aynı durumu paylaşır. Taramanın kimliği (`state_id`) temizlikte geri gönderilir; başka bir
//! ekran yeniden taradıysa temizlik sessizce 0 öğe döndürmez, açıkça reddedilir.
//! Yalnız tempdir kullanır; testler küresel duruma dokunduğu için sıralıdır.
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
    path::Path,
    sync::{Mutex, MutexGuard},
    time::{Duration, SystemTime},
};

use model::DisposalMode;
use tauri_commands::quick;

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Gerçek baytlı dosya, `days` gün önce değişmiş.
fn aged(path: &Path, bytes: usize, days: u64) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, vec![7u8; bytes]).unwrap();
    std::fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(days * 86_400))
        .unwrap();
    support::own_cache_of(path);
}

fn home_with_cache_and_old_download() -> (tempfile::TempDir, std::path::PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    aged(&home.join("Library/Caches/com.vendor.tool/a.bin"), 2048, 30);
    aged(&home.join("Downloads/old.dmg"), 4096, 45);
    (guard, home)
}

fn clean(
    state_id: Option<u64>,
    categories: &[&str],
) -> Result<tauri_commands::quick::CleanReportDto, String> {
    let categories: Vec<String> = categories.iter().map(|c| (*c).to_owned()).collect();
    quick::perform_quick_clean_for(state_id, &categories, None, Some(DisposalMode::Delete))
}

#[test]
fn a_clean_for_a_replaced_scan_is_refused_not_silently_zeroed() {
    let _serial = serial();
    let (_guard, home) = home_with_cache_and_old_download();
    // Genel Bakış: Derin Analiz (İndirilenler dahil).
    let overview = quick::start_deep_scan_at(
        &home,
        &quick::DeepScanOptions {
            downloads: true,
            large_files: false,
        },
    )
    .unwrap();
    // Hızlı Temizlik: yeni tarama durumu değiştirir (İndirilenler artık yok).
    let quick_clean_scan = quick::start_quick_scan_at(&home).unwrap();
    assert_ne!(overview.state_id, quick_clean_scan.state_id);

    let error = clean(Some(overview.state_id), &["Downloads"]).unwrap_err();
    assert!(
        error.contains("güncel değil") && error.contains("yeniden tarayın"),
        "{error}"
    );
    assert!(
        home.join("Downloads/old.dmg").is_file(),
        "hiçbir şey silinmemeli"
    );
    assert!(home.join("Library/Caches/com.vendor.tool/a.bin").is_file());

    // Durum tüketilmedi: güncel taramanın kimliğiyle temizlik çalışır.
    let report = clean(Some(quick_clean_scan.state_id), &["Caches"]).unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
    assert!(!home.join("Library/Caches/com.vendor.tool/a.bin").exists());
}

#[test]
fn the_scan_id_survives_a_partial_clean() {
    let _serial = serial();
    let (_guard, home) = home_with_cache_and_old_download();
    let scan = quick::start_deep_scan_at(
        &home,
        &quick::DeepScanOptions {
            downloads: true,
            large_files: false,
        },
    )
    .unwrap();
    // Seçilmeyen kategori korunur ve aynı kimlikle temizlenebilir kalır.
    let first = clean(Some(scan.state_id), &["Caches"]).unwrap();
    assert_eq!(first.moved_count, 1, "{first:?}");
    let second = clean(Some(scan.state_id), &["Downloads"]).unwrap();
    assert_eq!(second.moved_count, 1, "{second:?}");
    assert!(!home.join("Downloads/old.dmg").exists());
}

#[test]
fn without_a_scan_id_the_current_state_is_cleaned_as_before() {
    let _serial = serial();
    let (_guard, home) = home_with_cache_and_old_download();
    quick::start_quick_scan_at(&home).unwrap();
    let report = clean(None, &["Caches"]).unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
}

#[test]
fn a_consumed_state_still_asks_for_a_new_scan() {
    let _serial = serial();
    let (_guard, home) = home_with_cache_and_old_download();
    let scan = quick::start_quick_scan_at(&home).unwrap();
    clean(Some(scan.state_id), &["Caches"]).unwrap();
    let error = clean(Some(scan.state_id), &["Caches"]).unwrap_err();
    assert!(error.contains("Önce tarama yapılmalıdır"), "{error}");
}
