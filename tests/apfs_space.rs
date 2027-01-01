//! Pure, synthetic tests: no path is opened and no system command is run.
#[path = "../src/scanner/apfs_space.rs"]
mod apfs_space;
use apfs_space::{Capacity, on_startup_disk, snapshot_dates};
use std::path::Path;

#[test]
fn available_is_not_identical_to_free_and_purgeable_is_not_extra_disk_usage() {
    // 100 blocks, 40 free, 30 available to user, block 10 bytes; 3 of 6 used measured.
    let c = Capacity::from_blocks(100, 40, 30, 10, Some(500), 300).unwrap();
    assert_eq!(
        (c.total, c.used, c.scanned, c.unaccounted),
        (1000, 600, 300, 300)
    );
    assert_eq!(c.purgeable_estimate, Some(200));
}
#[test]
fn sparse_scope_or_divergent_snapshots_cannot_underflow_or_overclaim() {
    let c = Capacity::from_blocks(100, 5, 5, 1, Some(2), 120).unwrap();
    assert_eq!((c.unaccounted, c.purgeable_estimate), (0, Some(0)));
    assert_eq!(
        Capacity::from_blocks(100, 10, 10, 1, None, 0)
            .unwrap()
            .purgeable_estimate,
        None
    );
    assert!(Capacity::from_blocks(u64::MAX, 0, 0, 4096, None, 0).is_none());
    assert!(Capacity::from_blocks(0, 0, 0, 4096, None, 0).is_none());
    assert!(Capacity::from_blocks(9, 10, 5, 1024, None, 0).is_none());
    assert!(Capacity::from_blocks(9, 2, 3, 1024, None, 0).is_none());
}
#[test]
fn snapshot_list_is_verified_deduplicated_and_has_no_guessed_sizes() {
    let text = "Snapshots for volume group containing disk /:\ncom.apple.TimeMachine.2024-02-29-170525.local\ncom.apple.os.update-ABCD\ncom.apple.TimeMachine.2024-02-29-170525.local\ncom.apple.TimeMachine.2023-12-31-230105\n";
    assert_eq!(
        snapshot_dates(text).unwrap(),
        ["2024-02-29 17:05:25", "2023-12-31 23:01:05"]
    );
    assert!(
        snapshot_dates("Snapshots for disk /:\n")
            .unwrap()
            .is_empty()
    );
    for input in [
        "",
        "Error: volume busy",
        "com.apple.TimeMachine.2025-02-29-170525.local",
        "com.apple.TimeMachine.2025-12-30-116075.local",
        "garbled\ncom.apple.TimeMachine.2020-01-01-000000.local",
    ] {
        assert!(snapshot_dates(input).is_none(), "{input}");
    }
}
/// Swap files live in the startup disk's container only: no other disk may show them as its own.
#[test]
fn swap_belongs_to_the_startup_disk_only() {
    for mount in ["/", "/System/Volumes/Data"] {
        assert!(on_startup_disk(Path::new(mount)), "{mount}");
    }
    for mount in [
        "/Volumes/USB",
        "/Volumes/USB/System/Volumes/Data",
        "/Volumes",
        "/System",
        "",
    ] {
        assert!(!on_startup_disk(Path::new(mount)), "{mount}");
    }
}
