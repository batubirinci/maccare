//! Kalıcı/güvenli silme modülü. Yalnız tempdir; gerçek kullanıcı dosyasına dokunulmaz.
#![allow(dead_code)]

#[path = "../src/eraser.rs"]
mod eraser;

use std::{
    ffi::OsStr,
    fs,
    io::{self, Read},
    os::unix::fs::MetadataExt as _,
    path::{Path, PathBuf},
};

use cap_std::{ambient_authority, fs::Dir};

fn temp_root() -> (tempfile::TempDir, PathBuf, Dir, u64) {
    let guard = tempfile::tempdir().unwrap();
    let path = guard.path().canonicalize().unwrap();
    let dir = Dir::open_ambient_dir(&path, ambient_authority()).unwrap();
    let device = fs::metadata(&path).unwrap().dev();
    (guard, path, dir, device)
}

fn accept(_: &Dir, _: &OsStr) -> io::Result<()> {
    Ok(())
}

fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

#[test]
fn delete_removes_folder_depth_first_and_counts_bytes() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("a/b/c.txt"), b"abc");
    write(&path.join("a/d.txt"), b"12345");

    let freed = eraser::erase(&dir, OsStr::new("a"), device, false, accept).unwrap();

    assert_eq!(freed, 8);
    assert!(!path.join("a").exists());
}

#[test]
fn symlink_is_removed_without_touching_its_target() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("outside/keep.txt"), b"keep");
    fs::create_dir(path.join("a")).unwrap();
    std::os::unix::fs::symlink(path.join("outside"), path.join("a/link")).unwrap();
    std::os::unix::fs::symlink(path.join("outside/keep.txt"), path.join("top-link")).unwrap();

    eraser::erase(&dir, OsStr::new("a"), device, false, accept).unwrap();
    eraser::erase(&dir, OsStr::new("top-link"), device, true, accept).unwrap();

    assert!(!path.join("a").exists());
    assert!(fs::symlink_metadata(path.join("top-link")).is_err());
    assert_eq!(fs::read(path.join("outside/keep.txt")).unwrap(), b"keep");
}

#[test]
fn changed_item_is_skipped_when_verify_fails() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("cache.bin"), b"old");
    let recorded = fs::metadata(path.join("cache.bin")).unwrap().len();
    write(&path.join("cache.bin"), b"changed since scan");

    let error = eraser::erase(
        &dir,
        OsStr::new("cache.bin"),
        device,
        false,
        |parent, name| {
            if parent.symlink_metadata(name)?.len() == recorded {
                Ok(())
            } else {
                Err(io::Error::new(io::ErrorKind::InvalidData, "değişmiş"))
            }
        },
    )
    .unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert!(path.join("cache.bin").exists());
}

#[test]
fn item_on_another_device_is_refused() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("file.bin"), b"x");

    let error = eraser::erase(&dir, OsStr::new("file.bin"), device + 1, false, accept).unwrap_err();

    assert!(error.to_string().contains("başka bir diskte"), "{error}");
    assert!(path.join("file.bin").exists());
}

#[test]
fn secure_delete_zeroes_content_then_removes_file() {
    let (_guard, path, dir, device) = temp_root();
    let content = vec![0xAB_u8; 3 * 1024 * 1024 + 17];
    write(&path.join("secret.bin"), &content);
    // Açık tutamaç düğümü yaşatır: silindikten sonra içerik okunabilir kalır.
    let mut held = fs::File::open(path.join("secret.bin")).unwrap();

    let freed = eraser::erase(&dir, OsStr::new("secret.bin"), device, true, accept).unwrap();

    assert_eq!(freed, content.len() as u64);
    assert!(!path.join("secret.bin").exists());
    let mut after = Vec::new();
    held.read_to_end(&mut after).unwrap();
    assert_eq!(after.len(), content.len());
    assert!(
        after.iter().all(|byte| *byte == 0),
        "son baytlar dahil sıfır olmalı"
    );
}

#[test]
fn overwrite_never_follows_a_symlink_name() {
    let (_guard, path, dir, _device) = temp_root();
    write(&path.join("target.bin"), b"keep");
    std::os::unix::fs::symlink("target.bin", path.join("link")).unwrap();
    // Hedefin kimliği: bağlantı izlenseydi ino denetimi geçerdi.
    let expected = dir.metadata("link").unwrap();

    let result = eraser::overwrite(&dir, OsStr::new("link"), &expected);

    assert!(result.is_err());
    assert_eq!(fs::read(path.join("target.bin")).unwrap(), b"keep");
}

#[test]
fn secure_delete_refuses_hard_linked_file() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("a.bin"), b"shared");
    fs::hard_link(path.join("a.bin"), path.join("b.bin")).unwrap();

    let error = eraser::erase(&dir, OsStr::new("a.bin"), device, true, accept).unwrap_err();

    assert!(error.to_string().contains("başka bağlantıları"), "{error}");
    assert_eq!(fs::read(path.join("a.bin")).unwrap(), b"shared");
    assert_eq!(fs::read(path.join("b.bin")).unwrap(), b"shared");
}
