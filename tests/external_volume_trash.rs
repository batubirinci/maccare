//! Harici diskler için doğrulanmış birim-başına Çöp Sepeti uyarlayıcısı testleri.
//! Yalnız geçici dizinler (tempdir) kullanır; gerçek harici disklere dokunmaz.
#![allow(dead_code)]

#[path = "../src/cleanup.rs"]
mod cleanup;
#[path = "../src/eraser.rs"]
mod eraser;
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
    fs, io,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use cap_std::fs::MetadataExt as _;
use cleanup::{
    SelectedCleanupGroup, SelectedCleanupPlan, SelectedTrashBackend, SystemTrash,
    move_selected_plan,
};
use model::DisposalMode;
use scanner::{
    FileIdentity,
    selected::{SelectedFile, SelectedRoot},
    trash_probe::{is_safe_external_mount_point, resolve_trash_for_root, verify_volume_trash_at},
};

fn current_uid() -> u32 {
    // SAFETY: `geteuid` her zaman geçerli etkin kullanıcı kimliğini döndürür.
    unsafe { libc::geteuid() }
}

fn tempdir_canonical() -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let root = guard.path().canonicalize().unwrap();
    (guard, root)
}

fn write_file(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

#[test]
fn only_single_segment_volumes_mount_points_are_accepted() {
    for good in ["/Volumes/Yedek", "/Volumes/My SSD 2026", "/Volumes/disk-1"] {
        assert!(
            is_safe_external_mount_point(Path::new(good)),
            "{good} kabul edilmeli"
        );
    }
    for bad in [
        "/",
        "/Volumes",
        "/Volumes/",
        "/Volumes/..",
        "/Volumes/.",
        "/Volumes/Yedek/alt",
        "/System/Volumes/Data",
        "/tmp/Volumes/Yedek",
        "Volumes/Yedek",
    ] {
        assert!(
            !is_safe_external_mount_point(Path::new(bad)),
            "{bad} reddedilmeli"
        );
    }
}

#[test]
fn verify_volume_trash_accepts_owned_same_device_uid_dir() {
    let (_guard, vol_path) = tempdir_canonical();
    let uid = current_uid();
    let uid_trash = vol_path.join(".Trashes").join(uid.to_string());
    fs::create_dir_all(&uid_trash).unwrap();

    let vol_dir = scanner::open_verified_home(&vol_path).unwrap();
    let device = vol_dir.metadata(".").unwrap().dev();
    let verified = verify_volume_trash_at(&vol_dir, uid, device).unwrap();

    assert_eq!(verified.rel_dir, PathBuf::from(format!(".Trashes/{uid}")));
    assert_eq!(verified.identity.0, device);
    assert_eq!(
        verified.identity.1,
        fs::symlink_metadata(&uid_trash).unwrap().ino()
    );
    assert!(verified.parent_identity.is_some());
}

#[test]
fn verify_volume_trash_rejects_missing_symlink_wrong_device_and_wrong_owner() {
    let (_guard, vol_path) = tempdir_canonical();
    let uid = current_uid();
    let vol_dir = scanner::open_verified_home(&vol_path).unwrap();
    let device = vol_dir.metadata(".").unwrap().dev();

    // 1. `.Trashes` yok -> analiz-only (Unsupported)
    let err = verify_volume_trash_at(&vol_dir, uid, device).err().unwrap();
    assert_eq!(err.kind(), io::ErrorKind::Unsupported);

    // 2. `.Trashes` var ama `<uid>` yok -> analiz-only (Unsupported)
    fs::create_dir_all(vol_path.join(".Trashes")).unwrap();
    let err = verify_volume_trash_at(&vol_dir, uid, device).err().unwrap();
    assert_eq!(err.kind(), io::ErrorKind::Unsupported);

    // 3. `.Trashes/<uid>` bir sembolik bağ -> reddedilir
    let decoy = vol_path.join("decoy");
    fs::create_dir_all(&decoy).unwrap();
    let uid_path = vol_path.join(".Trashes").join(uid.to_string());
    std::os::unix::fs::symlink(&decoy, &uid_path).unwrap();
    let err = verify_volume_trash_at(&vol_dir, uid, device).err().unwrap();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    fs::remove_file(&uid_path).unwrap();

    // 4. Gerçek `.Trashes/<uid>`, ancak beklenen aygıt farklı -> reddedilir
    fs::create_dir_all(&uid_path).unwrap();
    let err = verify_volume_trash_at(&vol_dir, uid, device.wrapping_add(1))
        .err()
        .unwrap();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);

    // 5. Farklı kullanıcı kimliği (sahip eşleşmiyor) -> reddedilir
    let other_uid = uid.wrapping_add(1);
    let other_path = vol_path.join(".Trashes").join(other_uid.to_string());
    fs::create_dir_all(&other_path).unwrap();
    let err = verify_volume_trash_at(&vol_dir, other_uid, device)
        .err()
        .unwrap();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);

    // 6. `.Trashes` kendisi sembolik bağ -> reddedilir
    fs::remove_dir_all(vol_path.join(".Trashes")).unwrap();
    std::os::unix::fs::symlink(&decoy, vol_path.join(".Trashes")).unwrap();
    let err = verify_volume_trash_at(&vol_dir, uid, device).err().unwrap();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
}

#[test]
fn verify_volume_trash_rejects_unwritable_uid_dir() {
    if current_uid() == 0 {
        return;
    }
    let (_guard, vol_path) = tempdir_canonical();
    let uid = current_uid();
    let uid_trash = vol_path.join(".Trashes").join(uid.to_string());
    fs::create_dir_all(&uid_trash).unwrap();
    fs::set_permissions(&uid_trash, fs::Permissions::from_mode(0o555)).unwrap();

    let vol_dir = scanner::open_verified_home(&vol_path).unwrap();
    let device = vol_dir.metadata(".").unwrap().dev();
    let err = verify_volume_trash_at(&vol_dir, uid, device).err().unwrap();
    fs::set_permissions(&uid_trash, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
}

#[test]
fn move_file_and_directory_to_verified_volume_trash_preserves_inode_without_clobbering() {
    let (_home_guard, home_path) = tempdir_canonical();
    let (_vol_guard, vol_path) = tempdir_canonical();
    let uid = current_uid();
    let uid_trash = vol_path.join(".Trashes").join(uid.to_string());
    fs::create_dir_all(&uid_trash).unwrap();

    let project = vol_path.join("Photos");
    let file_path = project.join("dup.jpg");
    let folder_path = project.join("eski-klasor");
    write_file(&file_path, b"same-inode-payload");
    write_file(&folder_path.join("ic.txt"), b"inside-folder");

    let file_meta = fs::symlink_metadata(&file_path).unwrap();
    let dir_meta = fs::symlink_metadata(&folder_path).unwrap();

    let home_dir = scanner::open_verified_home(&home_path).unwrap();
    let vol_dir = scanner::open_verified_home(&vol_path).unwrap();
    let device = vol_dir.metadata(".").unwrap().dev();
    let verified = verify_volume_trash_at(&vol_dir, uid, device).unwrap();
    let mut trash = SystemTrash::with_verified_trash(verified);

    let root = SelectedRoot::open(&project).unwrap();
    let selected = SelectedFile {
        relative_path: PathBuf::from("dup.jpg"),
        identity: FileIdentity {
            size: file_meta.len(),
            modified: file_meta.modified().unwrap(),
            device: file_meta.dev(),
            inode: file_meta.ino(),
        },
    };
    let plan = SelectedCleanupPlan {
        groups: vec![SelectedCleanupGroup {
            keeper: None,
            files: vec![selected],
        }],
        confirmed: true,
    };

    // `~/.Trash` hiç yokken bile doğrulanmış birim Çöp Sepeti çalışır.
    let report = move_selected_plan(
        &home_dir,
        &root,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &mut trash,
    )
    .unwrap();
    assert_eq!(report.moved, 1);
    assert_eq!(report.failed, 0);
    assert!(!file_path.exists());

    // Klasör de aynı birim Çöp Sepeti'ne aynı inodela taşınır (kopyala-sil yok).
    trash
        .move_directory(
            &home_dir,
            &root,
            Path::new("eski-klasor"),
            dir_meta.dev(),
            dir_meta.ino(),
        )
        .unwrap();
    assert!(!folder_path.exists());

    let entries: Vec<_> = fs::read_dir(&uid_trash)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(
        entries.len(),
        2,
        "dosya ve klasör birim Çöp Sepeti'nde olmalı"
    );
    let moved_inodes: Vec<u64> = entries
        .iter()
        .map(|p| fs::symlink_metadata(p).unwrap().ino())
        .collect();
    assert!(
        moved_inodes.contains(&file_meta.ino()),
        "dosya kopyalanmadan aynı inode ile taşınmalı"
    );
    assert!(
        moved_inodes.contains(&dir_meta.ino()),
        "klasör kopyalanmadan aynı inode ile taşınmalı"
    );
}

#[test]
fn volume_trash_rolls_back_when_uid_dir_is_swapped_during_move() {
    let (_home_guard, home_path) = tempdir_canonical();
    let (_vol_guard, vol_path) = tempdir_canonical();
    let uid = current_uid();
    let trashes = vol_path.join(".Trashes");
    let uid_trash = trashes.join(uid.to_string());
    fs::create_dir_all(&uid_trash).unwrap();

    let project = vol_path.join("Docs");
    let file_path = project.join("secret.txt");
    write_file(&file_path, b"do-not-lose");
    let meta = fs::symlink_metadata(&file_path).unwrap();

    let home_dir = scanner::open_verified_home(&home_path).unwrap();
    let vol_dir = scanner::open_verified_home(&vol_path).unwrap();
    let device = vol_dir.metadata(".").unwrap().dev();
    let verified = verify_volume_trash_at(&vol_dir, uid, device).unwrap();
    let mut trash = SystemTrash::with_verified_trash(verified);

    let root = SelectedRoot::open(&project).unwrap();
    let selected = SelectedFile {
        relative_path: PathBuf::from("secret.txt"),
        identity: FileIdentity {
            size: meta.len(),
            modified: meta.modified().unwrap(),
            device: meta.dev(),
            inode: meta.ino(),
        },
    };

    // Taşıma hemen başlamadan `.Trashes/<uid>` başka bir klasörle değiştirilir (TOCTOU).
    let backup = trashes.join("old-uid");
    let swapped = uid_trash.clone();
    let result = trash.move_selected_with_hooks(
        &home_dir,
        &root,
        &selected,
        || {},
        || {
            if !backup.exists() {
                fs::rename(&swapped, &backup).unwrap();
                fs::create_dir(&swapped).unwrap();
            }
        },
    );
    let err = result.unwrap_err();
    assert!(
        err.to_string().contains("restored to source"),
        "TOCTOU değişikliğinde dosya kaynağa geri alınmalı: {err}"
    );
    assert_eq!(fs::read(&file_path).unwrap(), b"do-not-lose");
}

#[test]
fn external_device_without_verified_volume_trash_and_permanent_modes_stay_analysis_only() {
    let (_home_guard, home_path) = tempdir_canonical();
    let (_other_guard, other_path) = tempdir_canonical();
    fs::create_dir_all(home_path.join(".Trash")).unwrap();

    let home_dir = scanner::open_verified_home(&home_path).unwrap();
    let mut fake_external = SelectedRoot::open(&other_path).unwrap();
    // Başka bir harici aygıtı simüle et (kök `/Volumes/<ad>` altında değil).
    fake_external.device = fake_external.device.wrapping_add(99);

    // 1. Doğrulanmamış harici kök: Trash çözümü kapalı kalır (`Unsupported`).
    let err = resolve_trash_for_root(&home_dir, &fake_external)
        .err()
        .unwrap();
    assert_eq!(err.kind(), io::ErrorKind::Unsupported);

    // 2. Harici kökte `Delete` ve `SecureDelete` her zaman analiz-only reddedilir.
    for mode in [DisposalMode::Delete, DisposalMode::SecureDelete] {
        let err = SystemTrash::for_root(&home_dir, &fake_external, mode)
            .err()
            .unwrap();
        assert_eq!(err.kind(), io::ErrorKind::Unsupported);
    }

    // 3. `SystemTrash::with_mode(Trash)` harici kökte doğrulanmış hedef taşımadığı için `move_selected_plan` reddeder.
    let plan = SelectedCleanupPlan {
        groups: Vec::new(),
        confirmed: true,
    };
    let mut default_trash = SystemTrash::with_mode(DisposalMode::Trash);
    assert!(!default_trash.supports_external_trash(&fake_external));
    let err = move_selected_plan(
        &home_dir,
        &fake_external,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &mut default_trash,
    )
    .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::Unsupported);
}
