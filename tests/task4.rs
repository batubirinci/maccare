use std::{fs, sync::atomic::AtomicBool};

#[allow(dead_code)]
#[path = "../src/cleanup.rs"]
mod cleanup;
#[allow(dead_code)]
#[path = "../src/model.rs"]
mod model;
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
    let store = LocalStore::new(temp.path().to_path_buf());
    fs::create_dir_all(temp.path()).unwrap();
    fs::write(temp.path().join("preferences.toml"), b"invalid = [").unwrap();
    let loaded = store.load_preferences();
    assert!(loaded.issue.is_some());
    assert_eq!(loaded.value, Preferences::default());
    assert_eq!(
        fs::read(temp.path().join("preferences.toml")).unwrap(),
        b"invalid = ["
    );
    store.save_preferences(&Preferences::default()).unwrap();
    assert!(store.load_preferences().issue.is_none());
}

#[test]
fn statistics_count_success_only() {
    let temp = tempfile::tempdir().unwrap();
    let store = LocalStore::new(temp.path().to_path_buf());
    store
        .record_success(OperationKind::Application, 5, true)
        .unwrap();
    store
        .record_success(OperationKind::Application, 10, false)
        .unwrap();
    let stats = store.load_statistics().value;
    assert_eq!(stats.operations, 1);
    assert_eq!(stats.logical_bytes, 5);
}

#[test]
fn concurrent_successes_are_counted_once_each() {
    let temp = tempfile::tempdir().unwrap();
    let store = LocalStore::new(temp.path().to_path_buf());
    std::thread::scope(|scope| {
        for _ in 0..2 {
            let worker_store = store.clone();
            scope.spawn(move || {
                for _ in 0..5 {
                    worker_store
                        .record_success(OperationKind::SelectedFolder, 2, true)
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
    let store = LocalStore::new(temp.path().to_path_buf());
    let bad = "quick_clean_age_days = 0\nclutter_minimum_bytes = 1\nclutter_minimum_age_days = 365\nkeep_local_statistics = true\n";
    fs::write(temp.path().join("preferences.toml"), bad).unwrap();
    let loaded = store.load_preferences();
    assert_eq!(loaded.value, Preferences::default());
    assert!(loaded.issue.is_some());
    assert_eq!(
        fs::read_to_string(temp.path().join("preferences.toml")).unwrap(),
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
