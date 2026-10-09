# MacCare agent instructions

## Start here

1. Read `notes/session-logs/2026-10-08-maccare-handoff.md` before making changes.
2. Run `git status --short` and inspect existing diffs. Preserve uncommitted work.
3. Verify test baseline with `rtk cargo test` (all 261 tests across 10 suites pass).

## Product scope

MacCare is an open-source Rust/egui macOS maintenance app inspired by the user's CCleaner reference. It is the application itself, not a pricing page or plan selector. Use Turkish UI copy, descriptive accessibility labels, and a local-only design. Do not add network APIs, cloud account login, telemetry, Windows-only updaters, Recuva, or Speccy screens.

## Safety rules

- Never start a scan when the app opens or when navigation changes. The user starts each scan.
- Keep filesystem access capability-relative. Reject symlinks, package traversal except the read-only `.app` size estimator, and mount/device crossings.
- Tests must use temporary directories and fake Trash backends. Do not inspect or mutate real user files, caches, apps, or startup items during development.
- Move only items the user selected after a separate confirmation. Use the same-device macOS Trash path with exclusive/no-clobber rename. Never permanently delete, copy-delete, overwrite an existing Trash item, or remove app support files outside the selected `.app` bundle.
- Selected roots on another device are analysis-only until a safe per-volume Trash adapter exists.
- Keep startup inventory read-only. Call the LaunchAgent/Daemon subset what it is; do not claim a complete Login Items inventory.
- Persist preferences and statistics only under `~/Library/Application Support/MacCare`. Respect the current local-statistics privacy choice. Do not write user data to the repository.

## Engineering workflow

- Before a feature or fix: map code paths, research unstable platform/library behavior from primary sources, update the plan/brief, then implement.
- Use tests-first: add a focused failing test, observe RED, implement the smallest fix, observe GREEN, then run the full gates.
- Follow the user-supplied team workflow: explorer → researcher → plan → coder → tester → reviewer. Give agents explicit file ownership and remind them to preserve other agents' work. Keep shared-file edits sequential.
- Treat review findings as required work unless explicitly documented as a nonblocking ruling in the SDD ledger.
- Use Conventional Commit messages. Do not commit unrelated or pre-existing user changes.
- In this environment, prefix shell commands with `rtk` when available.

## Required checks

Before marking a task complete, run:

```sh
rtk cargo test
rtk cargo fmt --check
rtk cargo clippy --all-targets -- -D warnings
rtk git diff --check
```

For native UI changes, also run `rtk cargo run`, inspect the macOS app with CUA, and verify the relevant screen at compact and wide sizes. Do not claim visual parity from egui tests alone.

## Current handoff

- **Architecture & Status:**
  - Tasks 1–5 (Foundation & Visual Polish) are reviewed and committed.
  - Tasks 1–8 of `docs/superpowers/plans/2026-10-08-maccare-illustrated-ui.md` (Lyon SVG compilation, vector rigging, warm flat palettes, dynamic charts, hero illustrations) are complete and committed (`07b6567`).
  - 10-Screen Redesign (Tasks 1–6 of `docs/superpowers/plans/2026-10-09-maccare-screen-redesign.md` & Variation 1 Rollout) is complete and committed (`fedc063`, `9a6fc21`):
    - All 10 views fully embody Variation 1 ("Warm Flat & Karakterli / Maskotlu") approved by user:
      - Custom warm flat hero headers (`views::common::hero_header`) with mascot character icons on every screen.
      - Styled Coral (`#FF6B6B`) primary buttons (`views::common::primary_button`) with dark ink outlines and rounded corners.
      - Rich multi-column card grids replacing lonely buttons and empty spaces.
      - `src/views/browser.rs`: 3-column browser cards (Safari, Chrome, Firefox) + cookie protection status pills.
      - `src/views/selected_folder.rs`: 2-column location cards (`~/Downloads`, `~/Documents`, `~/Desktop`, `~/Pictures`) + Finder picker card + guidance boxes.
      - `src/views/apps.rs`: 2-column system & user applications quick preset cards + Finder picker + safe uninstall guide.
      - `src/views/startup.rs`: 2-column Launchd background services & Login items guidance cards + status pills (`[Açılışta Çalışır]`, `[Sürekli Aktif]`).
      - `src/views/system_monitor.rs`: Control bar with Coral refresh button, 3-column preview cards in idle (CPU, RAM, SSD), and dynamic vector gauges in active mode.
      - `src/views/statistics.rs`: Header bar with Coral refresh button, 3 KPI cards (`KAZANILAN ALAN`, `BAŞARILI İŞLEM`, `GİZLİLİK DURUMU`), and formatted history.
      - `src/views/settings.rs`: 2x2 grid of 4 thematic cards (Görünüm & Tema, Hareket & Görseller, Temizlik Eşikleri, Gizlilik & Depolama) + Coral save button.
      - `src/views/quick_clean.rs`: 3 scope cards with status pills, sleeping disk mascot idle scene, and Coral scan button.
      - `src/app.rs`: De-duplicated headers, centered responsive layout, clean routing.
  - Release bundle `target/MacCare.app` (v0.1.0) is built and verified via `tools/build-app.sh --release`.
  - All gates are GREEN: `rtk cargo test` (261 passed, 10 suites), `rtk cargo fmt --check`, `rtk cargo clippy --all-targets -- -D warnings`, `rtk git diff --check`.
