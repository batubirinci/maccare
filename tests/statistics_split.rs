//! İstatistikler: Çöp'e taşınan bayt yer açmaz. Geri açılan alan (kalıcı/güvenli silme ve boşaltılan
//! Çöp) taşınan alandan ayrı tutulur, günlük satırı biçimi taşır, Çöp'ü boşaltma kaydedilir.
//! Yalnız tempdir kullanır.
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
    fs,
    path::{Path, PathBuf},
};

use model::DisposalMode;
use persistence::{LocalStore, OperationKind, StatsCategory};
use tauri_commands::{quick, system};

const GIB: f64 = 1_073_741_824.0;

fn home() -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    (guard, home)
}

fn write(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![1u8; bytes]).unwrap();
}

fn record(home: &Path, kind: OperationKind, mode: DisposalMode, bytes: u64) {
    LocalStore::for_home(home)
        .unwrap()
        .record_disposed_batch(kind, StatsCategory::Cache, mode, &[bytes])
        .unwrap();
}

fn statistics(home: &Path) -> persistence::Statistics {
    LocalStore::for_home(home).unwrap().load_statistics().value
}

// --- iki toplam: geri açılan ve Çöp'e taşınan ---

#[test]
fn freed_and_trashed_bytes_are_split_by_how_the_items_left_the_folder() {
    let (_guard, home) = home();
    record(&home, OperationKind::QuickClean, DisposalMode::Trash, 100);
    record(&home, OperationKind::QuickClean, DisposalMode::Delete, 40);
    record(
        &home,
        OperationKind::SelectedFolder,
        DisposalMode::SecureDelete,
        10,
    );
    record(&home, OperationKind::TrashEmptied, DisposalMode::Delete, 70);

    let dto = quick::get_statistics_at(&home).unwrap();
    assert_eq!(dto.trashed_bytes, 100, "Çöp'e taşınan alan yer açmaz");
    assert_eq!(
        dto.freed_bytes, 120,
        "kalıcı 40 + güvenli 10 + boşaltılan 70"
    );
    assert_eq!(dto.task_count, 4);
    // Eski toplam (taşınan + silinen) boşaltılan Çöp'ü ikinci kez saymaz.
    assert!(
        (dto.cleaned_gigabytes - 150.0 / GIB).abs() < 1e-12,
        "{}",
        dto.cleaned_gigabytes
    );
}

#[test]
fn an_untouched_ledger_reports_zero_for_both_totals() {
    let (_guard, home) = home();
    let dto = quick::get_statistics_at(&home).unwrap();
    assert_eq!((dto.freed_bytes, dto.trashed_bytes), (0, 0));
}

#[test]
fn legacy_rows_without_a_disposal_count_as_moved_to_the_trash() {
    let (_guard, home) = home();
    let store = LocalStore::for_home(&home).unwrap();
    drop(store);
    let dir = home.join("Library/Application Support/MacCare");
    fs::write(
        dir.join("statistics.toml"),
        "operations = 1\nlogical_bytes = 300\n\n[[history]]\nkind = \"QuickClean\"\nlogical_bytes = 300\nat_unix_seconds = 1700000000\n",
    )
    .unwrap();
    let dto = quick::get_statistics_at(&home).unwrap();
    assert_eq!((dto.trashed_bytes, dto.freed_bytes), (300, 0));
    assert_eq!(dto.history[0].disposal, "Trash");
}

// --- günlük satırı: silme biçimi ve işlem türü (P18-B9) ---

#[test]
fn history_rows_carry_the_disposal_and_the_kind() {
    let (_guard, home) = home();
    record(&home, OperationKind::QuickClean, DisposalMode::Trash, 1);
    record(
        &home,
        OperationKind::Application,
        DisposalMode::SecureDelete,
        2,
    );
    record(&home, OperationKind::TrashEmptied, DisposalMode::Delete, 3);

    let dto = quick::get_statistics_at(&home).unwrap();
    let rows: Vec<(&str, &str, &str)> = dto
        .history
        .iter()
        .map(|row| {
            (
                row.operation.as_str(),
                row.kind.as_str(),
                row.disposal.as_str(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("Çöp Sepeti Boşaltma", "TrashEmptied", "Delete"),
            ("Uygulama Kaldırma", "Application", "SecureDelete"),
            ("Hızlı Temizlik", "QuickClean", "Trash"),
        ],
        "en yeni başta"
    );
}

// --- Çöp'ü boşaltma geri açılan alan olarak kaydedilir ---

#[test]
fn emptying_the_trash_records_the_bytes_that_came_back() {
    let (_guard, home) = home();
    write(&home.join(".Trash/a.bin"), 10);
    write(&home.join(".Trash/folder/b.bin"), 5);

    let report = system::empty_trash_at(&home, false).unwrap();
    assert_eq!(report.freed_bytes, 15, "{report:?}");

    let stats = statistics(&home);
    let entry = stats.history.last().expect("boşaltma günlüğe yazılmalı");
    assert_eq!(entry.kind, OperationKind::TrashEmptied);
    assert_eq!(entry.logical_bytes, 15);
    assert_eq!(entry.disposal, DisposalMode::Delete);
    assert_eq!(stats.operations, 1);
    assert_eq!(
        stats.logical_bytes, 0,
        "temizlenen toplamına girmez: taşınırken zaten sayıldı"
    );
    let dto = quick::get_statistics_at(&home).unwrap();
    assert_eq!((dto.freed_bytes, dto.trashed_bytes), (15, 0));
}

#[test]
fn secure_emptying_is_recorded_as_a_secure_delete() {
    let (_guard, home) = home();
    write(&home.join(".Trash/a.bin"), 8);
    system::empty_trash_at(&home, true).unwrap();
    let entry = statistics(&home).history.pop().expect("kayıt");
    assert_eq!(entry.disposal, DisposalMode::SecureDelete);
}

#[test]
fn an_empty_or_missing_trash_leaves_no_record() {
    let (_guard, home) = home();
    // Çöp klasörü hiç yok.
    system::empty_trash_at(&home, false).unwrap();
    assert!(statistics(&home).history.is_empty());
    // Çöp boş.
    fs::create_dir_all(home.join(".Trash")).unwrap();
    system::empty_trash_at(&home, false).unwrap();
    let stats = statistics(&home);
    assert!(
        stats.history.is_empty() && stats.operations == 0,
        "{stats:?}"
    );
}

#[test]
fn emptying_the_trash_respects_the_statistics_opt_out() {
    let (_guard, home) = home();
    let store = LocalStore::for_home(&home).unwrap();
    let preferences = persistence::Preferences {
        keep_local_statistics: false,
        ..Default::default()
    };
    store.save_preferences(&preferences).unwrap();
    write(&home.join(".Trash/a.bin"), 10);

    let report = system::empty_trash_at(&home, false).unwrap();
    assert_eq!(report.removed_count, 1, "{report:?}");
    assert!(
        statistics(&home).history.is_empty(),
        "gizlilik kapalıyken yazım yok"
    );
}
