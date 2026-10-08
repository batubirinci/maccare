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

## Review fix round — 2026-10-08

Implementation commit: `52667ff` (`fix: harden selected-folder cleanup review and worker lifecycle`). The pre-existing plan checkbox edit remains uncommitted and was not staged.

### Findings addressed

1. **Duplicate keeper safety:** Confirmation freezes each selected duplicate group with its keeper identity. Cleanup revalidates the keeper before each removal, so a missing or changed keeper fails that group's items without calling the Trash backend. A completed or cancelled cleanup discards the review; a second cleanup requires a new scan. Tests cover a vanished keeper, changed keeper, and prevention of a consecutive cleanup from stale results.
2. **Asynchronous cleanup and cancellation:** The confirmed plan runs on a worker thread. The UI reads atomic progress and polls a one-result channel once per frame. Cancellation is checked between moves, marks remaining items cancelled, and explains that a move already in progress finishes first. The view blocks duplicate starts. A blocking fake backend proves the UI remains active and that cancellation stops subsequent moves.
3. **Worker lifecycle:** Folder replacement is disabled while either worker is active. Cancelling a scan lets its worker finish before a replacement can start. Both scan and cleanup channel disconnections become visible terminal errors. Tests cover scan cancellation/replacement and scan disconnection.
4. **Directory handles:** The selected-folder walk is depth first, holding directory capabilities for the current path rather than queuing every sibling. A fixture with 256 sibling directories and 32 levels finds all 257 files. Injected file and directory metadata permission errors are reported while sibling files continue to scan.
5. **Package boundaries:** A selected root inside a known package is rejected, including the package directory itself and nested paths. The recursive exclusion and root check share the same package suffix list. Tests cover `Foo.app` and `Foo.app/Contents`.
6. **Bounded frame work:** Duplicate, photo, clutter, issue, and cleanup outcome rows use virtualized scroll lists. Selection count and bytes update on selection changes; selected paths are cloned only while freezing the confirmation plan. Duplicate groups display headings and separate keeper/removal controls, and photo rows show size, dimensions, and readable/corrupt status alongside the path. Tests inspect visible group and photo labels and confirm only a bounded number of issue rows render.
7. **Image inspection:** Decoder limits apply during both dimension inspection and decode, and decoded dimensions are compared with the inspected dimensions. Oversized and corrupt images remain isolated per item. A crafted PNG header verifies the width limit during dimension inspection.
8. **Explicit approval and production Trash:** Preparing the dialog now leaves `SelectedCleanupPlan.confirmed` false; pressing the confirm action records approval and starts the worker. Cancelling the dialog makes zero backend calls and starts no worker. Keeper controls are disabled while the plan is frozen. A macOS temp-home integration test runs `SystemTrash` with a pre-existing destination collision and verifies the collision is preserved and the selected payload moves to a distinct name in `.Trash`.

### RED / GREEN evidence and final checks

- RED: `cargo test prepared_cleanup_plan_is_not_yet_user_confirmed --quiet` failed because preparing the dialog had already set `confirmed=true`. GREEN: it passes after approval is recorded only in `start_cleanup_with`.
- New tests for dialog cancellation, real selected-folder `SystemTrash` collision handling, and injected unreadable directory passed. Earlier review tests for keeper changes, cancellation, worker lifecycle, virtualized issues, and image limits also passed.
- `cargo test`: passed, 3 unit + 20 selected-folder integration + 41 UI tests.
- `cargo fmt --check`: passed.
- `cargo clippy --all-targets -- -D warnings`: passed after fixing both `collapsible_if` findings.
- `git diff --check`: passed. All filesystem fixtures used temporary directories; no user data was scanned or modified.

### Remaining limitations

- External-volume selected roots remain analysis only because the current Trash backend requires the same home volume.
- Native picker behavior and VoiceOver need manual window validation. The automated tests inject selected paths and inspect egui accessibility state.
- The depth-first walker uses one directory handle per nesting level; extremely deep trees remain subject to the operating system's handle and path limits.
- Cancellation takes effect between atomic rename attempts. If an atomic move is already underway, it can finish before the cancellation flag is observed.

## Final review polish — 2026-10-08

Implementation commit: `cd5099a` (`fix: reserve selected-folder virtual row heights`). The unrelated plan checkbox edit remains uncommitted.

- Duplicate and photo virtual rows now reserve exactly their declared 54 px and 68 px content heights. A fixed row creates an exact egui allocation and renders controls within its rectangle. At 360 px, large-list UI tests verify bounded visible rows, correct vertical positions, keeper and removal interaction, scrolling to the last duplicate group, and size/dimension/status metadata beside the last photo.
- A cleanup-worker channel disconnect is now covered by a UI state test. It verifies a visible terminal error, cleared worker and review state, an enabled folder picker, and successful rescan. The production disconnect behavior already passed this added characterization test.
- A focused directory-open injection seam covers failure after metadata succeeds. Its test verifies the denied directory appears as one issue and a sibling directory's file is still found. The earlier metadata-denial test remains separate.

RED: `cargo test large_ --test ui -- --nocapture` failed the duplicate and photo row spacing assertions before the exact allocation. A first `allocate_ui` attempt still failed: the measured row spans were 51 px per three duplicate rows and 36 px per photo row because egui can shrink that allocation to its contents. Exact allocation made both tests GREEN. The directory-open test was RED with the seam absent, then GREEN after adding it.

Final commands: `cargo test` passed (4 unit, 21 selected-folder integration, 44 UI tests); `cargo fmt --check` passed; `cargo clippy --all-targets -- -D warnings` passed; `git diff --check` passed. All fixtures used temporary directories; no user data was accessed.
