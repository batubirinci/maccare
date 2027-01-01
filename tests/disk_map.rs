//! Disk Haritası tarayıcı ve komut testleri. Yalnız tempdir; gerçek kullanıcı
//! dosyalarına dokunulmaz; sahte HOME altında kendi `.Trash` dizini kullanılır.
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
    sync::{Mutex, MutexGuard, PoisonError, atomic::AtomicBool},
};

use scanner::disk_map::{self, NodeKind};
use scanner::selected::SelectedRoot;

fn write(path: &Path, bytes: usize) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, vec![b'x'; bytes]).unwrap();
}

/// Uygulama yalnız son iki taramayı saklar (`KEEP_STATES`) ve depo süreç geneldir: paralel koşan bir test
/// ötekinin taramasını düşürmesin diye tarama yapan testler sırayla çalışır.
static ONE_SCAN_AT_A_TIME: Mutex<()> = Mutex::new(());

struct TestHome {
    dir: tempfile::TempDir,
    _turn: MutexGuard<'static, ()>,
}

fn home() -> (TestHome, PathBuf) {
    let turn = ONE_SCAN_AT_A_TIME
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().canonicalize().unwrap();
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    (TestHome { dir, _turn: turn }, home)
}

#[test]
fn tree_aggregates_sizes_counts_hardlinks_once_and_skips_symlinks() {
    let (_guard, home) = home();
    let root = home.join("Downloads");
    write(&root.join("a/big.bin"), 4096);
    write(&root.join("a/small.txt"), 10);
    write(&root.join("b/clip.mov"), 2048);
    std::fs::hard_link(root.join("a/big.bin"), root.join("b/big-link.bin")).unwrap();
    std::os::unix::fs::symlink(root.join("a"), root.join("link-to-a")).unwrap();
    write(&root.join("Tool.app/Contents/MacOS/tool"), 8192);
    let tree = disk_map::scan_tree(
        &SelectedRoot::open(&root).unwrap(),
        &AtomicBool::new(false),
        |_| {},
    );
    assert!(!tree.cancelled);
    assert_eq!(
        tree.root.logical,
        4096 + 10 + 2048 + 8192,
        "hard link bir kez, symlink hiç"
    );
    assert_eq!(tree.root.files, 4);
    assert_eq!(tree.root.dirs, 3, "a, b ve paket");
    let names: Vec<&str> = tree.root.children.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names[0], "Tool.app", "en büyük önce");
    let package = &tree.root.children[0];
    assert_eq!(package.kind, NodeKind::Package);
    assert!(package.children.is_empty(), "paket yaprak kalır");
    assert!(!names.contains(&"link-to-a"));
    let a = tree.root.find(&["a".to_string()]).unwrap();
    assert_eq!(a.kind, NodeKind::Dir);
    assert_eq!(a.children[0].name, "big.bin");
    assert!(
        tree.root.allocated >= tree.root.logical.min(4096),
        "ayrılmış boyut blok bazlı"
    );
}

#[test]
fn files_beyond_limit_fold_into_one_node() {
    let (_guard, home) = home();
    let root = home.join("Many");
    for index in 0..(disk_map::FILES_PER_DIR + 5) {
        write(&root.join(format!("f{index:04}.bin")), 1 + index);
    }
    let tree = disk_map::scan_tree(
        &SelectedRoot::open(&root).unwrap(),
        &AtomicBool::new(false),
        |_| {},
    );
    let folded: Vec<_> = tree
        .root
        .children
        .iter()
        .filter(|c| c.kind == NodeKind::Folded)
        .collect();
    assert_eq!(folded.len(), 1);
    assert_eq!(folded[0].folded_count, 5);
    assert_eq!(tree.root.children.len(), disk_map::FILES_PER_DIR + 1);
    assert_eq!(tree.root.files, (disk_map::FILES_PER_DIR + 5) as u64);
}

#[test]
fn cancelled_scan_is_flagged() {
    let (_guard, home) = home();
    let root = home.join("Big");
    for index in 0..600 {
        write(&root.join(format!("d{}/f{index}.bin", index % 20)), 1);
    }
    let cancelled = AtomicBool::new(true);
    let tree = disk_map::scan_tree(&SelectedRoot::open(&root).unwrap(), &cancelled, |_| {});
    assert!(tree.cancelled);
}

#[test]
fn progress_is_reported_during_scan() {
    let (_guard, home) = home();
    let root = home.join("Prog");
    for index in 0..(disk_map::PROGRESS_EVERY as usize * 2 + 3) {
        write(&root.join(format!("f{index}.bin")), 1);
    }
    let mut calls = 0;
    let _ = disk_map::scan_tree(
        &SelectedRoot::open(&root).unwrap(),
        &AtomicBool::new(false),
        |p| {
            calls += 1;
            assert!(p.entries > 0);
        },
    );
    assert!(calls >= 2);
}

#[test]
fn protected_paths_cover_home_root_library_and_dotfiles() {
    let seg = |parts: &[&str]| parts.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(disk_map::is_protected(true, &seg(&[])), "kökün kendisi");
    assert!(disk_map::is_protected(true, &seg(&["Library"])));
    assert!(disk_map::is_protected(
        true,
        &seg(&["Library", "Keychains"])
    ));
    assert!(disk_map::is_protected(true, &seg(&[".ssh"])));
    assert!(!disk_map::is_protected(true, &seg(&["Library", "Caches"])));
    assert!(
        disk_map::is_protected(true, &seg(&["Library", "Application Support"])),
        "korunan ağacı içeren üst klasör de korunur"
    );
    assert!(!disk_map::is_protected(
        true,
        &seg(&["Library", "Application Support", "Other"])
    ));
    assert!(
        !disk_map::is_protected(true, &seg(&["Library", "Application"])),
        "ad öneki üst klasör sayılmaz"
    );
    // APFS büyük-küçük harf duyarsız: aynı klasörün başka harf yazımı da korunur.
    assert!(disk_map::is_protected(true, &seg(&["library"])));
    assert!(disk_map::is_protected(
        true,
        &seg(&["LIBRARY", "Application Support"])
    ));
    assert!(disk_map::is_protected(
        true,
        &seg(&["library", "KEYCHAINS", "login.keychain-db"])
    ));
    assert!(disk_map::is_protected(true, &seg(&[".SSH", "id_rsa"])));
    assert!(
        disk_map::is_protected(true, &seg(&["Library", "Keychains", "login.keychain-db"])),
        "korunan ağacın altı da korunur"
    );
    assert!(disk_map::is_protected(true, &seg(&[".ssh", "id_rsa"])));
    assert!(disk_map::is_protected(true, &seg(&[".cargo"])));
    assert!(
        !disk_map::is_protected(true, &seg(&[".cargo", "registry"])),
        "gizli önbellek içi temizlenebilir"
    );
    assert!(disk_map::is_protected(
        true,
        &seg(&[
            "Library",
            "Mobile Documents",
            "com~apple~CloudDocs",
            "x.pdf"
        ])
    ));
    assert!(!disk_map::is_protected(
        true,
        &seg(&["Library", "Caches", "com.vendor", "x.bin"])
    ));
    assert!(!disk_map::is_protected(
        true,
        &seg(&["Downloads", ".hidden"])
    ));
    assert!(
        !disk_map::is_protected(false, &seg(&["Library"])),
        "ev dışı kökte kural yok"
    );
    assert!(disk_map::is_protected(false, &seg(&[])));
}

#[test]
fn top_files_and_kind_breakdown() {
    let (_guard, home) = home();
    let root = home.join("Mix");
    write(&root.join("x/photo.JPG"), 300);
    write(&root.join("film.mp4"), 900);
    write(&root.join("notes.txt"), 100);
    write(&root.join("y/z/archive.zip"), 500);
    let tree = disk_map::scan_tree(
        &SelectedRoot::open(&root).unwrap(),
        &AtomicBool::new(false),
        |_| {},
    );
    let top = disk_map::top_files(&tree.root, 2);
    assert_eq!(top.len(), 2);
    assert_eq!(top[0].0, vec!["film.mp4".to_string()]);
    assert_eq!(
        top[1].0,
        vec!["y".to_string(), "z".to_string(), "archive.zip".to_string()]
    );
    let kinds = disk_map::kind_breakdown(&tree.root);
    let video = kinds
        .iter()
        .find(|k| k.0 == disk_map::DiskKind::Video)
        .unwrap();
    assert_eq!(video.2, 1);
    assert!(kinds.iter().any(|k| k.0 == disk_map::DiskKind::Image));
    assert!(kinds.iter().any(|k| k.0 == disk_map::DiskKind::Archive));
}

#[test]
fn remove_subtracts_from_every_ancestor() {
    let (_guard, home) = home();
    let root = home.join("R");
    write(&root.join("a/b/c.bin"), 100);
    write(&root.join("a/d.bin"), 50);
    let mut tree = disk_map::scan_tree(
        &SelectedRoot::open(&root).unwrap(),
        &AtomicBool::new(false),
        |_| {},
    );
    let removed = tree
        .root
        .remove(&["a".to_string(), "b".to_string()])
        .unwrap();
    assert_eq!(removed.logical, 100);
    assert_eq!(tree.root.logical, 50);
    assert_eq!(tree.root.files, 1);
    assert_eq!(tree.root.dirs, 1);
    assert!(
        tree.root
            .find(&["a".to_string(), "b".to_string()])
            .is_none()
    );
}

#[test]
fn move_directory_moves_whole_folder_into_trash() {
    let (_guard, home) = home();
    let root = home.join("Downloads");
    write(&root.join("old/a.bin"), 10);
    write(&root.join("old/b/c.bin"), 20);
    write(&root.join("keep.bin"), 5);
    let selected = SelectedRoot::open(&root).unwrap();
    let meta = std::fs::metadata(root.join("old")).unwrap();
    use std::os::unix::fs::MetadataExt as _;
    let home_dir = scanner::open_verified_home(&home).unwrap();
    let mut backend = cleanup::SystemTrash::default();
    backend
        .move_directory(
            &home_dir,
            &selected,
            Path::new("old"),
            meta.dev(),
            meta.ino(),
        )
        .unwrap();
    assert!(!root.join("old").exists());
    assert!(root.join("keep.bin").exists());
    let moved: Vec<_> = std::fs::read_dir(home.join(".Trash"))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(moved.len(), 1);
    assert!(
        moved[0].path().join("b/c.bin").exists(),
        "alt ağaç bütün taşınır"
    );
    // Yanlış inode ile ikinci deneme reddedilir, Çöp'e yeni öğe eklenmez.
    assert!(
        backend
            .move_directory(
                &home_dir,
                &selected,
                Path::new("keep.bin"),
                meta.dev(),
                meta.ino()
            )
            .is_err()
    );
}

use tauri_commands::disk_map as cmd;

#[test]
fn scan_command_returns_root_with_children_top_files_and_kinds() {
    let (_guard, home) = home();
    write(&home.join("Downloads/movie.mp4"), 5000);
    write(&home.join("Downloads/docs/a.pdf"), 100);
    let dto = cmd::scan_disk_map_at(
        &home,
        Path::new("Downloads"),
        &AtomicBool::new(false),
        |_| {},
    )
    .unwrap();
    assert!(dto.scan_id > 0);
    assert_eq!(dto.display_root, "~/Downloads");
    assert!(!dto.root_is_home);
    assert_eq!(dto.root.children.len(), 2);
    assert_eq!(dto.root.children[0].name, "movie.mp4");
    assert_eq!(dto.top_files[0].path, vec!["movie.mp4".to_string()]);
    assert!(dto.kinds.iter().any(|k| k.title == "Video"));
    assert!(dto.writable);
    let docs = cmd::get_disk_map_children_at(dto.scan_id, &["docs".to_string()], 1, 0).unwrap();
    assert_eq!(docs.children.len(), 1);
    assert_eq!(docs.children[0].name, "a.pdf");
}

#[test]
fn home_scan_marks_protected_entries() {
    let (_guard, home) = home();
    write(&home.join("Library/Caches/x.bin"), 10);
    write(&home.join(".ssh/id"), 1);
    write(&home.join("Documents/d.txt"), 1);
    let dto = cmd::scan_disk_map_at(&home, Path::new(""), &AtomicBool::new(false), |_| {}).unwrap();
    assert!(dto.root_is_home);
    assert_eq!(dto.display_root, "~");
    let by_name = |name: &str| dto.root.children.iter().find(|c| c.name == name).unwrap();
    assert!(by_name("Library").protected);
    assert!(by_name(".ssh").protected);
    assert!(!by_name("Documents").protected);
    assert!(by_name(".Trash").protected);
}

#[test]
fn children_dto_folds_beyond_limit_and_limit_zero_shows_all() {
    let (_guard, home) = home();
    for index in 0..(cmd::MAX_CHILDREN + 10) {
        write(&home.join(format!("Many/f{index:03}.bin")), 1 + index);
    }
    let dto =
        cmd::scan_disk_map_at(&home, Path::new("Many"), &AtomicBool::new(false), |_| {}).unwrap();
    assert_eq!(dto.root.children.len(), cmd::MAX_CHILDREN + 1);
    let last = dto.root.children.last().unwrap();
    assert_eq!(last.kind, NodeKind::Folded);
    assert!(last.name.contains("10"));
    let all = cmd::get_disk_map_children_at(dto.scan_id, &[], 1, 0).unwrap();
    assert_eq!(all.children.len(), cmd::MAX_CHILDREN + 10);
}

#[test]
fn trash_command_moves_files_and_folders_updates_tree_and_refuses_protected() {
    let (_guard, home) = home();
    write(&home.join("Downloads/big.bin"), 4000);
    write(&home.join("Downloads/sub/x.bin"), 300);
    write(&home.join("Downloads/sub/y.bin"), 200);
    write(&home.join("Downloads/keep.txt"), 7);
    let dto = cmd::scan_disk_map_at(
        &home,
        Path::new("Downloads"),
        &AtomicBool::new(false),
        |_| {},
    )
    .unwrap();
    let report = cmd::trash_disk_map_items_at(
        &home,
        dto.scan_id,
        &[vec!["big.bin".to_string()], vec!["sub".to_string()], vec![]],
    )
    .unwrap();
    assert_eq!(report.moved_count, 2);
    assert_eq!(report.freed_bytes, 4500);
    assert_eq!(report.issues.len(), 1, "kök korunur: {:?}", report.issues);
    assert!(!home.join("Downloads/big.bin").exists());
    assert!(!home.join("Downloads/sub").exists());
    assert!(home.join("Downloads/keep.txt").exists());
    assert_eq!(std::fs::read_dir(home.join(".Trash")).unwrap().count(), 2);
    let root = report.root.unwrap();
    assert_eq!(root.children.len(), 1);
    assert_eq!(root.logical, 7);
    // Taşınan öğe ikinci kez istenirse ağaçta bulunmaz, hata olarak raporlanır.
    let again =
        cmd::trash_disk_map_items_at(&home, dto.scan_id, &[vec!["big.bin".to_string()]]).unwrap();
    assert_eq!(again.moved_count, 0);
    assert_eq!(again.issues.len(), 1);
}

#[test]
fn cancelled_scan_command_returns_interrupted() {
    let (_guard, home) = home();
    write(&home.join("Downloads/a.bin"), 1);
    let cancelled = AtomicBool::new(true);
    let error =
        cmd::scan_disk_map_at(&home, Path::new("Downloads"), &cancelled, |_| {}).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::Interrupted);
}

#[test]
fn library_scanned_directly_still_protects_keychains() {
    let (_guard, home) = home();
    write(&home.join("Library/Keychains/login.keychain-db"), 10);
    write(&home.join("Library/Caches/x.bin"), 10);
    let dto = cmd::scan_disk_map_at(&home, Path::new("Library"), &AtomicBool::new(false), |_| {})
        .unwrap();
    assert!(!dto.root_is_home);
    let by_name = |name: &str| dto.root.children.iter().find(|c| c.name == name).unwrap();
    assert!(by_name("Keychains").protected, "ev altı önek korunur");
    assert!(!by_name("Caches").protected);
    let report =
        cmd::trash_disk_map_items_at(&home, dto.scan_id, &[vec!["Keychains".to_string()]]).unwrap();
    assert_eq!(report.moved_count, 0);
    assert!(home.join("Library/Keychains/login.keychain-db").exists());
}

#[test]
fn nested_children_are_capped_even_when_the_requested_level_shows_all() {
    let (_guard, home) = home();
    for parent in 0..3 {
        for index in 0..(cmd::MAX_CHILDREN + 5) {
            write(
                &home.join(format!("Deep/p{parent}/f{index:03}.bin")),
                1 + index,
            );
        }
    }
    let dto =
        cmd::scan_disk_map_at(&home, Path::new("Deep"), &AtomicBool::new(false), |_| {}).unwrap();
    let all = cmd::get_disk_map_children_at(dto.scan_id, &[], 2, 0).unwrap();
    assert_eq!(all.children.len(), 3);
    for child in &all.children {
        assert_eq!(
            child.children.len(),
            cmd::MAX_CHILDREN + 1,
            "alt seviye katlanır"
        );
        assert_eq!(child.children.last().unwrap().kind, NodeKind::Folded);
    }
}

mod folder_growth {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::sync::atomic::Ordering;
    use tauri_commands::growth::{Measurement, measure_at};
    const MIB: u64 = 1_048_576;

    fn sparse(path: &Path, size: u64) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)
            .unwrap()
            .set_len(size)
            .unwrap();
    }
    fn scan(home: &Path, folder: &Path, save: bool) -> std::io::Result<Measurement> {
        measure_at(home, folder, save, None, &AtomicBool::new(false), &|_| {})
    }
    fn paired(result: &Measurement, name: &str) -> Option<i128> {
        let current = result.current.rows.iter().find(|r| r.name == name)?;
        let old = result
            .previous
            .as_ref()?
            .rows
            .iter()
            .find(|r| r.name == name)?;
        if current.identity.is_none() || current.identity != old.identity {
            return None;
        }
        Some(
            current.bytes.as_deref()?.parse::<i128>().unwrap()
                - old.bytes.as_deref()?.parse::<i128>().unwrap(),
        )
    }
    #[test]
    fn isolated_sparse_deltas_are_logical_exact_and_private() {
        let (_g, h) = home();
        let root = h.join("Documents/lab");
        for (n, v) in [("artis", 10), ("azalma", 250), ("sabit", 17)] {
            sparse(&root.join(n).join("item"), v * MIB);
        }
        sparse(&root.join("at-root"), 24 * MIB);
        sparse(&root.join(".hidden/no"), 16 * MIB);
        sparse(&root.join("demo.app/no"), 4 * MIB);
        symlink(&h, root.join("symlink")).unwrap();
        let base = scan(&h, &root, true).unwrap();
        assert!(base.stored);
        assert_eq!(base.current.rows.len(), 3);
        let record =
            std::fs::read_to_string(h.join("Library/Application Support/MacCare/growth-v1.json"))
                .unwrap();
        for value in ["Documents/lab", "artis", "azalma", "sabit", ".hidden"] {
            assert!(!record.contains(value))
        }
        sparse(&root.join("artis/item"), 810 * MIB);
        sparse(&root.join("azalma/item"), 50 * MIB);
        let second = scan(&h, &root, false).unwrap();
        for (n, v) in [("artis", 800), ("azalma", -200), ("sabit", 0)] {
            assert_eq!(paired(&second, n), Some(v * i128::from(MIB)))
        }
        assert_eq!(
            std::fs::metadata(root.join("artis/item")).unwrap().len(),
            810 * MIB
        );
        assert!(
            scan(&h, &root, true).is_err(),
            "Do not overwrite an existing reference without an explicit forget."
        );
        persistence::LocalStore::forget_growth_record(&h).unwrap();
        assert!(
            persistence::LocalStore::growth_record(&h)
                .unwrap()
                .is_none()
        );
        assert!(root.join("artis/item").is_file());
    }

    #[test]
    fn access_loss_and_changed_root_are_not_removals() {
        let (_g, h) = home();
        let root = h.join("Documents/lab");
        sparse(&root.join("locked/deep/file"), 72 * MIB);
        sparse(&root.join("gone/item"), 10);
        scan(&h, &root, true).unwrap();
        std::fs::rename(root.join("gone"), h.join("not-in-scope")).unwrap();
        let locked = root.join("locked/deep");
        let previous = std::fs::metadata(&locked).unwrap().permissions();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let cannot_read = std::fs::read_dir(&locked).is_err();
        let second = scan(&h, &root, false);
        std::fs::set_permissions(&locked, previous).unwrap();
        let second = second.unwrap();
        assert_eq!(second.missing, 1);
        assert!(
            !second
                .previous
                .as_ref()
                .unwrap()
                .rows
                .iter()
                .any(|r| r.name == "gone")
        );
        assert!(
            cannot_read,
            "This fixture needs an unprivileged account to measure real access denial."
        );
        assert_eq!(paired(&second, "locked"), None);
        assert!(
            second
                .current
                .rows
                .iter()
                .find(|r| r.name == "locked")
                .unwrap()
                .bytes
                .is_none()
        );
        std::fs::rename(&root, h.join("old")).unwrap();
        std::fs::create_dir_all(&root).unwrap();
        assert!(
            scan(&h, &root, false)
                .unwrap_err()
                .to_string()
                .contains("kimliği")
        );
    }

    #[test]
    fn direct_hidden_root_and_mount_boundaries_refuse_before_enumeration() {
        let (_g, h) = home();
        let hidden = h.join("Documents/.private/deeper");
        sparse(&hidden.join("never/read"), 19);
        let hits = std::sync::atomic::AtomicUsize::new(0);
        assert!(
            measure_at(&h, &hidden, true, None, &AtomicBool::new(false), &|_| {
                hits.fetch_add(1, Ordering::Relaxed);
            })
            .is_err()
        );
        assert_eq!(hits.load(Ordering::Relaxed), 0);
        assert!(
            persistence::LocalStore::growth_record(&h)
                .unwrap()
                .is_none()
        );
        let chain = |device| {
            vec![
                ((1, 2), None),
                ((4, 3), Some("ev".into())),
                ((device, 7), Some("Disk".into())),
                ((4, 8), Some("projeler".into())),
            ]
        };
        assert!(tauri_commands::growth::home_scope(
            (4, 3),
            (4, 8),
            &chain(4)
        ));
        assert!(
            !tauri_commands::growth::home_scope((4, 3), (4, 8), &chain(9)),
            "A mount within home, even if the final device matches, is not allowed."
        );
    }

    #[test]
    fn opt_out_exclusion_and_cancellation_preserve_source_and_privacy() {
        let (_g, h) = home();
        let root = h.join("Documents/lab");
        sparse(&root.join("ok/file"), 3);
        sparse(&root.join("private/secret/name"), 99);
        let store = persistence::LocalStore::for_home(&h).unwrap();
        let mut prefs = persistence::Preferences {
            keep_local_statistics: false,
            excluded_paths: vec!["~/Documents/lab/private/secret".to_owned()],
            ..Default::default()
        };
        store.save_preferences(&prefs).unwrap();
        let v = scan(&h, &root, true).unwrap();
        assert!(!v.stored);
        assert_eq!(v.current.rows.len(), 1);
        assert_eq!(v.current.rows[0].name, "ok");
        assert!(
            persistence::LocalStore::growth_record(&h)
                .unwrap()
                .is_none()
        );
        assert!(scan(&h, &root.join("private/secret"), true).is_err());
        assert!(scan(&h, &h.join("Library"), true).is_err());
        prefs.keep_local_statistics = true;
        store.save_preferences(&prefs).unwrap();
        let cancel = AtomicBool::new(false);
        let result = measure_at(&h, &root, true, None, &cancel, &|_| {
            cancel.store(true, Ordering::Relaxed)
        });
        assert!(result.is_err());
        assert!(
            persistence::LocalStore::growth_record(&h)
                .unwrap()
                .is_none()
        );
        let first = scan(&h, &root, true).unwrap();
        prefs.excluded_paths.clear();
        store.save_preferences(&prefs).unwrap();
        assert!(
            scan(&h, &root, false)
                .unwrap_err()
                .to_string()
                .contains("Koruma kapsamı değişti")
        );
        assert_eq!(
            std::fs::metadata(root.join("private/secret/name"))
                .unwrap()
                .len(),
            99
        );
        assert!(first.stored);
    }
}

/// Tanınan klasörler (plan 2027-01-01): konum ev klasörüne göre kimlikle bulunur, boyut taranan
/// ağaçtan gelir, okunamayan yer gizlenmez. Yalnız geçici klasörler kullanılır.
mod known_places {
    use super::*;
    use scanner::disk_map::known_places::{self, KnownPlace};
    use std::collections::HashSet;
    use std::os::unix::fs::{PermissionsExt, symlink};

    const DOCKER: &str = "Library/Containers/com.docker.docker";

    fn scan(home: &Path, folder: &str) -> cmd::DiskMapScanDto {
        cmd::scan_disk_map_at(home, Path::new(folder), &AtomicBool::new(false), |_| {}).unwrap()
    }

    fn place<'a>(places: &'a [cmd::KnownPlaceDto], key: &str) -> Option<&'a cmd::KnownPlaceDto> {
        places.iter().find(|p| p.key == key)
    }

    fn names(path: &str) -> Vec<String> {
        path.split('/').map(str::to_owned).collect()
    }

    #[test]
    fn a_home_scan_names_the_tool_folders_it_contains() {
        let (_guard, home) = home();
        write(
            &home.join(DOCKER).join("Data/vms/0/data/Docker.raw"),
            40_000,
        );
        write(
            &home.join("Library/Developer/CoreSimulator/Devices/A/data/x.bin"),
            9_000,
        );
        write(
            &home.join("Pictures/Fotoğraflar Arşivi.photoslibrary/originals/a.heic"),
            5_000,
        );
        write(&home.join(".npm/_cacache/content-v2/a"), 3_000);
        write(&home.join("Documents/com.docker.docker/not.txt"), 1);
        let dto = scan(&home, "");

        let docker = place(&dto.known_places, "docker").expect("Docker klasörü");
        assert_eq!(docker.path, names(DOCKER));
        assert!(docker.allocated >= 40_000, "{}", docker.allocated);
        assert!(docker.managed && docker.folder && !docker.incomplete);
        assert!(!docker.title.contains("com.docker"), "okunur ad");

        // Kitaplığın dosya adı, Mac'in dilinde yazılmış olabilir: uzantısıyla tanınır, içine girilmez.
        let photos = place(&dto.known_places, "photos").expect("fotoğraf arşivi");
        assert_eq!(
            photos.path,
            names("Pictures/Fotoğraflar Arşivi.photoslibrary")
        );
        assert!(photos.managed && !photos.folder);

        // Hızlı Temizlik'in temizlediği önbellek de adıyla görünür ama aracına bırakılmaz.
        let npm = place(&dto.known_places, "npm").expect("npm önbelleği");
        assert!(!npm.managed, "Hızlı Temizlik temizler");

        let sizes: Vec<u64> = dto.known_places.iter().map(|p| p.allocated).collect();
        assert!(sizes.windows(2).all(|w| w[0] >= w[1]), "büyükten küçüğe");
        assert_eq!(
            dto.known_places.len(),
            4,
            "Documents altındaki aynı adlı klasör Docker değildir: {:?}",
            dto.known_places
        );
    }

    #[test]
    fn places_are_found_from_any_root_by_home_relative_identity() {
        let (_guard, top) = home();
        let home = top.join("Users/u");
        std::fs::create_dir_all(home.join(".Trash")).unwrap();
        // APFS büyük/küçük harf ayırmaz: klasör başka yazımla durabilir; dönen adlar gerçek adlardır.
        write(
            &home.join("Library/containers/Com.Docker.Docker/Data/Docker.raw"),
            9_000,
        );
        let found = |folder: &str| {
            let dto = scan(&home, folder);
            place(&dto.known_places, "docker").map(|p| (p.path.clone(), p.allocated))
        };
        let real = names("containers/Com.Docker.Docker");

        let above = found(top.to_str().unwrap()).expect("evin üstünden");
        assert_eq!(above.0[..3], names("Users/u/Library")[..]);
        assert_eq!(above.0[3..], real[..]);
        assert_eq!(found("Library").expect("Library'den").0, real);
        let itself = found("Library/containers/Com.Docker.Docker").expect("kendisinden");
        assert!(itself.0.is_empty(), "kök klasörün kendisi: {:?}", itself.0);
        assert!(itself.1 >= 9_000);
        let inside = found("Library/containers/Com.Docker.Docker/Data").expect("içinden");
        assert!(inside.0.is_empty(), "kök klasörün içinde: {:?}", inside.0);

        // Ev dışındaki aynı adlar tanınmaz.
        let stranger = top.join("Shared");
        write(&stranger.join(DOCKER).join("Docker.raw"), 9_000);
        assert!(found(stranger.to_str().unwrap()).is_none());
    }

    #[test]
    fn a_link_in_place_of_the_folder_is_not_reported() {
        let (_guard, home) = home();
        write(&home.join("Elsewhere/Docker.raw"), 9_000);
        std::fs::create_dir_all(home.join("Library/Containers")).unwrap();
        symlink(home.join("Elsewhere"), home.join(DOCKER)).unwrap();
        assert!(place(&scan(&home, "").known_places, "docker").is_none());
    }

    #[test]
    fn an_unreadable_folder_is_reported_instead_of_hidden() {
        let (_guard, home) = home();
        let docker = home.join(DOCKER);
        write(&docker.join("Data/vms/Docker.raw"), 9_000);
        write(&docker.join("settings.json"), 5_000);
        write(&home.join("Library/Other/x.bin"), 1);
        let lock = |path: &Path, mode: u32| {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap()
        };

        // İçindeki bir klasör okunamıyor: boyut eksik olduğunu söyler.
        lock(&docker.join("Data"), 0o000);
        let partial = scan(&home, "");
        lock(&docker.join("Data"), 0o755);
        let hit = place(&partial.known_places, "docker").expect("kısmen okunan");
        assert!(hit.incomplete && hit.folder);
        assert!(hit.allocated >= 5_000 && hit.allocated < 9_000 + 5_000);

        // Kendisi okunamıyor: yeri bellidir, boyutu bilinmez, haritada içine girilemez.
        lock(&docker, 0o000);
        let blocked = scan(&home, "");
        lock(&docker, 0o755);
        let hit = place(&blocked.known_places, "docker").expect("okunamayan");
        assert_eq!(hit.path, names(DOCKER));
        assert_eq!(hit.allocated, 0);
        assert!(hit.incomplete && !hit.folder);

        // Üst klasörü okunamıyorsa orada olup olmadığı bilinemez: uydurulmaz.
        lock(&home.join("Library/Containers"), 0o000);
        let unknown = scan(&home, "");
        lock(&home.join("Library/Containers"), 0o755);
        assert!(place(&unknown.known_places, "docker").is_none());
    }

    /// macOS izinsiz uygulamaya `Backup`ı değil, üstündeki `MobileSync`i kapatır
    /// (discussions.apple.com/thread/256039347): satır yine de görünür.
    #[test]
    fn device_backups_are_named_when_macos_closes_their_parent() {
        let (_guard, home) = home();
        let sync = home.join("Library/Application Support/MobileSync");
        write(&sync.join("Backup/aygit/Manifest.db"), 9_000);
        for locked in [sync.clone(), sync.join("Backup")] {
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
            let dto = scan(&home, "");
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
            let hit = place(&dto.known_places, "ios_backups").expect("iPhone yedekleri");
            assert!(hit.incomplete, "{}", locked.display());
            assert_eq!(hit.allocated, 0);
        }
        let hit = scan(&home, "").known_places;
        assert!(!place(&hit, "ios_backups").unwrap().incomplete);
    }

    /// Listelenen ama ölçülemeyen öğeler (arama izni olmayan klasör) boyutu eksik bırakır.
    #[test]
    fn entries_that_could_not_be_measured_make_the_size_a_lower_bound() {
        let (_guard, home) = home();
        let docker = home.join(DOCKER);
        write(&docker.join("settings.json"), 5_000);
        let library = home.join("Pictures/Photos Library.photoslibrary");
        write(&library.join("database/Photos.sqlite"), 5_000);
        for folder in [docker.join("Data"), library.join("originals")] {
            for name in ["a", "b", "c"] {
                write(&folder.join(name), 9_000);
            }
            std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o444)).unwrap();
        }
        let dto = scan(&home, "");
        for folder in [docker.join("Data"), library.join("originals")] {
            std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        for key in ["docker", "photos"] {
            let hit = place(&dto.known_places, key).expect(key);
            assert!(hit.incomplete && hit.allocated >= 5_000, "{key}: {hit:?}");
        }
    }

    #[test]
    fn an_unreadable_photo_library_is_reported_too() {
        let (_guard, home) = home();
        let library = home.join("Pictures/Photos Library.photoslibrary");
        write(&library.join("originals/a.heic"), 9_000);
        let lock = |path: &Path, mode: u32| {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap()
        };
        for locked in [library.clone(), library.join("originals")] {
            lock(&locked, 0o000);
            let dto = scan(&home, "");
            lock(&locked, 0o755);
            let hit = place(&dto.known_places, "photos").expect("fotoğraf arşivi");
            assert!(hit.incomplete, "{}", locked.display());
            assert_eq!(hit.allocated, 0);
        }
    }

    #[test]
    fn cleaning_updates_the_list() {
        let (_guard, home) = home();
        write(&home.join(DOCKER).join("Data/Docker.raw"), 9_000);
        write(&home.join(DOCKER).join("keep.json"), 5_000);
        write(
            &home.join("Library/Containers/locked.app.data/secret"),
            5_000,
        );
        let dto = scan(&home, "Library/Containers");
        let before = place(&dto.known_places, "docker").unwrap().allocated;
        let clean =
            |path: &str| cmd::trash_disk_map_items_at(&home, dto.scan_id, &[names(path)]).unwrap();
        // Arka uç reddetmez: Docker'ı kaldıran kullanıcı artığını silebilmeli; uyarı arayüzdedir.
        let part = clean("com.docker.docker/Data");
        assert_eq!(part.moved_count, 1, "{:?}", part.issues);
        let after = place(&part.known_places, "docker").expect("kalan kısım");
        assert!(after.allocated < before);
        let whole = clean("com.docker.docker");
        assert_eq!(whole.moved_count, 1, "{:?}", whole.issues);
        assert!(place(&whole.known_places, "docker").is_none());
    }

    #[test]
    fn a_cleaned_unreadable_folder_leaves_the_list() {
        let (_guard, home) = home();
        let docker = home.join(DOCKER);
        write(&docker.join("Data/Docker.raw"), 9_000);
        write(&home.join("Library/Containers/other/x.bin"), 10);
        std::fs::set_permissions(docker.join("Data"), std::fs::Permissions::from_mode(0o000))
            .unwrap();
        let dto = scan(&home, "Library/Containers");
        assert!(place(&dto.known_places, "docker").unwrap().incomplete);
        let report =
            cmd::trash_disk_map_items_at(&home, dto.scan_id, &[names("com.docker.docker")])
                .unwrap();
        for entry in std::fs::read_dir(home.join(".Trash")).unwrap() {
            let data = entry.unwrap().path().join("Data");
            if data.exists() {
                std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
        assert_eq!(report.moved_count, 1, "{:?}", report.issues);
        assert!(
            place(&report.known_places, "docker").is_none(),
            "{:?}",
            report.known_places
        );
    }

    /// Tablo kuralları: metinler dolu, yollar ayrık, komut yalnız gösterilir ve veri silmez.
    #[test]
    fn the_table_is_complete_disjoint_and_never_suggests_a_destructive_command() {
        let places: Vec<KnownPlace> = known_places::all();
        let keys: HashSet<&str> = places.iter().map(|p| p.key).collect();
        assert_eq!(keys.len(), places.len(), "anahtarlar tek");
        for place in &places {
            let name = place.key;
            for (field, text) in [
                ("title", place.title),
                ("what", place.what),
                ("advice", place.advice),
            ] {
                assert!(!text.trim().is_empty(), "{name}.{field} boş");
            }
            assert!(place.what.ends_with('.') && place.advice.ends_with('.'));
            assert_eq!(
                place.managed,
                !place.loss.is_empty(),
                "{name}: kayıp metni onay penceresinde, yalnız aracının yönettiği klasörde"
            );
            assert!(!place.components.is_empty());
            // Kopyalanan komutlar tek tek incelendi: listeler ya da yalnız önbellek siler.
            if let Some(command) = place.command {
                let vetted = ["docker builder prune", "ollama ls", "rustup toolchain list"];
                assert!(vetted.contains(&command), "{name}: {command}");
            }
            // Açıklama adı verilen tek bir öğenin silinmesini anlatabilir, toplu silmeyi anlatmaz.
            for word in [
                "volume", "prune", "--all", " -a", " -f", "rm -", "sudo", "simctl",
            ] {
                assert!(!place.advice.contains(word), "{name}: {}", place.advice);
            }
            assert!(
                place.managed || place.advice.contains("Hızlı Temizlik yaşı"),
                "{name}: Hızlı Temizlik yeni dosyaları almaz, açıklama bunu söyler"
            );
        }
        for a in &places {
            for b in &places {
                assert!(
                    a.key == b.key || !a.components.starts_with(b.components),
                    "{} ile {} iç içe",
                    a.key,
                    b.key
                );
            }
        }
    }

    /// Hızlı Temizlik'in geliştirici kökleri tabloya kendiliğinden ve aynı adla girer.
    #[test]
    fn quick_clean_development_roots_appear_once_with_the_same_name() {
        let places = known_places::all();
        let mut checked = 0;
        for root in scanner::roots::user_roots() {
            if root.kind.category() != model::CleanCategory::Development {
                continue;
            }
            let same: Vec<_> = places
                .iter()
                .filter(|p| p.components == root.kind.components())
                .collect();
            assert_eq!(same.len(), 1, "{}", root.kind.label());
            assert_eq!(same[0].title, root.kind.label());
            checked += 1;
        }
        assert!(checked >= 12, "{checked} kök");
    }
}

/// Sanal disk dosyası "Görsel" ya da "Diğer" değildir; fotoğraf `.raw` dosyası Görsel kalır.
#[test]
fn virtual_disks_have_their_own_kind() {
    use scanner::disk_map::DiskKind;
    for name in [
        "Docker.raw",
        "docker.RAW",
        "ubuntu.qcow2",
        "win.vmdk",
        "disk.img.raw",
        "system.img",
        "x.VHDX",
    ] {
        assert_eq!(DiskKind::of_name(name), DiskKind::Disk, "{name}");
    }
    assert_eq!(DiskKind::of_name("IMG_0042.raw"), DiskKind::Image);
    assert_eq!(DiskKind::of_name("kurulum.dmg"), DiskKind::Archive);
    assert_eq!(DiskKind::Disk.title(), "Sanal disk");
    assert_eq!(
        DiskKind::ALL
            .iter()
            .filter(|k| **k == DiskKind::Disk)
            .count(),
        1
    );
}

/// Tür tablosu iki dilde yazılıdır (Rust ve `ui/diskmap-logic.js`): uzantılar birebir aynı olmalı.
#[test]
fn the_file_kind_table_matches_the_interface() {
    use scanner::disk_map::{DiskKind, KIND_EXTENSIONS};
    use std::collections::BTreeMap;
    let js = include_str!("../ui/diskmap-logic.js");
    let start = js.find("const KIND_EXTENSIONS = {").expect("JS tablosu");
    let block = &js[start..start + js[start..].find("};").unwrap()];
    let mut interface: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in block.lines().skip(1).filter(|line| line.contains('[')) {
        let (kind, rest) = line.trim().split_once(':').unwrap();
        let mut extensions: Vec<String> = rest
            .split('\'')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect();
        extensions.sort();
        interface.insert(kind.to_owned(), extensions);
    }
    let mut backend: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (kind, extensions) in KIND_EXTENSIONS {
        let key = serde_json::to_value(kind).unwrap();
        let mut extensions: Vec<String> = extensions.iter().map(|e| (*e).to_owned()).collect();
        extensions.sort();
        for extension in &extensions {
            assert_eq!(DiskKind::of_name(&format!("x.{extension}")), *kind);
        }
        backend.insert(key.as_str().unwrap().to_owned(), extensions);
    }
    assert_eq!(interface, backend);
}
