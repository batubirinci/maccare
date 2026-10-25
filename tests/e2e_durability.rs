//! Uçtan uca kalıcılık testleri: yeniden başlatma, bozuk depo dayanıklılığı,
//! yarida kesilen temizlik ve yerel istatistik gizlilik tercihi.
//!
//! Güvenlik sözleşmesi (AGENTS.md): her test yalnızca `tempfile::tempdir()`
//! altındaki sahte bir "ev" kullanır; `LocalStore::for_home` bu sahte evin
//! altındaki `Library/Application Support/MacCare` dizinini açar/oluşturur.
//! Gerçek `~/Library/Application Support/MacCare` asla okunmaz veya yazılmaz.
//! Çöp Sepeti akışları ya sahte backend ile ya da yalnızca sahte evin
//! `.Trash` dizinine taşıyan `SystemTrash` ile sınanır; kalıcı silme yoktur.

#![allow(dead_code)]

#[path = "../src/cleanup.rs"]
mod cleanup;
#[allow(dead_code)]
#[path = "../src/eraser.rs"]
mod eraser;
#[path = "../src/model.rs"]
mod model;
#[path = "../src/motion.rs"]
mod motion;
#[path = "../src/persistence.rs"]
mod persistence;
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[path = "../src/theme.rs"]
mod theme;

use std::{fs, io, path::PathBuf, sync::atomic::AtomicBool};

use cleanup::{SelectedCleanupGroup, SelectedCleanupPlan};
use persistence::{LocalStore, OperationKind, Preferences, Statistics, StatsCategory};
use scanner::selected::{self, SelectedRoot};
use theme::Appearance;

/// Sahte evin altındaki depo dizini (`for_home` sözleşmesi).
fn store_dir_of(home: &std::path::Path) -> PathBuf {
    home.join("Library/Application Support/MacCare")
}

fn assert_is_default_statistics(value: &Statistics) {
    assert_eq!(value.operations, 0, "operations varsayılana düşmeli");
    assert_eq!(value.logical_bytes, 0, "logical_bytes varsayılana düşmeli");
    assert!(value.history.is_empty(), "history varsayılana düşmeli");
}

/// (a) Restart: aynı sahte ev üzerinde yeni `LocalStore` örneği açmak
/// (uygulama yeniden başlamış gibi) değerleri ve geçmişi birebir korumalı.
#[test]
fn restart_preserves_statistics_and_preferences_exactly() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();

    let preferences = Preferences {
        quick_clean_age_days: 14,
        keep_local_statistics: true,
        appearance: Appearance::Dark,
        protected_cookie_domains: vec!["example.com".to_owned()],
        ..Preferences::default()
    };

    // İlk "çalışma": ayarlar kaydedilir, iki başarılı işlem yazılır.
    let before = {
        let store = LocalStore::for_home(&home).unwrap();
        store.save_preferences(&preferences).unwrap();
        store
            .record_success_batch_with_category(
                OperationKind::QuickClean,
                StatsCategory::Cache,
                &[10, 20],
            )
            .unwrap();
        store
            .record_success_batch_with_category(
                OperationKind::SelectedFolder,
                StatsCategory::Duplicate,
                &[5],
            )
            .unwrap();
        let value = store.load_statistics().value;
        assert_eq!(value.operations, 2, "iki temizlik = iki işlem");
        assert_eq!(value.logical_bytes, 35);
        assert_eq!(value.history.len(), 2);
        assert_eq!(value.history[0].kind, OperationKind::QuickClean);
        assert_eq!(value.history[1].kind, OperationKind::SelectedFolder);
        assert_eq!(value.history[0].logical_bytes, 30);
        assert_eq!(value.history[0].category, StatsCategory::Cache);
        assert_eq!(value.history[1].category, StatsCategory::Duplicate);
        value
    };
    // Depo dosyası yalnızca sahte evin altında oluşmalı.
    assert!(
        store_dir_of(&home).join("statistics.toml").is_file(),
        "istatistik dosyası sahte evin depo dizininde olmalı"
    );

    // "Yeniden başlatma": yepyeni örnek aynı veriyi birebir yükler.
    let reopened = LocalStore::for_home(&home).unwrap();
    let after = reopened.load_statistics().value;
    assert_eq!(after.operations, before.operations);
    assert_eq!(after.logical_bytes, before.logical_bytes);
    assert_eq!(after.history.len(), before.history.len());
    for (index, (old, new)) in before.history.iter().zip(&after.history).enumerate() {
        assert_eq!(
            old.kind, new.kind,
            "yeniden başlatma {index}. işlem türünü bozdu"
        );
        assert_eq!(
            old.logical_bytes, new.logical_bytes,
            "yeniden başlatma {index}. işlem boyutunu bozdu"
        );
        assert_eq!(
            old.at_unix_seconds, new.at_unix_seconds,
            "yeniden başlatma {index}. zaman damgasını bozdu"
        );
        assert_eq!(
            old.category, new.category,
            "yeniden başlatma {index}. kategoriyi bozdu"
        );
    }
    // Ayarlar da yeniden başlatmadan birebir kalmalı.
    assert_eq!(reopened.load_preferences().value, preferences);
}

/// (b) Dayanıklılık — yarım kalmış JSON içeriği: açılış paniklememeli,
/// tanımlı varsayılana düşmeli ve bozuk dosya sessizce yeniden yazılmamalı.
#[test]
fn half_written_json_store_falls_back_to_defaults_without_panic() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    LocalStore::for_home(&home).unwrap();
    let dir = store_dir_of(&home);
    let garbage: &[u8] = b"{\"operations\": 3, \"logical_bytes\": 120, \"history\": [";
    fs::write(dir.join("statistics.toml"), garbage).unwrap();

    let store = LocalStore::for_home(&home).unwrap();
    let loaded = store.load_statistics();
    assert_is_default_statistics(&loaded.value);
    assert!(
        loaded.issue.is_some(),
        "bozuk depo bir sorun iletisi bildirmeli"
    );
    // Yükleme kaynak dosyayı yeniden yazmaz.
    assert_eq!(fs::read(dir.join("statistics.toml")).unwrap(), garbage);

    // Geçerli ayarlarla bile bozuk defterin üzerine yazılmaz: hata döner,
    // baytlar yerinde kalır (kurtarılabilir veri yok edilmez).
    let error = store
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Cache, &[7])
        .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    // Türkçe ve çıkış yolunu söyler (P18-B4).
    assert!(error.to_string().contains("statistics.toml"), "{error}");
    assert!(error.to_string().contains("bozuk"), "{error}");
    assert_eq!(fs::read(dir.join("statistics.toml")).unwrap(), garbage);
}

/// (b) Dayanıklılık — yarım kalmış TOML (geçerli önek + kesik tablo) ve
/// dosya yerine dizin: her ikisi de tanımlı varsayılana düşmeli.
#[test]
fn truncated_toml_and_directory_store_fall_back_to_defaults() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    LocalStore::for_home(&home).unwrap();
    let dir = store_dir_of(&home);
    fs::write(
        dir.join("statistics.toml"),
        b"operations = 3\nlogical_bytes = 35\n[[history]]",
    )
    .unwrap();

    let store = LocalStore::for_home(&home).unwrap();
    let loaded = store.load_statistics();
    assert_is_default_statistics(&loaded.value);
    assert!(loaded.issue.is_some());

    // Dosya yerinde bir dizinse de açılış paniklememeli.
    let temp2 = tempfile::tempdir().unwrap();
    let home2 = temp2.path().canonicalize().unwrap();
    LocalStore::for_home(&home2).unwrap();
    fs::create_dir(store_dir_of(&home2).join("statistics.toml")).unwrap();
    let store2 = LocalStore::for_home(&home2).unwrap();
    let loaded2 = store2.load_statistics();
    assert_is_default_statistics(&loaded2.value);
    assert!(loaded2.issue.is_some());
}

/// (b) Dayanıklılık — ayar dosyası bozuksa istatistik yazımı "kapalıya düşer":
/// hiçbir istatistik dosyası oluşturulmaz (gizlilik yönünde güvenli durum).
#[test]
fn corrupt_preferences_fail_closed_and_write_no_statistics() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let store = LocalStore::for_home(&home).unwrap();
    fs::write(
        store_dir_of(&home).join("preferences.toml"),
        b"quick_clean_age_days = ",
    )
    .unwrap();

    let loaded = store.load_preferences();
    assert_eq!(loaded.value, Preferences::default());
    assert!(loaded.issue.is_some());

    // Yazılmaz ama sessiz de geçilmez: temizlik raporuna girecek Türkçe bir hata döner (P18-B5).
    let skipped = store
        .record_success_batch_with_category(
            OperationKind::QuickClean,
            StatsCategory::Cache,
            &[10, 20],
        )
        .unwrap_err();
    assert!(
        skipped.to_string().contains("preferences.toml"),
        "{skipped}"
    );
    assert!(
        !store_dir_of(&home).join("statistics.toml").exists(),
        "ayar dosyası okunamıyorsa istatistik yazılmamalı"
    );
    assert_is_default_statistics(&store.load_statistics().value);
}

/// (c) Temizlik yarısında hata: gerçek `SystemTrash`, sahte evin `.Trash`'ine
/// taşır. Taranmış bir dosya hareket ettirilirse yeniden doğrulama hatası
/// alır; taşınanlar Çöp Sepeti'nde geri alınabilir kalır, istatistik yalnız
/// başarılı kısmı içerir ve yeniden başlatma sonrası da öyle kalır.
#[cfg(target_os = "macos")]
#[test]
fn cleanup_midway_failure_keeps_ledger_and_trash_recoverable() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    fs::create_dir(home.join(".Trash")).unwrap();
    let chosen = home.join("chosen");
    fs::create_dir(&chosen).unwrap();
    let payload_alpha = vec![0x61; 10];
    let payload_beta = vec![0x62; 20];
    let payload_gamma = vec![0x63; 30];
    fs::write(chosen.join("alpha"), &payload_alpha).unwrap();
    fs::write(chosen.join("beta"), &payload_beta).unwrap();
    fs::write(chosen.join("gamma"), &payload_gamma).unwrap();

    let root = SelectedRoot::open(&chosen).unwrap();
    let files = selected::walk(&root, &AtomicBool::new(false), |_| {}).files;
    assert_eq!(files.len(), 3);

    // Taramadan sonra ortadaki dosyayı değiştir: taşıma anında kimlik hatası.
    let mutated = b"mutated".to_vec();
    fs::write(chosen.join("beta"), &mutated).unwrap();

    let plan = SelectedCleanupPlan {
        groups: vec![SelectedCleanupGroup {
            keeper: None,
            files,
        }],
        confirmed: true,
    };
    let home_capability = scanner::open_verified_home(&home).unwrap();
    let report = cleanup::move_selected_plan(
        &home_capability,
        &root,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &mut cleanup::SystemTrash::default(),
    )
    .unwrap();

    assert_eq!((report.moved, report.failed), (2, 1));
    assert_eq!(report.outcomes.len(), 3);
    for (path, outcome) in &report.outcomes {
        let is_beta = path.file_name().unwrap() == "beta";
        assert_eq!(
            outcome.is_err(),
            is_beta,
            "beklenmeyen sonuç: {} -> {:?}",
            path.display(),
            outcome
        );
    }

    // Başarısız dosya yerinde ve uygulamaca dokunulmamış.
    assert_eq!(fs::read(chosen.join("beta")).unwrap(), mutated);
    let remaining: Vec<String> = fs::read_dir(&chosen)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(remaining, vec!["beta".to_owned()]);

    // Taşınan iki dosya Çöp Sepeti'nde geri alınabilir biçimde duruyor;
    // hiçbir bayt kalıcı olarak silinmedi.
    let trash_payloads: Vec<Vec<u8>> = fs::read_dir(home.join(".Trash"))
        .unwrap()
        .map(|entry| fs::read(entry.unwrap().path()).unwrap())
        .collect();
    assert_eq!(trash_payloads.len(), 2, "Çöp Sepeti'nde tam iki öğe olmalı");
    assert!(trash_payloads.contains(&payload_alpha));
    assert!(trash_payloads.contains(&payload_gamma));

    // İstatistik yalnız başarılı kısmı içerir (views/selected_folder.rs
    // akışının aynısı: yalnız başarılı sonuçların boyutları yazılır).
    let store = LocalStore::for_home(&home).unwrap();
    let sizes: Vec<u64> = plan
        .groups
        .iter()
        .flat_map(|group| &group.files)
        .zip(&report.outcomes)
        .filter_map(|(file, item)| item.1.is_ok().then_some(file.identity.size))
        .collect();
    assert_eq!(sizes.len(), 2);
    assert_eq!(sizes.iter().sum::<u64>(), 40);
    assert!(
        !sizes.contains(&20),
        "başarısız dosyanın boyutu yazılmamalı"
    );
    store
        .record_success_batch_with_category(
            OperationKind::SelectedFolder,
            StatsCategory::Other,
            &sizes,
        )
        .unwrap();
    let statistics = store.load_statistics().value;
    assert_eq!(statistics.operations, 1, "kısmi temizlik de tek işlem");
    assert_eq!(statistics.logical_bytes, 40);

    // Yeniden başlatma sonrası da defter yalnız başarılı kısmı korur.
    drop(store);
    let reopened = LocalStore::for_home(&home).unwrap();
    let statistics = reopened.load_statistics().value;
    assert_eq!((statistics.operations, statistics.logical_bytes), (1, 40));
    assert_eq!(statistics.history.len(), 1);
    assert_eq!(
        statistics.history[0].logical_bytes, 40,
        "satır yalnız başarılı dosyaların toplamıdır; başarısız 20 baytlık dosya yok"
    );
}

/// Sahte Çöp Sepeti backend'i: belirli bir dosyada deterministik hata enjekte
/// eder, kalanları kaydeder (kalıcı silme yok, yalnızca kayıt).
#[derive(Default)]
struct FailingFakeTrash {
    moved: Vec<PathBuf>,
    fail_on: PathBuf,
}

impl cleanup::SelectedTrashBackend for FailingFakeTrash {
    fn move_selected(
        &mut self,
        _home: &cap_std::fs::Dir,
        _root: &SelectedRoot,
        file: &selected::SelectedFile,
    ) -> io::Result<()> {
        if file.relative_path == self.fail_on {
            Err(io::Error::other("enjekte edilen yarım taşıma hatası"))
        } else {
            self.moved.push(file.relative_path.clone());
            Ok(())
        }
    }
}

/// (c) Temizlik yarısında hata (sahte backend): başarısız öğe hiç taşınmaz,
/// taşınan öğeler tutarlı kalır ve istatistik yalnız başarılı kısmı yazar.
#[test]
fn fake_backend_midway_error_moves_only_healthy_items_and_records_only_successes() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let chosen = home.join("chosen");
    fs::create_dir(&chosen).unwrap();
    fs::write(chosen.join("first"), vec![0x11; 100]).unwrap();
    fs::write(chosen.join("second"), vec![0x22; 200]).unwrap();
    fs::write(chosen.join("third"), vec![0x33; 300]).unwrap();

    let root = SelectedRoot::open(&chosen).unwrap();
    let files = selected::walk(&root, &AtomicBool::new(false), |_| {}).files;
    assert_eq!(files.len(), 3);
    let plan = SelectedCleanupPlan {
        groups: vec![SelectedCleanupGroup {
            keeper: None,
            files,
        }],
        confirmed: true,
    };
    let home_capability = scanner::open_verified_home(&home).unwrap();
    let mut backend = FailingFakeTrash {
        fail_on: PathBuf::from("second"),
        ..FailingFakeTrash::default()
    };
    let report = cleanup::move_selected_plan(
        &home_capability,
        &root,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &mut backend,
    )
    .unwrap();

    assert_eq!((report.moved, report.failed), (2, 1));
    // Başarısız öğe backend'e hiç ulaşmadı; yalnız sağlıklı ikisi taşındı.
    assert!(!backend.moved.contains(&PathBuf::from("second")));
    assert_eq!(backend.moved.len(), 2);
    // Kaynak dosyaların tümü yerinde: sahte backend hiçbir şey silmedi.
    for name in ["first", "second", "third"] {
        assert!(chosen.join(name).is_file(), "{name} yerinde olmalı");
    }

    // İstatistik yalnız başarılı kısmı içermeli (100 + 300).
    let store = LocalStore::for_home(&home).unwrap();
    let sizes: Vec<u64> = plan
        .groups
        .iter()
        .flat_map(|group| &group.files)
        .zip(&report.outcomes)
        .filter_map(|(file, item)| item.1.is_ok().then_some(file.identity.size))
        .collect();
    assert_eq!(sizes.iter().sum::<u64>(), 400);
    assert!(!sizes.contains(&200));
    store
        .record_success_batch_with_category(
            OperationKind::SelectedFolder,
            StatsCategory::Other,
            &sizes,
        )
        .unwrap();
    let statistics = store.load_statistics().value;
    assert_eq!(statistics.operations, 1, "kısmi temizlik de tek işlem");
    assert_eq!(statistics.logical_bytes, 400);
}

/// (d) Gizlilik tercihi: `keep_local_statistics = false` iken yeniden başlatma
/// sonrası bile hiçbir yerel istatistik dosyası yazılmamalı; tercih geri
/// açıldığında kayıt çalışmalı.
#[test]
fn privacy_opt_out_writes_no_statistics_anywhere() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let dir = store_dir_of(&home);
    {
        let store = LocalStore::for_home(&home).unwrap();
        let preferences = Preferences {
            keep_local_statistics: false,
            ..Preferences::default()
        };
        store.save_preferences(&preferences).unwrap();
    }

    // "Yeniden başlatma": kayıtlı tercih (bellek içi durum değil) yönetir.
    let reopened = LocalStore::for_home(&home).unwrap();
    assert!(!reopened.load_preferences().value.keep_local_statistics);
    reopened
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Cache, &[100])
        .unwrap();
    reopened
        .record_success_batch_with_category(
            OperationKind::Application,
            StatsCategory::Application,
            &[1, 2, 3],
        )
        .unwrap();
    // Boş toplu kayıt da dosya oluşturmamalı.
    reopened
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Log, &[])
        .unwrap();

    assert!(
        !dir.join("statistics.toml").exists(),
        "gizlilik tercihi kapalıyken istatistik dosyası yazılmamalı"
    );
    assert_is_default_statistics(&reopened.load_statistics().value);
    // Depo dizininde yarım yazılmış geçici kalıntı da olmamalı.
    let names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        names
            .iter()
            .all(|name| name == "preferences.toml" || name == ".state.lock"),
        "depo dizininde beklenmeyen dosya: {names:?}"
    );

    // Tercihi geri açınca kayıt çalışır ve yalnız o andan sonrası yazılır.
    let mut preferences = Preferences {
        keep_local_statistics: true,
        ..Preferences::default()
    };
    reopened.save_preferences(&preferences).unwrap();
    reopened
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Cache, &[100])
        .unwrap();
    let statistics = reopened.load_statistics().value;
    assert_eq!((statistics.operations, statistics.logical_bytes), (1, 100));
    assert!(dir.join("statistics.toml").is_file());
    preferences.keep_local_statistics = false;
    reopened.save_preferences(&preferences).unwrap();
}
