# Task 3 report — selected-folder analysis

## Changed files

- `Cargo.toml`, `Cargo.lock`: pinned `rfd` 0.17.2, `blake3` 1.8.7, and `image` 0.25.10.
- `src/scanner/selected.rs`, `duplicates.rs`, `photos.rs`, `mod.rs`: retained selected directory capability, scoped recursive walk, duplicate hashing, photo inspection, and clutter selection.
- `src/cleanup.rs`: shared Quick Clean's exclusive, capability-relative Trash rename and per-item outcomes with selected-folder cleanup.
- `src/views/selected_folder.rs`, `duplicates.rs`, `photos.rs`, `clutter.rs`, `mod.rs`, `src/app.rs`: picker, background scanning, review, confirmation, and navigation.
- `tests/selected.rs`, `tests/ui.rs`, `tests/fixtures/one-pixel.png`: temp-directory and UI tests.

The pre-existing edit to `docs/superpowers/plans/2026-10-08-maccare-egui.md` was preserved and excluded from this implementation.

## Safety decisions

- The native picker result is opened immediately by walking absolute path components without following symlinks. An `Arc<cap_std::fs::Dir>` and its device/inode are retained through scan, review, confirmation, and cleanup. Descendants are opened only relative to this capability; each parent and file identity is checked again before movement.
- Recursive scans skip symlinks, package directories, non-regular entries, and device crossings. File-level read/decode failures are reported without aborting other results. Progress uses an atomic count and a one-result bounded channel.
- Duplicate files are grouped by size, then streamed into BLAKE3; no file content is loaded whole. A group needs a designated keeper plus separate explicit selections for the other copies. Photos and clutter start with every move selection off.
- BLAKE3 reads in 64 KiB chunks and checks the cancellation flag between reads, so a large same-size candidate can be interrupted within a file.
- Photo input is capped at 128 MiB, dimensions are read first, a 256 MiB decoded-pixel estimate is enforced, and image decoder limits are also applied. Corrupt images stay visible with an error.
- Selected roots on a different device from the verified home directory are visibly read-only. Cleanup rejects them before invoking a Trash backend. Same-device moves reuse Quick Clean's no-clobber `renameatx_np(RENAME_EXCL)` operation and verify the destination identity. No permanent-delete fallback exists.
- Google Drive and OneDrive wording refers only to locally synced folders. No network or account integration was added.

## RED / GREEN evidence

- `rtk cargo test selected_folder_destinations_offer_a_folder_picker --test ui`: RED, missing `Klasör seç` button. After view wiring: GREEN.
- `rtk cargo test --test selected`: RED, missing selected scanner modules; after initial scanner implementation: GREEN for the first six scoped tests.
- `rtk cargo test --test selected selected_cleanup_needs_confirmation_and_reports_each_result`: RED, missing selected-folder Trash API; after implementation: GREEN.
- `rtk cargo test --test selected photo_decoder_rejects_oversized_dimensions_before_decoding`: RED, oversized image lacked the expected pixel-limit error; after header check: GREEN.
- `rtk cargo test --test selected selected_cleanup_rejects_other_device_before_backend_runs`: RED, returned `InvalidData` instead of the required `Unsupported` device result; after changing the validation order: GREEN.
- `rtk cargo test hashing_stops_between_chunks_when_scan_is_cancelled`: RED, missing in-stream hashing helper; GREEN after bounded chunk reads and per-chunk cancellation. The test uses a temporary 256 KiB file and deterministically cancels after its first read.

## Final commands and results

- `rtk cargo test`: 45 passed across three suites.
- `rtk cargo fmt --check`: passed.
- `rtk cargo clippy --all-targets -- -D warnings`: passed, no issues found.

All file fixtures are temporary directories or the committed one-pixel PNG. No user files were scanned or moved.

## Remaining limitations

- External-volume movement remains disabled; per-volume macOS Trash handling is a future task.
- The native folder picker and VoiceOver behavior need manual validation in a macOS window; automated tests use direct path injection and egui's accessibility tree.
- Image decoder allocation limits are not a hard process-memory ceiling; the separate input and decoded-pixel checks bound common image formats, while decoder implementation overhead remains outside a strict cap.
