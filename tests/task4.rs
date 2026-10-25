use std::{fs, sync::atomic::AtomicBool};

#[allow(dead_code)]
#[path = "../src/cleanup.rs"]
mod cleanup;
#[allow(dead_code)]
#[path = "../src/eraser.rs"]
mod eraser;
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
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[allow(dead_code)]
#[path = "../src/theme.rs"]
mod theme;

use persistence::{LocalStore, OperationKind, Preferences};
use scanner::{apps, selected::SelectedRoot};

#[derive(Default)]
struct FakeAppTrash {
    paths: Vec<std::path::PathBuf>,
}

impl cleanup::AppTrashBackend for FakeAppTrash {
    fn move_app(
        &mut self,
        _: &cap_std::fs::Dir,
        _: &SelectedRoot,
        bundle: &apps::AppBundle,
    ) -> std::io::Result<()> {
        self.paths.push(bundle.relative_path.clone());
        Ok(())
    }
}

#[test]
fn apps_are_immediate_bundles_with_logical_estimates_only() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("Applications");
    fs::create_dir_all(root.join("One.app/Contents")).unwrap();
    fs::write(root.join("One.app/Contents/data"), b"12345").unwrap();
    fs::create_dir_all(root.join("Nested/Hidden.app")).unwrap();
    fs::write(root.join("ordinary.txt"), b"x").unwrap();
    let result = apps::scan(
        SelectedRoot::open(&root.canonicalize().unwrap()).unwrap(),
        &AtomicBool::new(false),
        |_| {},
    );
    assert_eq!(result.bundles.len(), 1);
    assert_eq!(result.bundles[0].relative_path.to_string_lossy(), "One.app");
    assert_eq!(result.bundles[0].logical_bytes, 5);
    assert!(result.bundles[0].complete);
    assert_eq!(result.selected, vec![false]);
}

#[test]
fn app_estimate_marks_linked_child_incomplete_and_keeps_siblings() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("Applications");
    fs::create_dir_all(root.join("Linked.app/Contents")).unwrap();
    fs::create_dir_all(root.join("Good.app/Contents")).unwrap();
    fs::write(root.join("Good.app/Contents/file"), b"good").unwrap();
    fs::write(temp.path().join("outside"), b"outside bytes").unwrap();
    symlink(
        temp.path().join("outside"),
        root.join("Linked.app/Contents/shortcut"),
    )
    .unwrap();
    let result = apps::scan(
        SelectedRoot::open(&root.canonicalize().unwrap()).unwrap(),
        &AtomicBool::new(false),
        |_| {},
    );
    assert_eq!(result.bundles.len(), 2);
    let linked = result
        .bundles
        .iter()
        .find(|item| item.relative_path == std::path::Path::new("Linked.app"))
        .unwrap();
    assert!(!linked.complete);
    assert_eq!(linked.logical_bytes, 0);
    let good = result
        .bundles
        .iter()
        .find(|item| item.relative_path == std::path::Path::new("Good.app"))
        .unwrap();
    assert!(good.complete);
    assert_eq!(good.logical_bytes, 4);
}

#[test]
fn malformed_startup_plist_does_not_hide_sibling() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("bad.plist"), b"not a plist").unwrap();
    fs::write(temp.path().join("good.plist"), b"<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>Label</key><string>example.good</string><key>RunAtLoad</key><true/></dict></plist>").unwrap();
    let result = startup::scan_directory(&temp.path().canonicalize().unwrap(), "LaunchAgents");
    assert_eq!(result.entries.len(), 1);
    assert_eq!(result.entries[0].label, "example.good");
    assert_eq!(result.issues.len(), 1);
}

#[test]
fn corrupt_preferences_survive_load_and_save_atomically() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let store = LocalStore::new(root.clone()).unwrap();
    fs::write(root.join("preferences.toml"), b"invalid = [").unwrap();
    let loaded = store.load_preferences();
    assert!(loaded.issue.is_some());
    assert_eq!(loaded.value, Preferences::default());
    assert_eq!(
        fs::read(root.join("preferences.toml")).unwrap(),
        b"invalid = ["
    );
    store.save_preferences(&Preferences::default()).unwrap();
    assert!(store.load_preferences().issue.is_none());
}

#[test]
fn privacy_opt_out_skips_new_statistics_at_commit_time() {
    let temp = tempfile::tempdir().unwrap();
    let store = LocalStore::new(temp.path().canonicalize().unwrap()).unwrap();
    let mut preferences = Preferences {
        keep_local_statistics: false,
        ..Preferences::default()
    };
    store.save_preferences(&preferences).unwrap();
    store
        .record_success(OperationKind::Application, 10)
        .unwrap();
    assert_eq!(store.load_statistics().value.operations, 0);
    preferences.keep_local_statistics = true;
    store.save_preferences(&preferences).unwrap();
    store
        .record_success(OperationKind::Application, 10)
        .unwrap();
    let statistics = store.load_statistics().value;
    assert_eq!(statistics.operations, 1);
    assert_eq!(statistics.logical_bytes, 10);
}

#[test]
fn concurrent_successes_are_counted_once_each() {
    let temp = tempfile::tempdir().unwrap();
    let store = LocalStore::new(temp.path().canonicalize().unwrap()).unwrap();
    std::thread::scope(|scope| {
        for _ in 0..2 {
            let worker_store = store.clone();
            scope.spawn(move || {
                for _ in 0..5 {
                    worker_store
                        .record_success(OperationKind::SelectedFolder, 2)
                        .unwrap();
                }
            });
        }
    });
    let statistics = store.load_statistics().value;
    assert_eq!(statistics.operations, 10);
    assert_eq!(statistics.logical_bytes, 20);
}

#[test]
fn separate_store_handles_share_one_atomic_ledger() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let first = LocalStore::new(root.clone()).unwrap();
    let second = LocalStore::new(root).unwrap();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            first
                .record_success_batch(OperationKind::QuickClean, &[1, 1, 1])
                .unwrap()
        });
        scope.spawn(|| {
            second
                .record_success_batch(OperationKind::QuickClean, &[1, 1, 1])
                .unwrap()
        });
    });
    let statistics = first.load_statistics().value;
    assert_eq!(
        statistics.operations, 2,
        "iki eşzamanlı temizlik = iki işlem"
    );
    assert_eq!(statistics.logical_bytes, 6);
}

#[test]
fn app_cleanup_requires_confirmation_and_revalidates_whole_bundle() {
    let temp = tempfile::tempdir().unwrap();
    let home_path = temp.path().canonicalize().unwrap();
    let applications = home_path.join("Applications");
    fs::create_dir_all(applications.join("One.app/Contents")).unwrap();
    let root = SelectedRoot::open(&applications).unwrap();
    let result = apps::scan(root.clone(), &AtomicBool::new(false), |_| {});
    let home = scanner::open_verified_home(&home_path).unwrap();
    let mut plan = cleanup::AppCleanupPlan {
        bundles: result.bundles.clone(),
        confirmed: false,
    };
    let mut backend = FakeAppTrash::default();
    assert!(
        cleanup::move_app_plan(
            &home,
            &root,
            &plan,
            &AtomicBool::new(false),
            |_| {},
            &mut backend
        )
        .is_err()
    );
    assert!(backend.paths.is_empty());
    plan.confirmed = true;
    let report = cleanup::move_app_plan(
        &home,
        &root,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &mut backend,
    )
    .unwrap();
    assert_eq!(report.moved, 1);
    assert_eq!(backend.paths, vec![std::path::PathBuf::from("One.app")]);
    fs::rename(applications.join("One.app"), applications.join("Old.app")).unwrap();
    fs::create_dir(applications.join("One.app")).unwrap();
    let report = cleanup::move_app_plan(
        &home,
        &root,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &mut backend,
    )
    .unwrap();
    assert_eq!(report.failed, 1);
    assert_eq!(backend.paths.len(), 1);
}

#[test]
fn out_of_range_preferences_fall_back_without_overwrite() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let store = LocalStore::new(root.clone()).unwrap();
    let bad = "quick_clean_age_days = 0\nclutter_minimum_bytes = 1\nclutter_minimum_age_days = 365\nkeep_local_statistics = true\n";
    fs::write(root.join("preferences.toml"), bad).unwrap();
    let loaded = store.load_preferences();
    // Yalnız aralık dışı alan varsayılana döner; okunabilen alanlar kalır (P18-B1).
    assert_eq!(
        loaded.value,
        Preferences {
            clutter_minimum_bytes: 1,
            clutter_minimum_age_days: 365,
            ..Preferences::default()
        }
    );
    assert!(loaded.issue.is_some());
    assert_eq!(
        fs::read_to_string(root.join("preferences.toml")).unwrap(),
        bad
    );
}

#[test]
fn metrics_refresh_accepts_an_injected_provider() {
    struct Fake;
    impl system_metrics::MetricsProvider for Fake {
        fn refresh(&mut self) -> system_metrics::Metrics {
            system_metrics::Metrics {
                cpu_percent: Some(12.0),
                memory_total: Some(100),
                memory_available: Some(40),
                disk_total: None,
                disk_available: None,
            }
        }
    }
    let received = system_metrics::spawn_refresh(Fake).recv().unwrap();
    assert_eq!(received.cpu_percent, Some(12.0));
    assert_eq!(received.memory_available, Some(40));
}

#[cfg(target_os = "macos")]
#[test]
fn whole_bundle_trash_move_retries_a_destination_collision() {
    let temp = tempfile::tempdir().unwrap();
    let home_path = temp.path().canonicalize().unwrap();
    fs::create_dir(home_path.join(".Trash")).unwrap();
    fs::create_dir_all(home_path.join("Applications/One.app/Contents")).unwrap();
    fs::write(
        home_path.join("Applications/One.app/Contents/file"),
        b"bundle bytes",
    )
    .unwrap();
    let collision = format!("maccare-{}-0-One.app", std::process::id());
    fs::write(home_path.join(".Trash").join(collision), b"original").unwrap();
    let root = SelectedRoot::open(&home_path.join("Applications")).unwrap();
    let result = apps::scan(root.clone(), &AtomicBool::new(false), |_| {});
    let home = scanner::open_verified_home(&home_path).unwrap();
    let plan = cleanup::AppCleanupPlan {
        bundles: result.bundles,
        confirmed: true,
    };
    let report = cleanup::move_app_plan(
        &home,
        &root,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &mut cleanup::SystemTrash::default(),
    )
    .unwrap();
    assert_eq!(report.moved, 1);
    assert!(!home_path.join("Applications/One.app").exists());
    assert!(
        home_path
            .join(".Trash")
            .join(format!(
                "maccare-{}-1-One.app/Contents/file",
                std::process::id()
            ))
            .exists()
    );
}

#[test]
fn local_store_rejects_relative_and_symlinked_roots() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let real = temp.path().canonicalize().unwrap();
    let linked = real.join("linked");
    symlink(&real, &linked).unwrap();
    assert!(LocalStore::new(std::path::PathBuf::from("relative-store")).is_err());
    assert!(LocalStore::new(linked).is_err());
    assert!(LocalStore::new(real).is_ok());
}

#[test]
fn batched_statistics_use_the_saved_privacy_setting_at_commit_time() {
    let temp = tempfile::tempdir().unwrap();
    let store = LocalStore::new(temp.path().canonicalize().unwrap()).unwrap();
    let mut preferences = Preferences {
        keep_local_statistics: false,
        ..Preferences::default()
    };
    store.save_preferences(&preferences).unwrap();
    store
        .record_success_batch(OperationKind::Application, &[5, 7])
        .unwrap();
    assert_eq!(store.load_statistics().value.operations, 0);
    preferences.keep_local_statistics = true;
    store.save_preferences(&preferences).unwrap();
    store
        .record_success_batch(OperationKind::Application, &[5, 7])
        .unwrap();
    let statistics = store.load_statistics().value;
    assert_eq!(statistics.operations, 1);
    assert_eq!(statistics.logical_bytes, 12);
}

#[test]
fn bundle_size_walk_can_be_cancelled_and_reports_progress() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("Applications");
    fs::create_dir_all(root.join("Large.app/Contents")).unwrap();
    for index in 0..500 {
        fs::write(root.join(format!("Large.app/Contents/{index:04}")), b"x").unwrap();
    }
    let cancelled = AtomicBool::new(false);
    let mut last_progress = 0;
    let result = apps::scan(
        SelectedRoot::open(&root.canonicalize().unwrap()).unwrap(),
        &cancelled,
        |count| {
            last_progress = count;
            if count >= 10 {
                cancelled.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        },
    );
    assert!(last_progress >= 10);
    assert!(result.cancelled);
    assert!(result.bundles.iter().all(|bundle| !bundle.complete));
}

#[test]
fn unavailable_system_samples_stay_unavailable() {
    let missing = system_metrics::metrics_from_samples(false, 0.0, 0, 0, &[]);
    assert_eq!(missing.cpu_percent, None);
    assert_eq!(missing.memory_total, None);
    assert_eq!(missing.disk_total, None);
    let present = system_metrics::metrics_from_samples(true, 0.0, 100, 40, &[(200, 0)]);
    assert_eq!(present.cpu_percent, Some(0.0));
    assert_eq!(present.memory_available, Some(40));
    assert_eq!(present.disk_available, Some(0));
    let invalid = system_metrics::metrics_from_samples(true, f32::NAN, 50, 60, &[(0, 0)]);
    assert_eq!(invalid.cpu_percent, None);
    assert_eq!(invalid.memory_total, None);
    assert_eq!(invalid.memory_available, None);
    assert_eq!(invalid.disk_total, None);
}

#[test]
fn operation_kinds_expose_turkish_titles() {
    assert_eq!(OperationKind::QuickClean.title(), "Hızlı Temizlik");
    assert_eq!(OperationKind::SelectedFolder.title(), "Seçilen Klasör");
    assert_eq!(OperationKind::Application.title(), "Uygulama Kaldırma");
}

#[cfg(target_os = "macos")]
#[test]
fn successful_cleanup_is_recorded_once_in_local_statistics() {
    use std::time::{Duration, SystemTime};
    let temp = tempfile::tempdir().unwrap();
    let home_path = temp.path().canonicalize().unwrap();
    fs::create_dir(home_path.join(".Trash")).unwrap();
    fs::create_dir_all(home_path.join("Library/Caches")).unwrap();
    fs::create_dir_all(home_path.join("Library/Logs")).unwrap();
    fs::write(home_path.join("Library/Caches/old.log"), b"cache").unwrap();
    fs::write(home_path.join("Library/Logs/old.log"), b"log").unwrap();
    fs::write(home_path.join("Library/Caches/gone.log"), b"gone!").unwrap();
    let config =
        scanner::ScanConfig::for_home(home_path.clone(), Duration::ZERO, SystemTime::now());
    let scan = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    assert_eq!(scan.candidates.len(), 3);
    fs::remove_file(home_path.join("Library/Caches/gone.log")).unwrap();
    let mut review = scan.review.clone();
    review.confirmed = true;
    let home = scanner::open_verified_home(&home_path).unwrap();
    let report = cleanup::move_selected(&home, &review, &mut cleanup::SystemTrash::default())
        .expect("cleanup report");
    assert_eq!(report.moved, 2);
    assert_eq!(report.failed, 1);
    let sizes = review
        .candidates
        .iter()
        .zip(&review.selected)
        .filter_map(|(candidate, selected)| selected.then_some(candidate))
        .zip(&report.outcomes)
        .filter_map(|(candidate, (_, outcome))| outcome.is_ok().then_some(candidate.identity.size))
        .collect::<Vec<_>>();
    assert_eq!(sizes, vec![5, 3]);
    fs::create_dir(home_path.join("state")).unwrap();
    let store = LocalStore::new(home_path.join("state")).unwrap();
    store
        .record_success_batch(OperationKind::QuickClean, &sizes)
        .unwrap();
    let statistics = store.load_statistics().value;
    assert_eq!(
        statistics.operations, 1,
        "one cleanup is one operation, recorded exactly once"
    );
    assert_eq!(statistics.history.len(), 1);
    assert_eq!(
        statistics.logical_bytes, 8,
        "only the two successes add bytes"
    );
    let preferences = Preferences {
        keep_local_statistics: false,
        ..Preferences::default()
    };
    store.save_preferences(&preferences).unwrap();
    store
        .record_success_batch(OperationKind::QuickClean, &sizes)
        .unwrap();
    assert_eq!(
        store.load_statistics().value.operations,
        1,
        "gizlilik kapalıyken yeni kayıt yazılmaz"
    );
}
