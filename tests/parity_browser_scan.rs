use std::{
    fs::File,
    path::{Path, PathBuf},
    time::SystemTime,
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

use scanner::browser::{BrowserCategory, BrowserKind, domain_is_protected, revalidate, scan};

fn canonical_home(guard: &tempfile::TempDir) -> PathBuf {
    guard.path().canonicalize().unwrap()
}

fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, bytes).unwrap();
}

fn chrome_fixture(home: &Path) {
    write(
        &home.join("Library/Application Support/Google/Chrome/Default/Cache/Cache_Data/data_1"),
        &[7u8; 4096],
    );
    write(
        &home.join("Library/Application Support/Google/Chrome/Default/History"),
        &[7u8; 1024],
    );
    write(
        &home.join("Library/Application Support/Google/Chrome/Default/Cookies"),
        &[7u8; 512],
    );
    write(
        &home.join("Library/Application Support/Google/Chrome/Default/Login Data"),
        &[7u8; 256],
    );
}

fn firefox_fixture(home: &Path) {
    write(
        &home.join("Library/Caches/Firefox/Profiles/abc.default-release/cache2/entries/x"),
        &[9u8; 2048],
    );
    write(
        &home
            .join("Library/Application Support/Firefox/Profiles/abc.default-release/places.sqlite"),
        &[9u8; 800],
    );
}

fn safari_fixture(home: &Path) {
    write(&home.join("Library/Safari/History.db"), &[5u8; 600]);
    write(
        &home.join("Library/Safari/Cookies.binarycookies"),
        &[5u8; 300],
    );
}

#[test]
fn scan_finds_chrome_firefox_and_safari_entries_with_categories() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    chrome_fixture(&home);
    firefox_fixture(&home);
    safari_fixture(&home);

    let result = scan(&home, SystemTime::now());
    assert!(result.issues.is_empty(), "{:?}", result.issues);

    let chrome: Vec<_> = result
        .entries
        .iter()
        .filter(|entry| entry.browser == BrowserKind::Chrome)
        .collect();
    assert_eq!(chrome.len(), 4);
    assert!(
        chrome
            .iter()
            .any(|entry| entry.category == BrowserCategory::Cache
                && entry.relative_path.to_string_lossy().contains("Cache_Data"))
    );
    assert!(
        chrome
            .iter()
            .any(|entry| entry.category == BrowserCategory::History)
    );
    assert!(
        chrome
            .iter()
            .any(|entry| entry.category == BrowserCategory::Cookies)
    );
    assert!(
        chrome
            .iter()
            .any(|entry| entry.category == BrowserCategory::Autofill)
    );

    let firefox_cache: Vec<_> = result
        .entries
        .iter()
        .filter(|entry| {
            entry.browser == BrowserKind::Firefox && entry.category == BrowserCategory::Cache
        })
        .collect();
    assert_eq!(firefox_cache.len(), 1);
    assert_eq!(firefox_cache[0].size, 2048);
    assert_eq!(firefox_cache[0].profile, "abc.default-release");

    assert!(
        result
            .entries
            .iter()
            .any(|entry| entry.browser == BrowserKind::Safari
                && entry.category == BrowserCategory::History
                && entry.size == 600)
    );
    assert!(
        result
            .entries
            .iter()
            .any(|entry| entry.browser == BrowserKind::Safari
                && entry.category == BrowserCategory::Cookies)
    );
}

#[test]
fn locked_files_are_flagged_and_scan_continues() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    chrome_fixture(&home);
    let locked = home.join("Library/Application Support/Google/Chrome/Default/History");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    }

    let result = scan(&home, SystemTime::now());
    let history: Vec<_> = result
        .entries
        .iter()
        .filter(|entry| {
            entry.browser == BrowserKind::Chrome && entry.category == BrowserCategory::History
        })
        .collect();
    assert_eq!(history.len(), 1);
    assert!(history[0].locked_hint, "locked file must be flagged");
    // Other entries are still discovered.
    assert!(result.entries.len() > 1);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).unwrap();
    }
}

#[test]
fn symlinked_profile_directories_are_skipped() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let outside = tempfile::tempdir().unwrap();
    write(&outside.path().join("History"), &[1u8; 100]);
    let profiles = home.join("Library/Application Support/Google/Chrome");
    std::fs::create_dir_all(&profiles).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(outside.path(), profiles.join("Default")).unwrap();

    let result = scan(&home, SystemTime::now());
    assert!(
        result
            .entries
            .iter()
            .all(|entry| entry.relative_path.to_string_lossy() != "History")
    );
}

#[test]
fn revalidate_rejects_changed_files() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    chrome_fixture(&home);
    let result = scan(&home, SystemTime::now());
    let history = result
        .entries
        .iter()
        .find(|entry| entry.category == BrowserCategory::History)
        .unwrap()
        .clone();
    assert!(revalidate(&home, &history).is_ok());

    let path = home.join("Library/Application Support/Google/Chrome/Default/History");
    std::fs::write(&path, [7u8; 2048]).unwrap();
    assert!(revalidate(&home, &history).is_err());
}

#[test]
fn domain_protection_uses_suffix_matching() {
    let protected = vec!["ornek.com".to_string()];
    assert!(domain_is_protected("ornek.com", &protected));
    assert!(domain_is_protected("x.ornek.com", &protected));
    assert!(!domain_is_protected("kotornek.com", &protected));
    assert!(!domain_is_protected("baskasi.com", &protected));
    assert!(!domain_is_protected("ornek.com", &[]));
}

#[test]
fn chrome_profile_directories_are_discovered_beyond_default() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    write(
        &home.join("Library/Application Support/Google/Chrome/Profile 3/History"),
        &[2u8; 128],
    );
    let result = scan(&home, SystemTime::now());
    let entry = result
        .entries
        .iter()
        .find(|entry| entry.category == BrowserCategory::History)
        .unwrap();
    assert_eq!(entry.profile, "Profile 3");
    let _ = File::open(&home); // keep imports honest
}
