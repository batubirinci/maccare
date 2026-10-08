#![allow(dead_code)]

#[path = "../src/cleanup.rs"]
mod cleanup;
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
fn duplicate_scan_hashes_same_size_files_and_skips_packages_and_links() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("a"), b"same").unwrap();
    fs::write(folder.path().join("b"), b"same").unwrap();
    fs::write(folder.path().join("different"), b"else").unwrap();
    fs::create_dir(folder.path().join("Hidden.app")).unwrap();
    fs::write(folder.path().join("Hidden.app/c"), b"same").unwrap();
    std::os::unix::fs::symlink(folder.path().join("a"), folder.path().join("linked")).unwrap();
    let root = selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    let result = duplicates::scan(root, &AtomicBool::new(false), |_| {});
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
    let mut result = duplicates::scan(root, &AtomicBool::new(false), |_| {});
    result.groups[0].selected[1] = true;
    assert!(result.reviewed_files().is_err());
    result.groups[0].keep = Some(0);
    assert_eq!(result.reviewed_files().unwrap().len(), 1);
    result.groups[0].selected[0] = true;
    assert!(result.reviewed_files().is_err());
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
    assert!(result.images[0].error.as_deref().unwrap().contains("pixel"));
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
    assert!(
        cleanup::move_selected_folder(
            &home_capability,
            &root,
            &files,
            &[true, true],
            false,
            &mut backend
        )
        .is_err()
    );
    assert!(backend.paths.is_empty());
    backend.fail = Some("second".into());
    let report = cleanup::move_selected_folder(
        &home_capability,
        &root,
        &files,
        &[true, true],
        true,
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
    let error =
        cleanup::move_selected_folder(&home_capability, &root, &files, &[true], true, &mut backend)
            .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::Unsupported);
    assert!(backend.paths.is_empty());
    assert_eq!(fs::read(home.path().join("file")).unwrap(), b"data");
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
