# Task 2 — Safe Scan Core and Quick Clean

## Result

Implemented Quick Clean scanning and review with fixed `~/Library/Caches` and `~/Library/Logs` roots, a 30-day age threshold, regular-file-only candidates, symlink/package/mount exclusions, scan progress and cancellation, revalidation, and a confirmed move-to-Trash flow. Browser cookies and history remain out of scope and visibly carry a privacy warning. Tests use temporary directories and an injected fake Trash backend.

## Inherited RED state

The initial focused run, `cargo test --test ui --no-fail-fast`, failed to compile because `tests/ui.rs` imported `src/cleanup.rs`, which was missing. This confirmed the inherited incomplete state. Implementing the cleanup module and associated flow resolved that failure.

## Verification

- Focused UI suite: 13 passed.
- Full `cargo test`: 13 passed across 2 suites.
- `cargo fmt --check`: passed.
- `cargo clippy --all-targets -- -D warnings`: passed.

## Fixed-height row newline and wide-Unicode regression

Added a 360 px UI test with POSIX-legal path names and restore errors containing embedded newlines, CJK-wide glyphs, and emoji. RED showed `single_line_preview` preserved a newline in the long outcome text. The visible preview now replaces line-breaking controls with spaces and both virtualized row widgets use `egui::TextWrapMode::Truncate`; complete paths and errors remain in AccessKit labels and hover text. The test checks 30/36 px row bounds, full accessible text, scroll behavior, and access to the final outcome.

GREEN: focused UI suite 31 passed; full `cargo test` 31 passed across 2 suites; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` passed. No user files were accessed.

## Final reviewer follow-up: results, rename race, and scan UI

Added per-candidate Turkish result rows containing the reviewed relative path and its individual success/error; restore failures include `.Trash/<destination>` from the cleanup error. Added a deterministic pre-rename seam after the final leaf identity check. The test swaps the source at that point and confirms the destination identity mismatch is reported, the replacement is exclusively restored, the originally reviewed bytes remain available, and Trash stays empty.

Progress now uses an atomic counter updated at first observation and every 64 inspected entries, rather than one channel message per entry. The worker sends only its final result through a capacity-one sync channel, and the UI polls at most one result per frame. Completed results expose a new-scan action that clears the previous report, confirmation state, progress and result before starting again.

### RED / GREEN

- RED: regression tests initially failed to compile because the final-rename test seam, coalesced progress type, per-file formatter and one-result polling/reset API did not exist.
- GREEN: final-rename restore, path/error display (including `.Trash` location), progress coalescing, per-frame result polling and state reset tests pass.
- Focused UI suite: 27 passed.
- Full `cargo test`: 27 passed across 2 suites.
- `cargo fmt --check`: passed.
- `cargo clippy --all-targets -- -D warnings`: passed.

All race and Trash tests use temporary directories. No user files were scanned or changed.

## Large-result list virtualization

Virtualized candidate and cleanup outcome rows with bounded-height egui `show_rows` panels. Candidate accessibility labels show `~/Library/Caches/...` or `~/Library/Logs/...` full paths; per-file outcome rows retain the path, error and any `.Trash/<destination>` recovery detail. A 1,000-candidate/1,000-outcome UI regression initially observed 1,004 checkbox nodes before the change. It now verifies fewer than 40 visible rows per list, scrolling changes the visible rows in both panels, a visible candidate remains readable and selectable, and the layout works at 360 px wide.

Checks: focused UI suite 28 passed; full `cargo test` 28 passed across 2 suites; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` passed. All data was synthetic; no user files were scanned or changed.

## Immutable outcome paths and bounded row height

`CleanupReport` now stores a root-qualified display path (`~/Library/Caches/...` or `~/Library/Logs/...`) when each cleanup outcome is recorded. Quick Clean renders that saved path directly, without deriving a root from the candidate selection vector. A mixed-root regression records a successful cache item and failed log item, changes both category selections afterward, and verifies the path and outcome pairs remain unchanged.

Long candidate and outcome text is truncated to a single-line preview inside the fixed-height virtualized row. The complete path/error remains in the AccessKit label and hover text. At 360 px, a long failed-restore message remains discoverable, both row types stay within their declared heights, and the virtualized outcome list can scroll to its final row.

### RED / GREEN

- RED full-path test failed before the report change: it recorded only `cache.log`, without the root path.
- RED long-row test failed before truncation: candidate checkbox height exceeded the virtual row's 30 px allocation.
- GREEN focused and full test suites: 30 passed; formatting and clippy passed. Tests use synthetic or temporary data only.

## Exclusive Trash move review blockers

Pinned `libc` 0.2.190 and replaced the overwrite-capable directory rename with macOS `renameatx_np(RENAME_EXCL)`. A collision retries with the next generated name; other errors fail closed, with no overwrite fallback. Candidate parent resolution now returns one verified capability handle and leaf name; identity is checked against that same handle before the move and at the destination afterward. A post-move identity mismatch triggers an exclusive restore attempt to the source name, and the returned error records whether restore succeeded.

### RED

- The production-backend collision test failed because the old rename replaced the pre-existing collision item's bytes with the selected file's bytes.
- The source-swap test failed because the old backend returned success after moving the replacement file.

Both tests use a temporary home and `.Trash`. The source-swap hook deterministically replaces the entry after initial candidate revalidation while retaining the reviewed file under a separate temporary name.

### GREEN

- Collision retry production-backend test: passed; the pre-existing Trash entry retains its bytes and the selected file appears at a distinct destination.
- Source swap production-backend test: passed; mismatch is reported, reviewed bytes remain recoverable, replacement stays at source, and Trash remains empty.
- Focused UI suite: 23 passed.
- Full `cargo test`: 23 passed across 2 suites.
- `cargo fmt --check`: passed.
- `cargo clippy --all-targets -- -D warnings`: passed.

These production-backend syscall tests ran on macOS against temporary directories only. Non-macOS builds fail closed with `Unsupported` for exclusive Trash rename.

### RED / GREEN evidence

- RED collision: `production_trash_move_preserves_collision_and_uses_another_destination_name` failed against overwrite-capable `Dir::rename`: the expected pre-existing bytes were replaced by the selected file.
- RED swap: `production_trash_move_rejects_a_source_swapped_after_revalidation` failed because the backend returned `Ok(())` after the hook replaced the source.
- GREEN: both focused production-backend tests now pass with exclusive rename, same-parent leaf revalidation, post-move destination identity verification, and exclusive restore on a post-move identity mismatch.
- Final verification after this blocker fix: focused suite 23 passed; full `cargo test` 23 passed across 2 suites; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` passed.

Coverage includes explicit root boundaries, package and symlink exclusions, minimum age, scan cancellation, default-selected local categories, unconfirmed cleanup rejection, changed-file revalidation, symlink swap rejection, and zero fake backend calls for invalid/unconfirmed paths.

## Concerns

Permission-denied filesystem behavior is handled as a per-scan issue, but was not directly forced by a test because the environment runs with elevated filesystem access. The native confirmation UI and Trash adapter are compiled and covered through the shared cleanup API; no real user files were scanned or moved during testing.

## Security and UX review fix round

The follow-up review replaced path-based scan and delete operations with `cap-std` 4.0.3 directory capabilities and removed `trash` 5.2.9. The app verifies the home path component-by-component without following symlinks, then verifies `Library`, each allowed root, and descendant directories before and after opening them. Scanned candidates retain root kind, root device/inode, relative path, and file device/inode/size/mtime. Cleanup resolves and revalidates through the retained home capability. The production backend verifies a non-symlink, same-device `~/.Trash` and uses capability-relative `Dir::rename`; an unavailable or unsafe Trash leaves the source untouched.

Quick Clean category checkboxes now reflect and toggle all matching candidates. Browser cookie/history rows remain disabled and unchecked with the warning visible. A canceled scan displays a restart action, and issue messages are sent only through the final result so the UI does not announce them twice. Tests cover in-flight cancellation and a fresh restart, local category selection and browser defaults, unconfirmed/canceled no-op, successful fake backend calls, a `Library` ancestor symlink, a replaced descendant directory, file symlink swap, and issue delivery without duplicate progress events.

### RED

Added `scan_rejects_a_symlinked_library_ancestor` before replacing the scanner. Focused command: `cargo test --test ui scan_rejects_a_symlinked_library_ancestor -- --exact`. It failed as expected because the path-based scanner returned candidates reached through the symlink (`scanner escaped a symlinked Library ancestor`). This reproduced the review finding.

### GREEN

- Focused UI suite: `cargo test --test ui --no-fail-fast` — 19 passed.
- Full suite: `cargo test` — 19 passed across 2 suites.
- Formatting: `cargo fmt --check` — passed.
- Lint: `cargo clippy --all-targets -- -D warnings` — passed.

No scan or mutation was run against the user's home directory. All filesystem tests use canonicalized temporary directories and fake Trash backends.

## Additional test seams

Added an injected root opener so permission failures can be tested without chmod or relying on the elevated test user's OS permissions. The regression test injects `PermissionDenied` for Caches, confirms it is recorded, and confirms Logs still scans. Added `ensure_same_device` as the shared metadata device check and used it during candidate revalidation; the mismatch regression mutates the candidate's expected device and verifies cleanup reports failure without calling the fake Trash backend.

### RED

Before implementing the seams, the focused root-denial test compile failed because `scan_with_root_opener` and `ensure_same_device` were absent. This was the expected RED for the injected behavior hooks. A first assertion also used an OS-generated error phrase, while the injected error preserves its supplied message; the assertion was corrected to check that stable fixture message.

### GREEN

- Root denial/recovery focused test: passed.
- Device mismatch/no-backend-call focused test: passed.
- Focused UI suite: 21 passed.
- Full `cargo test`: 21 passed across 2 suites.
- `cargo fmt --check`: passed.
- `cargo clippy --all-targets -- -D warnings`: passed.
