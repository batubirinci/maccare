//! Kalıcı/güvenli silme modülü. Yalnız tempdir; gerçek kullanıcı dosyasına dokunulmaz.
#![allow(dead_code)]

#[path = "../src/eraser.rs"]
mod eraser;

use std::{
    ffi::{CString, OsStr},
    fs,
    io::{self, Read},
    os::unix::{
        ffi::OsStrExt as _,
        fs::{MetadataExt as _, PermissionsExt as _},
    },
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};

use cap_std::{
    ambient_authority,
    fs::{Dir, Metadata},
};

fn temp_root() -> (tempfile::TempDir, PathBuf, Dir, u64) {
    let guard = tempfile::tempdir().unwrap();
    let path = guard.path().canonicalize().unwrap();
    let dir = Dir::open_ambient_dir(&path, ambient_authority()).unwrap();
    let device = fs::metadata(&path).unwrap().dev();
    (guard, path, dir, device)
}

fn accept(parent: &Dir, name: &OsStr) -> io::Result<Metadata> {
    parent.symlink_metadata(name)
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
            let meta = parent.symlink_metadata(name)?;
            if meta.len() == recorded {
                Ok(meta)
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

#[test]
fn secure_delete_unlinks_fifo_without_blocking() {
    let (_guard, path, dir, device) = temp_root();
    fs::create_dir(path.join("a")).unwrap();
    let fifo = CString::new(path.join("a/pipe").as_os_str().as_bytes()).unwrap();
    // SAFETY: NUL ile biten geçici klasör yolu.
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);

    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(eraser::erase(&dir, OsStr::new("a"), device, true, accept));
    });
    let result = receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("güvenli silme FIFO'da takıldı");

    assert_eq!(result.unwrap(), 0);
    assert!(!path.join("a").exists());
}

#[test]
fn item_replaced_after_verify_is_refused() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("cache.bin"), b"old");

    let error = eraser::erase(
        &dir,
        OsStr::new("cache.bin"),
        device,
        false,
        |parent, name| {
            let meta = parent.symlink_metadata(name)?;
            fs::rename(path.join("cache.bin"), path.join("moved.bin"))?;
            fs::write(path.join("cache.bin"), b"new")?;
            Ok(meta)
        },
    )
    .unwrap_err();

    assert!(error.to_string().contains("değişmiş"), "{error}");
    assert_eq!(fs::read(path.join("cache.bin")).unwrap(), b"new");
    assert_eq!(fs::read(path.join("moved.bin")).unwrap(), b"old");
}

#[test]
fn secure_delete_refuses_sparse_file_but_plain_delete_removes_it() {
    let (_guard, path, dir, device) = temp_root();
    let size = 64 * 1024 * 1024;
    fs::File::create(path.join("sparse.bin"))
        .unwrap()
        .set_len(size)
        .unwrap();
    let meta = fs::metadata(path.join("sparse.bin")).unwrap();
    assert!(
        meta.blocks() * 512 < meta.len(),
        "dosya sistemi seyrek değil"
    );

    let error = eraser::erase(&dir, OsStr::new("sparse.bin"), device, true, accept).unwrap_err();

    assert!(
        error
            .to_string()
            .contains("seyrek ya da sıkıştırılmış dosya; üzerine yazılarak silinemez"),
        "{error}"
    );
    assert_eq!(fs::metadata(path.join("sparse.bin")).unwrap().len(), size);
    let freed = eraser::erase(&dir, OsStr::new("sparse.bin"), device, false, accept).unwrap();
    // Geri açılan alan, seyrek dosyada ayrılan bloklardır; mantıksal boy değil (P20-B8).
    assert_eq!(freed, meta.len().min(meta.blocks() * 512));
    assert!(freed < size);
    assert!(!path.join("sparse.bin").exists());
}

/// Sabit bağlantılı dosyada veri son bağlantı gidince geri gelir: önceki bağlantılar 0, sonuncusu
/// tamamı bildirir (toplam bir kez sayılır).
#[test]
fn freed_bytes_count_a_hard_linked_file_once_when_its_last_link_goes() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("a/x.bin"), &vec![1u8; 8192]);
    fs::hard_link(path.join("a/x.bin"), path.join("a/y.bin")).unwrap();
    let both = eraser::erase(&dir, OsStr::new("a"), device, false, accept).unwrap();
    assert_eq!(both, 8192, "iki bağlantı da gitti: veri bir kez");

    write(&path.join("b/x.bin"), &vec![1u8; 8192]);
    fs::hard_link(path.join("b/x.bin"), path.join("outside.bin")).unwrap();
    let one = eraser::erase(&dir, OsStr::new("b"), device, false, accept).unwrap();
    assert_eq!(one, 0, "başka bağlantı veriyi tutuyor: yer açılmadı");
    assert!(path.join("outside.bin").exists());
}

#[test]
fn secure_delete_zeroes_files_inside_folders() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("a/b/secret.bin"), &[0xCD; 4099]);
    let mut held = fs::File::open(path.join("a/b/secret.bin")).unwrap();

    eraser::erase(&dir, OsStr::new("a"), device, true, accept).unwrap();

    let mut after = Vec::new();
    held.read_to_end(&mut after).unwrap();
    assert_eq!(after.len(), 4099);
    assert!(after.iter().all(|byte| *byte == 0));
}

#[test]
fn folder_whose_identity_changed_is_not_emptied() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("a/keep.txt"), b"keep");
    fs::create_dir(path.join("b")).unwrap();
    let other = dir.symlink_metadata("b").unwrap();

    let error = eraser::erase_known(&dir, OsStr::new("a"), &other, device, false).unwrap_err();

    assert!(error.to_string().contains("değişti"), "{error}");
    assert_eq!(fs::read(path.join("a/keep.txt")).unwrap(), b"keep");
}

#[test]
fn invalid_names_are_rejected() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("a/keep.txt"), b"keep");

    for name in [
        OsStr::new(""),
        OsStr::new("."),
        OsStr::new(".."),
        OsStr::new("a/keep.txt"),
        OsStr::from_bytes(b"a\0b"),
    ] {
        let error = eraser::erase(&dir, name, device, false, accept).unwrap_err();
        assert_eq!(
            error.kind(),
            io::ErrorKind::InvalidInput,
            "{name:?}: {error}"
        );
        let error = eraser::erase_entry(&dir, name, device, false).unwrap_err();
        assert_eq!(
            error.kind(),
            io::ErrorKind::InvalidInput,
            "{name:?}: {error}"
        );
    }
    assert_eq!(fs::read(path.join("a/keep.txt")).unwrap(), b"keep");
}

#[test]
fn nested_error_names_the_failing_item() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("a/inner.bin"), b"shared");
    fs::hard_link(path.join("a/inner.bin"), path.join("outside.bin")).unwrap();

    let error = eraser::erase(&dir, OsStr::new("a"), device, true, accept).unwrap_err();

    let message = error.to_string();
    assert!(message.contains("inner.bin: "), "{message}");
    assert!(message.contains("başka bağlantıları"), "{message}");
    assert_eq!(fs::read(path.join("outside.bin")).unwrap(), b"shared");
}

#[test]
fn secure_delete_of_read_only_file_explains_permission() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("ro.bin"), b"data");
    fs::set_permissions(path.join("ro.bin"), fs::Permissions::from_mode(0o444)).unwrap();

    let error = eraser::erase(&dir, OsStr::new("ro.bin"), device, true, accept).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert!(error.to_string().contains("yazma izni"), "{error}");
    assert_eq!(fs::read(path.join("ro.bin")).unwrap(), b"data");
}

/// Ön tarama: tek uyumsuz girdi bütün klasörü dokunulmadan bırakır.
fn siblings(path: &Path) -> Vec<PathBuf> {
    (0..12)
        .map(|index| {
            let file = path.join(format!("a/f{index:02}.bin"));
            write(&file, b"x");
            file
        })
        .collect()
}

#[test]
fn secure_delete_preflight_keeps_folder_with_hard_linked_file_intact() {
    let (_guard, path, dir, device) = temp_root();
    let files = siblings(&path);
    write(&path.join("a/deep/inner.bin"), b"shared");
    fs::hard_link(path.join("a/deep/inner.bin"), path.join("outside.bin")).unwrap();

    let error = eraser::erase(&dir, OsStr::new("a"), device, true, accept).unwrap_err();

    let message = error.to_string();
    assert!(message.contains("a/deep/inner.bin: "), "{message}");
    assert!(message.contains("hiçbir şey silinmedi"), "{message}");
    assert!(files.iter().all(|file| fs::read(file).unwrap() == b"x"));
    assert_eq!(fs::read(path.join("a/deep/inner.bin")).unwrap(), b"shared");
}

#[test]
fn delete_preflight_keeps_folder_with_unwritable_subfolder_intact() {
    let (_guard, path, dir, device) = temp_root();
    let files = siblings(&path);
    write(&path.join("a/locked/inner.bin"), b"locked");
    fs::set_permissions(path.join("a/locked"), fs::Permissions::from_mode(0o555)).unwrap();

    let result = eraser::erase(&dir, OsStr::new("a"), device, false, accept);
    // tempdir temizlensin diye izni sonuçtan bağımsız geri ver.
    fs::set_permissions(path.join("a/locked"), fs::Permissions::from_mode(0o755)).unwrap();

    let error = result.unwrap_err();
    let message = error.to_string();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied, "{message}");
    assert!(message.contains("a/locked: "), "{message}");
    assert!(message.contains("hiçbir şey silinmedi"), "{message}");
    assert!(files.iter().all(|file| fs::read(file).unwrap() == b"x"));
    assert_eq!(
        fs::read(path.join("a/locked/inner.bin")).unwrap(),
        b"locked"
    );
}

fn chflags(path: &Path, flags: u32) {
    let c_path = CString::new(path.as_os_str().as_bytes()).unwrap();
    // SAFETY: NUL ile biten geçerli yol; yalnız tempdir içindeki öğe.
    assert_eq!(
        unsafe { libc::chflags(c_path.as_ptr(), flags as libc::c_uint) },
        0
    );
}

/// Bayraklar ve izinler test sonunda (geçse de kalsa da) geri verilir: tempdir silinebilsin.
struct Restore(PathBuf);

impl Drop for Restore {
    fn drop(&mut self) {
        let c_path = CString::new(self.0.as_os_str().as_bytes()).unwrap();
        // SAFETY: NUL ile biten geçerli yol.
        unsafe { libc::chflags(c_path.as_ptr(), 0) };
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
    }
}

/// P20-B7: Çöp boşaltma, sahibi olduğumuz salt okunur alt klasörün yazma bitini açıp siler
/// (Go modül önbelleği 0555 klasörlerle gelir). Normal silme ön denetimde yine reddeder.
#[test]
fn repairing_erase_removes_an_owned_read_only_subfolder_but_plain_erase_refuses() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("mod/pkg/x.go"), b"go");
    let _restore = Restore(path.join("mod/pkg"));
    fs::set_permissions(path.join("mod/pkg"), fs::Permissions::from_mode(0o555)).unwrap();

    let refused = eraser::erase(&dir, OsStr::new("mod"), device, false, accept).unwrap_err();
    assert!(
        refused.to_string().contains("hiçbir şey silinmedi"),
        "{refused}"
    );
    assert!(path.join("mod/pkg/x.go").exists());

    let freed = eraser::erase_repairing(&dir, OsStr::new("mod"), device, false, accept).unwrap();
    assert_eq!(freed, 2);
    assert!(!path.join("mod").exists());
}

/// Onarım yalnız okunup gezilebilen klasör içindir: erişilemeyen klasör ön denetimde reddedilir
/// ve kardeş dosyalar silinmez.
#[test]
fn repairing_erase_still_refuses_a_folder_it_cannot_enter() {
    let (_guard, path, dir, device) = temp_root();
    let files = siblings(&path);
    write(&path.join("a/locked/inner.bin"), b"locked");
    let _restore = Restore(path.join("a/locked"));
    fs::set_permissions(path.join("a/locked"), fs::Permissions::from_mode(0o000)).unwrap();

    let error = eraser::erase_repairing(&dir, OsStr::new("a"), device, false, accept).unwrap_err();

    assert!(
        error.to_string().contains("hiçbir şey silinmedi"),
        "{error}"
    );
    assert!(
        files
            .iter()
            .all(|file| path.join("a").join(file.file_name().unwrap()).exists())
    );
}

/// P17-B5: değişmez bayrak (uchg) `faccessat`'ta görünmez; ön denetim görmezse silme yarıda kalır.
#[test]
fn immutable_flag_in_a_tree_is_refused_before_anything_is_deleted() {
    let (_guard, path, dir, device) = temp_root();
    let files = siblings(&path);
    let sticky = path.join("a/f06.bin");
    let _restore = Restore(sticky.clone());
    chflags(&sticky, 0x2);

    for repair in [false, true] {
        let result = if repair {
            eraser::erase_repairing(&dir, OsStr::new("a"), device, false, accept)
        } else {
            eraser::erase(&dir, OsStr::new("a"), device, false, accept)
        };
        let message = result.unwrap_err().to_string();
        assert!(message.contains("a/f06.bin: "), "{message}");
        assert!(message.contains("uchg"), "{message}");
        assert!(message.contains("hiçbir şey silinmedi"), "{message}");
        assert!(files.iter().all(|file| file.exists()), "repair={repair}");
    }
}
