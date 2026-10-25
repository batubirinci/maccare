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
    fs,
    sync::atomic::AtomicBool,
    time::{Duration, SystemTime},
};

use scanner::{duplicates, photos, selected};

#[test]
fn selected_root_is_scoped_and_retains_identity() {
    let parent = tempfile::tempdir().unwrap();
    let chosen = parent.path().join("chosen");
    fs::create_dir(&chosen).unwrap();
    fs::write(chosen.join("inside"), b"data").unwrap();
    fs::write(parent.path().join("outside"), b"data").unwrap();
    let root = selected::SelectedRoot::open(&chosen.canonicalize().unwrap()).unwrap();
    let result = selected::walk(&root, &AtomicBool::new(false), |_| {});
    assert_eq!(result.files.len(), 1);
    assert_eq!(result.files[0].relative_path.to_str(), Some("inside"));
    fs::rename(&chosen, parent.path().join("renamed")).unwrap();
    assert!(root.revalidate_identity().is_ok());
}

#[test]
fn selected_root_rejects_symlink_and_walk_prunes_device_mismatch() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("inside"), b"data").unwrap();
    let linked = folder.path().join("link");
    std::os::unix::fs::symlink(folder.path(), &linked).unwrap();
    assert!(selected::SelectedRoot::open(&linked.canonicalize().unwrap().join("link")).is_err());
    let mut root = selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    root.device += 1;
    assert!(
        selected::walk(&root, &AtomicBool::new(false), |_| {})
            .files
            .is_empty()
    );
}

#[test]
fn selected_package_root_and_nested_package_path_are_rejected() {
    let folder = tempfile::tempdir().unwrap();
    let package = folder.path().join("Foo.app");
    fs::create_dir_all(package.join("Contents")).unwrap();
    let package = package.canonicalize().unwrap();
    assert!(selected::SelectedRoot::open(&package).is_err());
    assert!(selected::SelectedRoot::open(&package.join("Contents")).is_err());
}

#[test]
fn wide_tree_and_deep_tree_are_scanned_without_losing_files() {
    let folder = tempfile::tempdir().unwrap();
    for index in 0..256 {
        let branch = folder.path().join(format!("branch-{index:03}"));
        fs::create_dir(&branch).unwrap();
        fs::write(branch.join("item"), b"data").unwrap();
    }
    let mut deep = folder.path().to_path_buf();
    for _ in 0..32 {
        deep.push("d");
        fs::create_dir(&deep).unwrap();
    }
    fs::write(deep.join("deep-item"), b"data").unwrap();
    let root = selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    let result = selected::walk(&root, &AtomicBool::new(false), |_| {});
    assert_eq!(result.files.len(), 257);
    assert!(result.issues.is_empty());
}

#[test]
fn changed_file_is_rejected_without_affecting_other_selected_files() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("changed"), b"original").unwrap();
    fs::write(folder.path().join("safe"), b"safe").unwrap();
    let root = selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    let files = selected::walk(&root, &AtomicBool::new(false), |_| {}).files;
    fs::write(folder.path().join("changed"), b"replacement").unwrap();
    assert!(
        root.open_file(
            files
                .iter()
                .find(|file| file.relative_path.to_str() == Some("changed"))
                .unwrap()
        )
        .is_err()
    );
    assert!(
        root.open_file(
            files
                .iter()
                .find(|file| file.relative_path.to_str() == Some("safe"))
                .unwrap()
        )
        .is_ok()
    );
}

#[test]
fn injected_unreadable_entry_is_reported_and_neighbor_still_scanned() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("denied"), b"no").unwrap();
    fs::write(folder.path().join("allowed"), b"yes").unwrap();
    let root = selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    let result = selected::walk_with_metadata(
        &root,
        &AtomicBool::new(false),
        |_| {},
        |directory, name| {
            if name == "denied" {
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "injected denial",
                ))
            } else {
                directory.symlink_metadata(name)
            }
        },
    );
    assert_eq!(result.files.len(), 1);
    assert_eq!(result.files[0].relative_path.to_str(), Some("allowed"));
    assert_eq!(result.issues.len(), 1);
    assert!(result.issues[0].contains("injected denial"));
}

#[test]
fn injected_unreadable_directory_is_reported_and_sibling_still_scanned() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join("denied-directory")).unwrap();
    fs::write(folder.path().join("denied-directory/hidden"), b"hidden").unwrap();
    fs::create_dir(folder.path().join("allowed-directory")).unwrap();
    fs::write(folder.path().join("allowed-directory/visible"), b"visible").unwrap();
    let root = selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    let result = selected::walk_with_metadata(
        &root,
        &AtomicBool::new(false),
        |_| {},
        |directory, name| {
            if name == "denied-directory" {
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "injected directory denial",
                ))
            } else {
                directory.symlink_metadata(name)
            }
        },
    );
    assert_eq!(result.files.len(), 1);
    assert_eq!(
        result.files[0].relative_path.to_str(),
        Some("allowed-directory/visible")
    );
    assert_eq!(result.issues.len(), 1);
    assert!(result.issues[0].contains("injected directory denial"));
}

#[test]
fn injected_directory_open_denial_is_reported_and_sibling_still_scanned() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join("denied-directory")).unwrap();
    fs::write(folder.path().join("denied-directory/hidden"), b"hidden").unwrap();
    fs::create_dir(folder.path().join("allowed-directory")).unwrap();
    fs::write(folder.path().join("allowed-directory/visible"), b"visible").unwrap();
    let root = selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    let result = selected::walk_with_metadata_and_open(
        &root,
        &AtomicBool::new(false),
        |_| {},
        |directory, name| directory.symlink_metadata(name),
        |directory, name| {
            if name == "denied-directory" {
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "injected open denial",
                ))
            } else {
                directory.open_dir(name)
            }
        },
    );
    assert_eq!(result.files.len(), 1);
    assert_eq!(
        result.files[0].relative_path.to_str(),
        Some("allowed-directory/visible")
    );
    assert_eq!(result.issues.len(), 1);
    assert!(result.issues[0].contains("injected open denial"));
}

#[test]
fn duplicate_scan_hashes_same_size_files_and_skips_packages_and_links() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("a"), b"same").unwrap();
    fs::write(folder.path().join("b"), b"same").unwrap();
    fs::write(folder.path().join("different"), b"else").unwrap();
    fs::create_dir(folder.path().join("Hidden.app")).unwrap();
    fs::write(folder.path().join("Hidden.app/c"), b"same").unwrap();
    std::os::unix::fs::symlink(folder.path().join("a"), folder.path().join("linked")).unwrap();
    let root = selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    let result = duplicates::scan(
        root,
        &duplicates::DuplicateOptions::default(),
        &AtomicBool::new(false),
        |_| {},
    );
    assert_eq!(result.groups.len(), 1);
    assert_eq!(result.groups[0].files.len(), 2);
    assert!(result.groups[0].keep.is_none());
    assert!(result.groups[0].selected.iter().all(|selected| !selected));
}

#[test]
fn duplicate_review_requires_keep_and_separate_move_selection() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("a"), b"same").unwrap();
    fs::write(folder.path().join("b"), b"same").unwrap();
    let root = selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    let mut result = duplicates::scan(
        root,
        &duplicates::DuplicateOptions::default(),
        &AtomicBool::new(false),
        |_| {},
    );
    result.groups[0].selected[1] = true;
    assert!(result.reviewed_files().is_err());
    result.groups[0].keep = Some(0);
    assert_eq!(result.reviewed_files().unwrap().len(), 1);
    result.groups[0].selected[0] = true;
    assert!(result.reviewed_files().is_err());
}

#[test]
fn vanished_keeper_blocks_every_removal_in_its_group() {
    let home = tempfile::tempdir().unwrap();
    let chosen = home.path().join("chosen");
    fs::create_dir(&chosen).unwrap();
    fs::write(chosen.join("keeper"), b"same").unwrap();
    fs::write(chosen.join("remove-a"), b"same").unwrap();
    fs::write(chosen.join("remove-b"), b"same").unwrap();
    let root = selected::SelectedRoot::open(&chosen.canonicalize().unwrap()).unwrap();
    let files = selected::walk(&root, &AtomicBool::new(false), |_| {}).files;
    let keeper = files
        .iter()
        .find(|file| file.relative_path.to_str() == Some("keeper"))
        .unwrap()
        .clone();
    let removals = files
        .into_iter()
        .filter(|file| file.relative_path != keeper.relative_path)
        .collect();
    let plan = cleanup::SelectedCleanupPlan {
        groups: vec![cleanup::SelectedCleanupGroup {
            keeper: Some(keeper),
            files: removals,
        }],
        confirmed: true,
    };
    fs::remove_file(chosen.join("keeper")).unwrap();
    let home_capability =
        scanner::open_verified_home(&home.path().canonicalize().unwrap()).unwrap();
    let mut backend = SelectedFakeTrash::default();
    let report = cleanup::move_selected_plan(
        &home_capability,
        &root,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &mut backend,
    )
    .unwrap();
    assert_eq!((report.moved, report.failed), (0, 2));
    assert!(backend.paths.is_empty());
    assert!(
        report
            .outcomes
            .iter()
            .all(|(_, outcome)| outcome.as_ref().unwrap_err().contains("keeper"))
    );
}

#[test]
fn changed_keeper_blocks_its_group_before_backend_runs() {
    let home = tempfile::tempdir().unwrap();
    let chosen = home.path().join("chosen");
    fs::create_dir(&chosen).unwrap();
    fs::write(chosen.join("keeper"), b"same").unwrap();
    fs::write(chosen.join("remove"), b"same").unwrap();
    let root = selected::SelectedRoot::open(&chosen.canonicalize().unwrap()).unwrap();
    let files = selected::walk(&root, &AtomicBool::new(false), |_| {}).files;
    let keeper = files
        .iter()
        .find(|file| file.relative_path.to_str() == Some("keeper"))
        .unwrap()
        .clone();
    let removals = files
        .into_iter()
        .filter(|file| file.relative_path != keeper.relative_path)
        .collect();
    let plan = cleanup::SelectedCleanupPlan {
        groups: vec![cleanup::SelectedCleanupGroup {
            keeper: Some(keeper),
            files: removals,
        }],
        confirmed: true,
    };
    fs::write(chosen.join("keeper"), b"changed content").unwrap();
    let home_capability =
        scanner::open_verified_home(&home.path().canonicalize().unwrap()).unwrap();
    let mut backend = SelectedFakeTrash::default();
    let report = cleanup::move_selected_plan(
        &home_capability,
        &root,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &mut backend,
    )
    .unwrap();
    assert_eq!((report.moved, report.failed), (0, 1));
    assert!(backend.paths.is_empty());
}

#[test]
fn cancellation_marks_remaining_selected_files_without_moving_them() {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join("one"), b"one").unwrap();
    fs::write(home.path().join("two"), b"two").unwrap();
    let root = selected::SelectedRoot::open(&home.path().canonicalize().unwrap()).unwrap();
    let files = selected::walk(&root, &AtomicBool::new(false), |_| {}).files;
    let plan = cleanup::SelectedCleanupPlan {
        groups: vec![cleanup::SelectedCleanupGroup {
            keeper: None,
            files,
        }],
        confirmed: true,
    };
    let home_capability =
        scanner::open_verified_home(&home.path().canonicalize().unwrap()).unwrap();
    let cancelled = AtomicBool::new(false);
    let mut backend = CancellingTrash {
        cancelled: &cancelled,
        calls: 0,
    };
    let report = cleanup::move_selected_plan(
        &home_capability,
        &root,
        &plan,
        &cancelled,
        |_| {},
        &mut backend,
    )
    .unwrap();
    assert_eq!(backend.calls, 1);
    assert_eq!((report.moved, report.cancelled), (1, 1));
    assert_eq!(report.outcomes.len(), 2);
}

struct CancellingTrash<'a> {
    cancelled: &'a AtomicBool,
    calls: usize,
}

impl cleanup::SelectedTrashBackend for CancellingTrash<'_> {
    fn move_selected(
        &mut self,
        _home: &cap_std::fs::Dir,
        _root: &selected::SelectedRoot,
        _file: &selected::SelectedFile,
    ) -> std::io::Result<()> {
        self.calls += 1;
        self.cancelled
            .store(true, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    }
}

#[test]
fn photos_report_good_and_corrupt_images_independently() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(
        folder.path().join("good.png"),
        include_bytes!("fixtures/one-pixel.png"),
    )
    .unwrap();
    fs::write(folder.path().join("bad.png"), b"not a PNG").unwrap();
    let root = selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    let result = photos::scan(root, &AtomicBool::new(false), |_| {});
    assert_eq!(result.images.len(), 2);
    assert!(
        result
            .images
            .iter()
            .any(|image| image.dimensions == Some((1, 1)))
    );
    assert!(result.images.iter().any(|image| image.error.is_some()));
    assert!(result.selected.iter().all(|selected| !selected));
}

#[test]
fn photo_decoder_rejects_oversized_dimensions_before_decoding() {
    let folder = tempfile::tempdir().unwrap();
    let mut header = include_bytes!("fixtures/one-pixel.png").to_vec();
    header[16..20].copy_from_slice(&20_000_u32.to_be_bytes());
    header[20..24].copy_from_slice(&20_000_u32.to_be_bytes());
    let crc = crc32_for_png_chunk(&header[12..29]);
    header[29..33].copy_from_slice(&crc.to_be_bytes());
    fs::write(folder.path().join("huge.png"), header).unwrap();
    let root = selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    let result = photos::scan(root, &AtomicBool::new(false), |_| {});
    assert_eq!(result.images.len(), 1);
    let error = result.images[0].error.as_deref().unwrap();
    assert!(
        error.contains("20000 × 20000") && error.contains("bellek"),
        "unexpected image error: {error}"
    );
}

#[test]
fn photo_dimension_pass_enforces_width_limit_before_decode() {
    let folder = tempfile::tempdir().unwrap();
    let mut header = include_bytes!("fixtures/one-pixel.png").to_vec();
    header[16..20].copy_from_slice(&20_001_u32.to_be_bytes());
    let crc = crc32_for_png_chunk(&header[12..29]);
    header[29..33].copy_from_slice(&crc.to_be_bytes());
    fs::write(folder.path().join("wide.png"), header).unwrap();
    let root = selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    let result = photos::scan(root, &AtomicBool::new(false), |_| {});
    assert_eq!(result.images.len(), 1);
    let error = result.images[0].error.as_deref().unwrap();
    assert!(
        error.contains("20001 × 1") && error.contains("20000 × 20000"),
        "unexpected image error: {error}"
    );
}

fn crc32_for_png_chunk(bytes: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320_u32 & 0_u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

#[test]
fn clutter_is_default_off_and_filters_large_or_old() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("large"), vec![0; 32]).unwrap();
    fs::write(folder.path().join("small"), b"x").unwrap();
    let root = selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    let result = selected::scan_clutter(
        root,
        16,
        Duration::from_secs(365 * 24 * 3600),
        SystemTime::now(),
        &AtomicBool::new(false),
        |_| {},
    );
    assert_eq!(result.files.len(), 1);
    assert_eq!(result.files[0].relative_path.to_str(), Some("large"));
    assert_eq!(result.selected, vec![false]);
}

#[test]
fn selected_cleanup_needs_confirmation_and_reports_each_result() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join("chosen");
    fs::create_dir(&folder).unwrap();
    fs::create_dir(home.path().join(".Trash")).unwrap();
    fs::write(folder.join("first"), b"a").unwrap();
    fs::write(folder.join("second"), b"b").unwrap();
    let root = selected::SelectedRoot::open(&folder.canonicalize().unwrap()).unwrap();
    let files = selected::walk(&root, &AtomicBool::new(false), |_| {}).files;
    let home_capability =
        scanner::open_verified_home(&home.path().canonicalize().unwrap()).unwrap();
    let mut backend = SelectedFakeTrash::default();
    let mut plan = cleanup::SelectedCleanupPlan {
        groups: vec![cleanup::SelectedCleanupGroup {
            keeper: None,
            files,
        }],
        confirmed: false,
    };
    assert!(
        cleanup::move_selected_plan(
            &home_capability,
            &root,
            &plan,
            &AtomicBool::new(false),
            |_| {},
            &mut backend
        )
        .is_err()
    );
    assert!(backend.paths.is_empty());
    backend.fail = Some("second".into());
    plan.confirmed = true;
    let report = cleanup::move_selected_plan(
        &home_capability,
        &root,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &mut backend,
    )
    .unwrap();
    assert_eq!((report.moved, report.failed), (1, 1));
    assert_eq!(report.outcomes.len(), 2);
}

#[test]
fn selected_cleanup_rejects_other_device_before_backend_runs() {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join("file"), b"data").unwrap();
    let mut root = selected::SelectedRoot::open(&home.path().canonicalize().unwrap()).unwrap();
    let files = selected::walk(&root, &AtomicBool::new(false), |_| {}).files;
    let home_capability =
        scanner::open_verified_home(&home.path().canonicalize().unwrap()).unwrap();
    root.device += 1;
    let mut backend = SelectedFakeTrash::default();
    let plan = cleanup::SelectedCleanupPlan {
        groups: vec![cleanup::SelectedCleanupGroup {
            keeper: None,
            files,
        }],
        confirmed: true,
    };
    let error = cleanup::move_selected_plan(
        &home_capability,
        &root,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &mut backend,
    )
    .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::Unsupported);
    assert!(backend.paths.is_empty());
    assert_eq!(fs::read(home.path().join("file")).unwrap(), b"data");
}

#[cfg(target_os = "macos")]
#[test]
fn selected_system_trash_preserves_collision_in_temp_home() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join("chosen");
    let trash = home.path().join(".Trash");
    fs::create_dir(&folder).unwrap();
    fs::create_dir(&trash).unwrap();
    fs::write(folder.join("file"), b"selected payload").unwrap();
    let collision = format!("maccare-{}-0-file", std::process::id());
    fs::write(trash.join(&collision), b"keep collision").unwrap();
    let root = selected::SelectedRoot::open(&folder.canonicalize().unwrap()).unwrap();
    let files = selected::walk(&root, &AtomicBool::new(false), |_| {}).files;
    let home_capability =
        scanner::open_verified_home(&home.path().canonicalize().unwrap()).unwrap();
    let plan = cleanup::SelectedCleanupPlan {
        groups: vec![cleanup::SelectedCleanupGroup {
            keeper: None,
            files,
        }],
        confirmed: true,
    };
    let report = cleanup::move_selected_plan(
        &home_capability,
        &root,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &mut cleanup::SystemTrash::default(),
    )
    .unwrap();
    assert_eq!((report.moved, report.failed), (1, 0));
    assert!(!folder.join("file").exists());
    assert_eq!(fs::read(trash.join(collision)).unwrap(), b"keep collision");
    let payloads = fs::read_dir(trash)
        .unwrap()
        .map(|entry| fs::read(entry.unwrap().path()).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(payloads.len(), 2);
    assert!(payloads.contains(&b"selected payload".to_vec()));
}

#[derive(Default)]
struct SelectedFakeTrash {
    paths: Vec<std::path::PathBuf>,
    fail: Option<std::path::PathBuf>,
}

impl cleanup::SelectedTrashBackend for SelectedFakeTrash {
    fn move_selected(
        &mut self,
        _home: &cap_std::fs::Dir,
        _root: &selected::SelectedRoot,
        file: &selected::SelectedFile,
    ) -> std::io::Result<()> {
        self.paths.push(file.relative_path.clone());
        if self.fail.as_ref() == Some(&file.relative_path) {
            Err(std::io::Error::other("fixture failure"))
        } else {
            Ok(())
        }
    }
}
