//! Çöp Sepeti'ne taşıma, `~/.Trash` OKUNAMADIĞINDA da çalışmalı: macOS TCC
//! (Tam Disk Erişimi yok) klasörü açmayı/listelemeyi engeller ama içine
//! `rename`'e izin verir. Testte bunu `0o300` (yaz+geç, okuma yok) taklit eder;
//! `0o000` ise gerçek bir yazma izni sorunudur. Yalnız tempdir.
#![allow(dead_code)]

#[path = "../src/cleanup.rs"]
mod cleanup;
#[allow(dead_code)]
#[path = "../src/eraser.rs"]
mod eraser;
#[path = "../src/model.rs"]
mod model;
#[path = "../src/scanner/mod.rs"]
mod scanner;

use std::{
    fs, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::{Duration, SystemTime},
};

use cleanup::{SystemTrash, TrashBackend};

struct RestoreMode(PathBuf);
impl Drop for RestoreMode {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
    }
}

fn is_root() -> bool {
    // root izin bitlerini aşar
    (unsafe { libc::geteuid() }) == 0
}

/// Home with one old cache file and a `.Trash` in the given mode.
fn home_with_trash(mode: u32) -> (tempfile::TempDir, PathBuf, RestoreMode) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    fs::create_dir_all(home.join("Library/Caches")).unwrap();
    fs::write(home.join("Library/Caches/old.bin"), b"x").unwrap();
    fs::create_dir(home.join(".Trash")).unwrap();
    fs::set_permissions(home.join(".Trash"), fs::Permissions::from_mode(mode)).unwrap();
    let restore = RestoreMode(home.join(".Trash"));
    (guard, home, restore)
}

fn move_first_candidate(home: &Path) -> io::Result<()> {
    let config =
        scanner::ScanConfig::for_home(home.to_path_buf(), Duration::ZERO, SystemTime::now());
    let result = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    let candidate = result.candidates.first().expect("önbellek adayı bulunmalı");
    let home_dir = scanner::open_verified_home(home).unwrap();
    SystemTrash::default().move_to_trash(&home_dir, candidate)
}

#[test]
fn unreadable_but_writable_trash_still_receives_items() {
    if is_root() {
        return;
    }
    let (_guard, home, restore) = home_with_trash(0o300);

    move_first_candidate(&home).expect("okunamayan ama yazılabilir Çöp'e taşınmalı");
    assert!(
        !home.join("Library/Caches/old.bin").exists(),
        "kaynak taşınmalı"
    );

    drop(restore);
    let names: Vec<_> = fs::read_dir(home.join(".Trash"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(names[0].starts_with("maccare-") && names[0].ends_with("-old.bin"));

    let home_dir = scanner::open_verified_home(&home).unwrap();
    scanner::trash_probe::check_trash(&home_dir).expect("ön kontrol okumaya ihtiyaç duymamalı");
}

#[test]
fn unwritable_trash_fails_without_moving() {
    if is_root() {
        return;
    }
    let (_guard, home, _restore) = home_with_trash(0o000);

    let error = move_first_candidate(&home).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied, "{error}");
    assert!(
        home.join("Library/Caches/old.bin").exists(),
        "kaynak yerinde kalmalı"
    );

    let home_dir = scanner::open_verified_home(&home).unwrap();
    let preflight = scanner::trash_probe::check_trash(&home_dir).unwrap_err();
    assert_eq!(preflight.kind(), io::ErrorKind::PermissionDenied);
    assert!(
        preflight.to_string().contains("Çöp Sepeti'ne yazılamıyor"),
        "{preflight}"
    );

    // Boyut ölçümü içeriği okumak zorunda: orada Tam Disk Erişimi yönlendirmesi kalır.
    let probe = scanner::trash_probe::open_trash(&home_dir).unwrap_err();
    assert!(probe.to_string().contains("Tam Disk Erişimi"), "{probe}");
}

#[test]
fn symlinked_trash_is_rejected() {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    fs::create_dir_all(home.join("Library/Caches")).unwrap();
    fs::write(home.join("Library/Caches/old.bin"), b"x").unwrap();
    fs::create_dir(home.join("elsewhere")).unwrap();
    std::os::unix::fs::symlink(home.join("elsewhere"), home.join(".Trash")).unwrap();

    assert!(move_first_candidate(&home).is_err());
    assert!(home.join("Library/Caches/old.bin").exists());
    assert_eq!(fs::read_dir(home.join("elsewhere")).unwrap().count(), 0);
}
