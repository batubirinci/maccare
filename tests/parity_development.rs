use std::{
    fs::File,
    io,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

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
#[path = "../src/theme.rs"]
mod theme;
use scanner::trash_probe;

use model::CleanCategory;
use scanner::{ScanConfig, roots::RootKind};

/// macOS tempdirs sit under a symlinked prefix; canonicalize like the app tests do.
fn canonical_home(guard: &tempfile::TempDir) -> PathBuf {
    guard.path().canonicalize().unwrap()
}

fn set_mtime(path: &std::path::Path, at: SystemTime) {
    let file = File::open(path).unwrap();
    file.set_times(std::fs::FileTimes::new().set_modified(at))
        .unwrap();
}

fn old_mtime(days: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(days * 24 * 60 * 60)
}

#[test]
fn development_root_yields_development_category() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let derived = home.join("Library/Developer/Xcode/DerivedData/MyApp-abc");
    std::fs::create_dir_all(&derived).unwrap();
    std::fs::write(derived.join("index.dat"), vec![0u8; 4096]).unwrap();
    set_mtime(&derived.join("index.dat"), old_mtime(30));

    let config = ScanConfig::for_home(
        home,
        Duration::from_secs(60 * 60 * 24 * 7),
        SystemTime::now(),
    );
    let result = scanner::scan(&config, &Default::default(), |_| {});
    let development: Vec<_> = result
        .candidates
        .iter()
        .filter(|candidate| candidate.category == CleanCategory::Development)
        .collect();
    assert_eq!(development.len(), 1);
    assert_eq!(
        development[0].root,
        scanner::roots::RootKind::DevelopmentDerivedData
    );
}

#[test]
fn device_support_and_simulator_caches_are_separate_roots() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    for relative in [
        "Library/Developer/Xcode/iOS DeviceSupport/17.0/symbols",
        "Library/Developer/CoreSimulator/Caches/com.apple.CoreSimulator.CoreSimulatorService",
    ] {
        let dir = home.join(relative);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("payload.bin"), vec![1u8; 2048]).unwrap();
        set_mtime(&dir.join("payload.bin"), old_mtime(60));
    }
    let config = ScanConfig::for_home(
        home,
        Duration::from_secs(60 * 60 * 24 * 7),
        SystemTime::now(),
    );
    let result = scanner::scan(&config, &Default::default(), |_| {});
    assert_eq!(
        result
            .candidates
            .iter()
            .filter(|candidate| candidate.category == CleanCategory::Development)
            .count(),
        2
    );
}

#[test]
fn development_roots_have_labels_and_components() {
    assert_eq!(RootKind::Caches.components(), ["Library", "Caches"]);
    assert_eq!(
        RootKind::DevelopmentDerivedData.components(),
        ["Library", "Developer", "Xcode", "DerivedData"]
    );
    assert_eq!(
        RootKind::DevelopmentDeviceSupport.components(),
        ["Library", "Developer", "Xcode", "iOS DeviceSupport"]
    );
    assert_eq!(
        RootKind::SimulatorCaches.components(),
        ["Library", "Developer", "CoreSimulator", "Caches"]
    );
    assert_eq!(CleanCategory::Development.title(), "Geliştirme Artıkları");
}

#[test]
fn trash_probe_sums_regular_files_and_skips_symlinks() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let trash = home.join(".Trash");
    std::fs::create_dir_all(trash.join("alt")).unwrap();
    std::fs::write(trash.join("a.bin"), vec![2u8; 512]).unwrap();
    std::fs::write(trash.join("alt/b.bin"), vec![3u8; 256]).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("/etc/hosts", trash.join("link")).unwrap();

    let total = trash_probe::trash_bytes(&home).unwrap();
    assert_eq!(total, 512 + 256);
}

#[test]
fn trash_probe_reports_missing_trash_folder() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    assert!(matches!(
        trash_probe::trash_bytes(&home),
        Err(error) if error.kind() == io::ErrorKind::NotFound
    ));
}
