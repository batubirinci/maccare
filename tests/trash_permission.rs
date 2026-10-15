//! `.Trash` açılamadığında (macOS TCC / Tam Disk Erişimi yok) tek, eyleme
//! dönük Türkçe ileti. Yalnız tempdir; chmod 000 aynı PermissionDenied
//! türünü üretir.
#![allow(dead_code)]

#[path = "../src/cleanup.rs"]
mod cleanup;
#[path = "../src/model.rs"]
mod model;
#[path = "../src/scanner/mod.rs"]
mod scanner;

use std::{
    fs, io,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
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

#[test]
fn unreadable_trash_reports_full_disk_access_guidance() {
    if unsafe { libc::geteuid() } == 0 {
        return; // root chmod 000'i aşar
    }
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    fs::create_dir_all(home.join("Library/Caches")).unwrap();
    fs::write(home.join("Library/Caches/old.bin"), b"x").unwrap();
    fs::create_dir(home.join(".Trash")).unwrap();
    fs::set_permissions(home.join(".Trash"), fs::Permissions::from_mode(0o000)).unwrap();
    let _restore = RestoreMode(home.join(".Trash"));

    let config = scanner::ScanConfig::for_home(home.clone(), Duration::ZERO, SystemTime::now());
    let result = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    let candidate = result.candidates.first().expect("önbellek adayı bulunmalı");
    let home_dir = scanner::open_verified_home(&home).unwrap();

    let error = SystemTrash::default()
        .move_to_trash(&home_dir, candidate)
        .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert!(error.to_string().contains("Tam Disk Erişimi"), "{error}");
    assert!(
        home.join("Library/Caches/old.bin").exists(),
        "kaynak yerinde kalmalı"
    );

    let probe = scanner::trash_probe::open_trash(&home_dir).unwrap_err();
    assert!(probe.to_string().contains("Tam Disk Erişimi"), "{probe}");
}
