# Task 4 implementation report

## RED / GREEN

- RED: `cargo test --test task4` failed to compile because the new `persistence` module did not exist. After the first implementation pass, two tests exposed noncanonical macOS temporary paths; the fixtures were corrected to preserve the no-symlink path policy.
- GREEN: `cargo test` passed 81 tests: 4 binary unit, 21 selected-folder, 11 Task 4, and 45 UI tests. New cases cover immediate `.app` enumeration, incomplete logical estimates without following links, whole-bundle confirmation and identity checks, exclusive Trash name collision, malformed plist sibling isolation, injected metrics, safe preference fallback, atomic save/reload, successful-only statistics, concurrent statistics writes, and compact controls.

## Safety and API boundaries

- App inventory starts only after a folder choice. Only immediate `.app` directories are candidates. The read-only logical byte estimator descends with a depth/entry bound and keeps only depth-bounded directory handles. Symlinks, changed directories, and device changes make estimates incomplete. No package interior is offered for removal.
- App cleanup freezes reviewed selections, checks root and bundle identities, requires separate confirmation, and uses the existing `SystemTrash` exclusive same-device rename, collision retry, destination check, and restore path. A different-device root is analysis only. Cleanup runs on a worker with cancellation and item outcomes; the review is invalidated after an attempt.
- Startup inventory reads documented LaunchAgent/Daemon directories through verified directory capabilities. Each malformed or unreadable plist is reported separately. Modern Login Items cannot be enumerated through Apple's public `SMAppService`; the screen directs users to System Settings > General > Login Items. Nothing is disabled or moved.
- `sysinfo` collects CPU after a second worker-thread sample, memory, and disk total/available. No process list, unsupported sensor, telemetry, or network client is used. Metrics are injectable for tests.
- Preferences and successful-operation history are local TOML under `~/Library/Application Support/MacCare`. Missing/corrupt/out-of-range preferences fall back without rewriting the source. Saves use a same-directory temporary file and rename. A process-wide mutex protects concurrent statistics updates; the privacy toggle prevents new history writes.

## Dependencies

Exact pins: `sysinfo 0.39.6` (MIT), `plist 1.10.1` (MIT), `serde 1.0.229` (MIT OR Apache-2.0), `toml 1.1.6` (MIT OR Apache-2.0). Licenses were checked in the downloaded crate manifests.

## Final commands

- `cargo test` — pass, 81/81.
- `cargo fmt --check` — pass.
- `cargo clippy --all-targets -- -D warnings` — pass.
- `git diff --check` — pass.

## Remaining limits

Logical size is an estimate and may be incomplete for unreadable content. Startup inventory intentionally excludes modern Login Items. Metrics unavailable on a machine show `Desteklenmiyor`. All fixture scans and mutations used temporary roots; no real user files were scanned or moved in tests.

## Review fix round

All nine review blockers plus the review suggestions are addressed. The work-in-progress diff did not compile (`E0308` on `Option<&LocalStore>` view calls, `E0451` from new private `QuickCleanView` fields used in test struct-update literals); completing the fix round started by making the tree compile, then adding focused tests for every remaining finding.

### RED evidence

- The uncommitted review-fix diff failed to compile before this round: `src/app.rs` passed `Option<&LocalStore>` while `settings`/`statistics` still took `&LocalStore`, and the new private `QuickCleanView` fields broke `..Default::default()` literals in `tests/ui.rs`.
- Mutation checks after the full fix (each reverted immediately, focused test observed failing):
  - Removing the Settings AccessKit label injection failed `settings_numeric_controls_expose_names_and_ranges` (`tests/ui.rs:1567`).
  - Removing `cancel_confirmation()` from `AppsView::set_selected` failed `selection_change_clears_the_frozen_confirmation` (`assertion failed: !view.confirm`).
  - Removing the CPU `is_finite`/range guard failed `unavailable_system_samples_stay_unavailable` (`tests/task4.rs:369`).

### GREEN evidence and commands

- `cargo test` — pass, 112 tests across 4 suites (was 90 before this round; 22 new assertions/tests added).
- `cargo fmt --check` — pass.
- `cargo clippy --all-targets -- -D warnings` — pass.
- `git diff --check` — pass.

### Finding-to-fix map

1. `LocalStore` now holds an `Arc<Dir>` capability opened through `scanner::open_verified_home`; reads use `O_NOFOLLOW` plus device/inode re-checks, writes use same-directory temp + `rename` through the capability, and preferences/history share one `flock`-serialized transaction (`.state.lock`). New tests reject relative/symlinked roots and prove corrupt files stay untouched.
2. App cleanup renders every bundle outcome with full failure text (including `.Trash/<destination>` recovery) in a virtualized list whose rows keep accessible full text; new UI test asserts the accessible label.
3. Apps, Startup, and System Monitor request bounded repaints while a worker runs; new tests prove worker results reach the views through `poll` without further user input.
4. `AppsView` freezes selected bundle identities in a pending plan and clears confirmation on any selection change; rows are disabled while confirming. The new test covers A→confirm→switch→B, proving the stale confirmation cannot start and only a fresh confirmation moves B.
5. `LocalStore::record_success_batch` aggregates only successful sizes into one locked read-modify-write with a single atomic persist; Quick Clean, selected-folder, and app cleanup all call it on their worker threads.
6. `record_success_batch` re-reads the saved `keep_local_statistics` preference under the transaction lock at commit time; tests cover opt-out/skip and re-enable.
7. `AppsView` verifies the home Trash device when inventory opens, disables selection/removal with a Turkish analysis-only notice, and the backend still re-validates; tests cover model guards and the disabled UI.
8. `metrics_from_samples` returns `None` for unsupported systems, empty CPU lists, non-finite/out-of-range CPU values, and impossible memory/disk tuples; the System Monitor renders `Desteklenmiyor`, covered by a UI test.
9. The bundle size walker accepts cancellation and progress, is bounded by `MAX_DEPTH`/`MAX_ENTRIES`, and marks incomplete estimates; a test cancels a large bundle mid-walk and asserts progress plus incomplete flags.

### Suggestions

- Settings numeric controls expose AccessKit names and min/max ranges (tests assert `Role::SpinButton` names and range bounds).
- Statistics history shows Turkish operation titles (`OperationKind::title`) and local readable timestamps via `libc::localtime_r`; tests cover the shape and absence of raw enum names.
- New cleanup→statistics integration test (macOS) runs a real temp-home cleanup, records only successful sizes exactly once, and honors the privacy opt-out.
- Threshold propagation into Quick Clean/clutter is covered by `apply_preferences` tests.
- Multi-instance persistence: preferences and history writes serialize through a stable advisory `flock` in addition to the process mutex; a test drives two independent store handles over one directory.

### Remaining limits

Cross-process serialization relies on `flock` semantics; it is exercised through two independent open handles rather than a spawned second process. Quick Clean candidate checkboxes stay inspectable while its worker moves the previously frozen selection, matching the review's frozen-plan requirement.

