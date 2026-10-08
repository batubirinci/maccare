# MacCare Rust/egui Uygulaması Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to implement this plan task-by-task.

**Goal:** Build an open-source native macOS maintenance app in Rust/egui, based on the observed CCleaner Mac UI and safe local file workflows.

**Architecture:** Eframe owns the native window and egui UI. The app uses a typed screen/state model, safe filesystem scan services, and a Trash backend. Slow scans run off the UI thread and send progress/results through channels. UI and scanner tests use egui_kittest and temporary directories.

**Tech Stack:** Rust 1.95+, eframe/egui 0.36.2, egui_kittest 0.36.2, cap-std 4.0.3, libc 0.2.190 (macOS `renameatx_np(RENAME_EXCL)`), rfd 0.17.2, blake3 1.8.7, image 0.25.10, sysinfo 0.39.6, tempfile 3.27.0.

**Spec:** `docs/superpowers/specs/2026-10-08-maccare-rust-egui-design.md`

## Global Constraints

- UI copy is Turkish; app name is MacCare.
- No checkout, license gate, telemetry, or background scan.
- Quick Clean uses only its explicit user cache/log roots. Other scans require a folder selected by the user.
- Never follow symlinks, recurse into `.app` packages, or cross mount points.
- Browser history/cookies are unselected by default and show a sign-out/privacy warning.
- No file is moved before the user reviews and confirms the exact selection.
- Files go to the system Trash; no permanent deletion.
- Trash moves use atomic no-replace semantics; a name collision retries and never overwrites an existing Trash item.
- Revalidate selected paths and scan-time metadata immediately before moving.
- Tests use temporary directories and fake cleanup backends only.
- No driver/software updater or Recuva/Speccy panel in the macOS app.
- `cargo run`, `cargo test`, `cargo fmt --check`, and `cargo clippy --all-targets -- -D warnings` are required checks.

## Review Focus

1. A symlink in any ancestor, `.app` package, or nested mount must not escape or widen the capability root; test ancestor and descendant links plus device mismatch.
2. A file changed or replaced after preview must not be lost; revalidate by capability handle and test changed identity plus symlink swap, restoring any post-move identity mismatch when possible.
3. A pre-existing Trash entry must never be overwritten; test destination collision and retry using a temp home.
4. An unconfirmed cleanup plan must make zero calls to the Trash backend; test cancel and confirm separately.
5. Cookies/history must stay unchecked by default and expose the sign-out warning; test visible warning and selection state.
6. A permission-denied root or corrupt image must not stop unrelated results; inject permission errors in tests because this host has elevated filesystem access.

## File Map

- `Cargo.toml`, `Cargo.lock` — native crate, pinned dependency resolution, dual MIT/Apache license metadata.
- `.gitignore` — Rust build and local IDE artifacts.
- `LICENSE-MIT`, `LICENSE-APACHE` — open-source licenses.
- `src/main.rs` — eframe startup.
- `src/app.rs` — `MacCareApp`, navigation, screen state, `eframe::App::ui`.
- `src/theme.rs` — colors, spacing, card, and control styles.
- `src/model.rs` — `Tool`, category, scan candidate, results, and operation status.
- `src/views/overview.rs` — overview banner and five primary feature cards.
- `src/views/quick_clean.rs` — category selection, scan progress, review, confirm, and result.
- `src/views/duplicates.rs` — selected-folder duplicate search and review.
- `src/views/photos.rs` — selected-folder image inspection.
- `src/views/clutter.rs` — large/old temporary files.
- `src/views/browser_data.rs` — browser cache/cookie/history categories and warnings.
- `src/views/apps.rs` — read-only app list and confirmed move-to-Trash action.
- `src/views/startup.rs` — read-only login-item inventory.
- `src/views/system_monitor.rs` — CPU, memory, and disk summary.
- `src/views/statistics.rs` — local-only cleanup counts and history.
- `src/views/settings.rs` — scopes, age threshold, and privacy choices.
- `src/scanner/mod.rs`, `roots.rs`, `duplicates.rs`, `photos.rs` — safe enumeration and classifiers.
- `src/cleanup.rs` — cleanup preview, capability-handle revalidation, no-clobber `.Trash` move backend, collision retry, and outcome report.
- `src/persistence.rs` — local preferences and statistics.
- `tests/ui.rs` — egui_kittest navigation, scan, review, dialog, and responsive UI tests.
- Rust unit tests next to scanner/cleanup/persistence modules — safe temp-dir contracts.
- `README.md` — runtime, build, test, safety, and limitations.
- `docs/feature-map.md` — observed Mac IA and Pro Plus source mapping.
- `docs/validation.md` — visual differential and adversarial QA results.

## Shared Interfaces

- `Tool` in `src/model.rs` has variants `Overview`, `QuickClean`, `Clutter`, `BrowserData`, `Duplicates`, `Photos`, `Apps`, `Startup`, `SystemMonitor`, `Statistics`, and `Settings`.
- `FileCandidate` contains `root: ScanRootKind`, `relative_path: PathBuf`, `category: FileCategory`, `size_bytes: u64`, `modified: Option<SystemTime>`, `device: u64`, `inode: u64`, and `selected: bool`.
- `ScanReport` contains `candidates: Vec<FileCandidate>` and `failures: Vec<ScanFailure>`; a per-path failure does not fail the entire scan.
- `TrashBackend` exposes `fn move_to_trash(&mut self, home: &cap_std::fs::Dir, candidate: &FileCandidate) -> Result<(), CleanupError>`.
- `CleanupSummary` contains moved relative paths and per-path failures. Tests inject a fake `TrashBackend`; production uses capability-relative `renameatx_np(RENAME_EXCL)` into `~/.Trash`, with collision retry.
- `MacCareApp` owns the selected `Tool`, current view data, and operation state. Scanners return data through channels and never mutate UI state from a worker thread.

## Task 1: Native Shell and Overview

**Files:** `Cargo.toml`, `Cargo.lock`, `.gitignore`, `LICENSE-MIT`, `LICENSE-APACHE`, `src/main.rs`, `src/app.rs`, `src/theme.rs`, `src/model.rs`, `src/views/mod.rs`, `src/views/overview.rs`, `tests/ui.rs`

- [x] Add failing UI tests for initial Overview, all 11 navigation destinations, selected navigation state in AccessKit and visible UI, unique names for all five card actions, app title, safe-operation notice, keyboard labels, and narrow-window overflow.
- [x] Run tests and confirm expected failures before app code exists.
- [x] Implement eframe entry point, MacCare shell, sidebar, overview, design tokens, keyboard navigation, AccessKit labels and selected state, unique card-action labels, and open-source license.
- [x] Run `cargo test` and confirm the native window starts with `cargo run`.

## Task 2: Safe Scan Core and Quick Clean

**Files:** `Cargo.toml`, `Cargo.lock`, `src/main.rs`, `src/scanner/mod.rs`, `src/scanner/roots.rs`, `src/model.rs`, `src/cleanup.rs`, `src/app.rs`, `src/views/quick_clean.rs`, `src/views/mod.rs`, `tests/ui.rs`

- [x] Add failing tests for root allowlist, ancestor/descendant symlinks, mount-device mismatch, injected permission denial, age filter, progress/in-flight cancel/restart, selected categories, cookie/history default-off, confirmation/cancel, path revalidation, fake Trash backend calls, and no-replace destination collision.
- [x] Run focused tests and confirm failures.
- [x] Add reviewed `cap-std` 4.0.3 and `libc` 0.2.190 dependencies plus `tempfile` 3.27.0 for safe test fixtures. Implement capability-rooted scanner, typed review state, background progress channel, accessible category selection, explicit confirmation, atomic no-replace `.Trash` move, collision retry, and per-item outcome report.
- [x] Test injected permission errors, changed files, ancestor/descendant symlink swaps, cancellation/restart, successful/cancelled confirmation, and no-op on unconfirmed cleanup.

## Task 3: Duplicates, Photos, and Cloud Folders

**Files:** `src/scanner/duplicates.rs`, `src/scanner/photos.rs`, `src/views/duplicates.rs`, `src/views/photos.rs`, `src/views/clutter.rs`, `src/cleanup.rs`, tests

- [x] Add failing temp-directory tests for same-size/different-hash files, symlink exclusion, per-image resolution, unreadable files, and selected folder boundaries.
- [x] Run focused tests and confirm failures.
- [x] Implement rfd folder selection, streaming BLAKE3 duplicate scan, image dimension inspection, and user-reviewed results.
- [x] Use the same preview/confirm/Trash path as Quick Clean; no cloud account login or network API.

## Task 4: Apps, Startup, System Monitor, Statistics, Settings

**Files:** `src/views/apps.rs`, `src/views/startup.rs`, `src/views/system_monitor.rs`, `src/views/statistics.rs`, `src/views/settings.rs`, `src/persistence.rs`, `src/app.rs`, tests

- [x] Add failing tests for read-only app/startup inventory, system metrics refresh, local statistics, and safe settings persistence.
- [x] Run focused tests and confirm failures.
- [x] Implement common Applications-folder inventory; only selected `.app` bundles can be moved to Trash after confirmation. Keep startup inventory read-only.
- [x] Implement CPU/memory/disk summary, local stats, scan thresholds, and privacy settings.
- [x] Test corrupt preferences fallback, inaccessible directories, and local-only data.
- [x] Review fix round (findings 1–9): capability-confined `LocalStore`, per-bundle outcomes with recovery text, worker repaint, frozen app confirmation, batched off-thread statistics, live privacy enforcement, analysis-only cross-device apps, `None` metrics, cancellable size walk. Verified by mutation RED checks plus the full gates (commit `3e764fb`).

## Task 5: Accessibility, Visual Differential, Docs, and Hardening

**Files:** UI modules, `README.md`, `docs/feature-map.md`, `docs/validation.md`, Cargo config

- [x] Add failing egui_kittest assertions for all main navigation, dialog focus/escape, selected state labels, 320/390/1280 widths, Turkish long text, and reduced motion if supported. Reduced motion is documented as unsupported (egui 0.36 has no such API) in `docs/validation.md`.
- [x] Run focused tests and confirm failures (mutation RED checks for the light surface, glyph support, Escape handling, and confirmation invalidation).
- [x] Compare native app to the supplied Mac CCleaner screenshot and actual app states. Refine spacing, typography, icon rail, cards, and scan result screen until no high-impact visual mismatch remains. Fixed the dark content surface, the vertical content column, the wide sidebar (now an ~104 px icon rail), invisible `strong()` text, and tofu icons; native captures at 1060×760 and 390×700 confirm the result.
- [x] Automate the VoiceOver proxy: an AccessKit sweep asserts every interactive control on all eleven screens is labeled and Settings exposes names/ranges. A manual VoiceOver/Accessibility Inspector pass remains recommended and is noted in `docs/validation.md`.
- [x] Document Cargo runtime, safe access boundaries, data deletion rules, crate licenses, and OS-specific feature exclusions.
- [x] Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo run`; capture differential notes.
