//! Tarayıcı Temizliği: geçici (sahte) profillerle hangi dosyanın hangi satıra bağlı olduğu ve
//! parola/otomatik doldurma dosyalarının asla listelenmediği ya da silinmediği.
//! Yalnız tempdir kullanır; gerçek tarayıcı profillerine dokunulmaz.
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
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::SystemTime,
};

use model::DisposalMode;
use scanner::browser::{BrowserCategory, BrowserEntry};
use tauri_commands::browser as browser_cmd;
use tauri_commands::browser::BrowserSelectionDto;

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// Üç tarayıcının gerçek dosya adlarıyla sahte profilleri.
fn profiles() -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    let chrome = home.join("Library/Application Support/Google/Chrome/Default");
    write(&chrome.join("History"), &[1; 1024]);
    write(&chrome.join("Cookies"), &[2; 512]);
    write(&chrome.join("Login Data"), &[3; 256]);
    write(&chrome.join("Web Data"), &[4; 128]);
    write(&chrome.join("Bookmarks"), &[5; 64]);
    let firefox = home.join("Library/Application Support/Firefox/Profiles/abc.default-release");
    write(&firefox.join("places.sqlite"), &[6; 800]);
    write(&firefox.join("cookies.sqlite"), &[7; 400]);
    write(&firefox.join("logins.json"), &[8; 100]);
    write(&firefox.join("key4.db"), &[9; 100]);
    write(&home.join("Library/Safari/History.db"), &[10; 600]);
    write(
        &home.join("Library/Safari/Cookies.binarycookies"),
        &[11; 300],
    );
    write(&home.join("Library/Safari/Form Values"), &[12; 50]);
    (guard, home)
}

fn select(entry: &BrowserEntry, category: &str) -> BrowserSelectionDto {
    BrowserSelectionDto {
        browser: browser_cmd::browser_kind_title(entry.browser),
        profile: entry.profile.clone(),
        category: category.to_owned(),
        path: Path::new(entry.root.label())
            .join(&entry.relative_path)
            .to_string_lossy()
            .into_owned(),
    }
}

/// Doğrulama (geçici profil): Firefox "Geçmiş" satırı `places.sqlite` dosyasının TAMAMIDIR.
/// Mozilla bu dosyada geçmişle birlikte yer imlerini de tutar; satır etiketi bunu söylemeli
/// (`ui_contract.rs::browser_rows_are_labelled_by_the_file_they_move`).
#[test]
fn firefox_history_row_moves_the_whole_places_database_and_nothing_else() {
    let _serial = serial();
    let (_guard, home) = profiles();
    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    let history: Vec<_> = scan
        .entries
        .iter()
        .filter(|entry| entry.browser == "Firefox" && entry.category == "History")
        .collect();
    assert_eq!(history.len(), 1, "{:?}", scan.entries);
    assert!(history[0].path.ends_with("places.sqlite"), "{history:?}");

    let selection = [BrowserSelectionDto {
        browser: history[0].browser.clone(),
        profile: history[0].profile.clone(),
        category: history[0].category.clone(),
        path: history[0].path.clone(),
    }];
    let report =
        browser_cmd::clean_browser_with_mode(&home, &selection, DisposalMode::Delete).unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
    let firefox = home.join("Library/Application Support/Firefox/Profiles/abc.default-release");
    assert!(!firefox.join("places.sqlite").exists());
    for kept in ["cookies.sqlite", "logins.json", "key4.db"] {
        assert!(firefox.join(kept).is_file(), "{kept} yerinde kalmalı");
    }
}

/// Chrome "Geçmiş" satırı yalnız `History` dosyasıdır: yer imleri ayrı `Bookmarks` dosyasındadır.
#[test]
fn chrome_history_row_leaves_bookmarks_and_passwords_alone() {
    let _serial = serial();
    let (_guard, home) = profiles();
    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    let entry = scan
        .entries
        .iter()
        .find(|entry| entry.browser == "Chrome" && entry.category == "History")
        .unwrap();
    let selection = [BrowserSelectionDto {
        browser: entry.browser.clone(),
        profile: entry.profile.clone(),
        category: entry.category.clone(),
        path: entry.path.clone(),
    }];
    browser_cmd::clean_browser_with_mode(&home, &selection, DisposalMode::Delete).unwrap();
    let chrome = home.join("Library/Application Support/Google/Chrome/Default");
    assert!(!chrome.join("History").exists());
    for kept in ["Bookmarks", "Login Data", "Web Data", "Cookies"] {
        assert!(chrome.join(kept).is_file(), "{kept} yerinde kalmalı");
    }
}

#[test]
fn autofill_and_password_files_are_never_listed_or_cleaned() {
    let _serial = serial();
    let (_guard, home) = profiles();
    // Tarayıcı katmanı bu dosyaları görür (Login Data, Web Data, key4.db, logins.json, Form Values) …
    let found = scanner::browser::scan(&home, SystemTime::now());
    let autofill: Vec<&BrowserEntry> = found
        .entries
        .iter()
        .filter(|entry| entry.category == BrowserCategory::Autofill)
        .collect();
    assert_eq!(autofill.len(), 5, "{autofill:?}");

    // … ama komut katmanı onları ne listeler ne toplama katar.
    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    assert!(
        scan.entries
            .iter()
            .all(|entry| entry.category != "Autofill"),
        "parola/otomatik doldurma dosyaları listelenmemeli: {:?}",
        scan.entries
    );

    // Elle kurulmuş bir seçim de reddedilir; dosyalar yerinde kalır.
    let forged: Vec<BrowserSelectionDto> = autofill
        .iter()
        .map(|entry| select(entry, "Autofill"))
        .collect();
    let report =
        browser_cmd::clean_browser_with_mode(&home, &forged, DisposalMode::Delete).unwrap();
    assert_eq!(report.moved_count, 0, "{report:?}");
    assert_eq!(report.failed_count, forged.len(), "{report:?}");
    assert!(
        report.issues.iter().all(|issue| issue.contains("silinmez")),
        "{:?}",
        report.issues
    );
    for entry in &autofill {
        let file = entry
            .root
            .components()
            .iter()
            .fold(home.clone(), |path, part| path.join(part))
            .join(&entry.relative_path);
        assert!(file.is_file(), "{} silinmiş", file.display());
    }
}

#[test]
fn modern_chromium_browsers_are_scanned_with_cookie_and_autofill_protection() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();

    let browsers: &[(&str, &str, &str)] = &[
        (
            "Arc",
            "Library/Application Support/Arc/User Data/Default",
            "Library/Caches/Arc/Default/Cache",
        ),
        (
            "Brave",
            "Library/Application Support/BraveSoftware/Brave-Browser/Default",
            "Library/Caches/BraveSoftware/Brave-Browser/Default/Cache",
        ),
        (
            "Edge",
            "Library/Application Support/Microsoft Edge/Default",
            "Library/Caches/Microsoft Edge/Default/Cache",
        ),
        (
            "Vivaldi",
            "Library/Application Support/Vivaldi/Default",
            "Library/Caches/Vivaldi/Default/Cache",
        ),
    ];

    for (_, profile_rel, cache_rel) in browsers {
        let profile = home.join(profile_rel);
        let cache = home.join(cache_rel);
        write(&profile.join("History"), &[1; 1024]);
        write(&profile.join("Network/Cookies"), &[2; 512]);
        write(&profile.join("Login Data"), &[3; 256]);
        write(&cache.join("f_0001"), &[4; 2048]);
    }

    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    for (name, _, _) in browsers {
        for cat in ["Cache", "History", "Cookies"] {
            assert!(
                scan.entries
                    .iter()
                    .any(|e| e.browser == *name && e.category == cat),
                "{name} / {cat} bulunmalı: {:?}",
                scan.entries
            );
        }
        assert!(
            scan.entries
                .iter()
                .all(|e| !(e.browser == *name && e.category == "Autofill")),
            "{name} parola/otomatik doldurma listelenmemeli"
        );
    }

    // Kurulu olmayan tarayıcılar sessizce atlanır (issues boş).
    assert!(
        scan.issues.is_empty(),
        "beklenmeyen sorun: {:?}",
        scan.issues
    );
}

#[test]
fn browser_scan_and_cached_selection_respect_current_exclusions() {
    let _serial = serial();
    let (_guard, home) = profiles();
    let first = browser_cmd::scan_browser_at(&home).unwrap();
    let chrome = first
        .entries
        .iter()
        .find(|e| e.browser == "Chrome" && e.category == "History")
        .unwrap();
    let selection = BrowserSelectionDto {
        browser: chrome.browser.clone(),
        profile: chrome.profile.clone(),
        category: chrome.category.clone(),
        path: chrome.path.clone(),
    };
    tauri_commands::prefs::add_excluded_path_at(
        &home,
        "~/Library/Application Support/Google/Chrome/Default",
    )
    .unwrap();
    let report =
        browser_cmd::clean_browser_with_mode(&home, &[selection], DisposalMode::Delete).unwrap();
    assert_eq!((report.moved_count, report.failed_count), (0, 1));
    assert!(
        home.join("Library/Application Support/Google/Chrome/Default/History")
            .exists()
    );
    let second = browser_cmd::scan_browser_at(&home).unwrap();
    assert!(
        !second
            .entries
            .iter()
            .any(|e| e.browser == "Chrome" && e.category == "History")
    );
    assert!(
        second
            .entries
            .iter()
            .any(|e| e.browser == "Firefox" && e.category == "History")
    );
}

/// A foreign process owns a SQLite-style POSIX byte-range lock; ordinary reads still succeed.
#[test]
fn open_readable_but_busy_history_is_marked_and_cannot_be_removed() {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    let _serial = serial();
    let (_guard, home) = profiles();
    let path = home.join("Library/Application Support/Google/Chrome/Default/History");
    let first = browser_cmd::scan_browser_at(&home).unwrap();
    let h = first
        .entries
        .iter()
        .find(|e| e.browser == "Chrome" && e.category == "History")
        .unwrap();
    assert!(!h.locked_hint);
    let mut owner = Command::new("python3").args(["-c", "import fcntl,sys; f=open(sys.argv[1],'r+'); fcntl.lockf(f,fcntl.LOCK_EX,1,32); print('locked',flush=True); sys.stdin.read()"]).arg(&path).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut ready = String::new();
    BufReader::new(owner.stdout.take().unwrap())
        .read_line(&mut ready)
        .unwrap();
    assert_eq!(ready.trim(), "locked");
    let choice = BrowserSelectionDto {
        browser: h.browser.clone(),
        profile: h.profile.clone(),
        category: h.category.clone(),
        path: h.path.clone(),
    };
    let r = browser_cmd::clean_browser_with_mode(&home, &[choice], DisposalMode::Delete).unwrap();
    assert_eq!((r.moved_count, r.failed_count), (0, 1));
    let busy = browser_cmd::scan_browser_at(&home).unwrap();
    assert!(
        busy.entries
            .iter()
            .any(|e| e.browser == "Chrome" && e.category == "History" && e.locked_hint)
    );
    assert!(path.is_file());
    drop(owner.stdin.take());
    assert!(owner.wait().unwrap().success());
}
