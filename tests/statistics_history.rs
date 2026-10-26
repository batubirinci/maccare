//! İstatistik defteri: bir temizlik = bir işlem, günlük en yeniden eskiye.
//! Yalnız tempdir kullanır; gerçek `~/Library/Application Support/MacCare` açılmaz.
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

use persistence::{LocalStore, OperationKind, StatsCategory};
use tauri_commands::quick;

#[test]
fn one_cleanup_batch_is_one_operation_with_summed_bytes() {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    let store = LocalStore::for_home(&home).unwrap();

    // 3 dosyalık tek temizlik: "Başarılı İşlem" 3 değil 1 olmalı.
    store
        .record_success_batch_with_category(
            OperationKind::QuickClean,
            StatsCategory::Cache,
            &[10, 20, 30],
        )
        .unwrap();

    let stats = store.load_statistics().value;
    assert_eq!(stats.operations, 1, "dosya başına değil temizlik başına");
    assert_eq!(stats.history.len(), 1, "tek temizlik tek günlük satırı");
    assert_eq!(stats.history[0].logical_bytes, 60);
    assert_eq!(stats.logical_bytes, 60, "toplam kazanılan alan değişmez");
}

#[test]
fn statistics_dto_lists_the_newest_cleanup_first() {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    let store = LocalStore::for_home(&home).unwrap();
    store
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Cache, &[10])
        .unwrap();
    store
        .record_success_batch_with_category(
            OperationKind::SelectedFolder,
            StatsCategory::Duplicate,
            &[20],
        )
        .unwrap();

    let dto = quick::get_statistics_at(&home).unwrap();

    // Arayüz ilk 15 satırı gösterir: en yeni başta olmalı.
    let categories: Vec<&str> = dto.history.iter().map(|h| h.category.as_str()).collect();
    assert_eq!(categories, vec!["Çift dosya", "Önbellek"]);
    assert_eq!(dto.task_count, 2);
}
