# MacCare validation log

This document records how MacCare is validated and what was observed on the
development machine. It is an engineering artifact; product documentation lives in
`README.md` and `docs/feature-map.md`.

## Required gates

```sh
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
git diff --check
```

Latest full verification on this workstation (after the Task 5 hardening):

- `cargo test` — 123 passed: 13 unit tests (`src/main.rs` target), 21
  (`tests/selected.rs`), 19 (`tests/task4.rs`), 70 (`tests/ui.rs`).
- `cargo fmt --check` — pass.
- `cargo clippy --all-targets -- -D warnings` — pass, no warnings.
- `git diff --check` — pass.

## What the suites cover

- Unit tests (13): local-store capability and transaction seams, preference
  propagation into scan views, app selection/confirmation invalidation, startup
  worker feedback, statistics timestamp formatting, and virtualized-row helpers.
- `tests/selected.rs` (21): capability-rooted selected-folder scanning, symlink and
  device rejection, duplicate keeper rules, image limits, and cancellation.
- `tests/task4.rs` (19): app inventory and whole-bundle Trash moves, startup plist
  parsing, injected system metrics, batched statistics with the live privacy opt-out,
  cleanup→statistics integration, cancellable bundle size walk, Turkish operation
  titles.
- `tests/ui.rs` (72): shell navigation, AccessKit labels and selected state,
  responsive layouts at 320/390/1280 px, quick-clean and selected-folder confirm
  flows, error/outcome rendering, virtualized rows, light-surface guards, dialog
  Escape handling, the interactive-control accessible-name sweep, and the embedded
  icon-asset checks.

Task 5 additions include, among others:

- `the_content_surface_is_actually_painted_light` — inspects `FullOutput.shapes` and
  asserts the content surface (≥500k px²) and sidebar (≥20k px²) are painted in
  `theme::BACKGROUND`/`theme::SIDEBAR`, and that no opaque dark rectangle covers the
  window.
- `light_surface_survives_a_dark_system_theme` — configures the theme and asserts the
  active theme is Light and that the *dark* style slot also carries the light surface,
  so a later macOS theme flip cannot reintroduce egui's dark default style.
- `window_backdrop_matches_the_light_surface` — the eframe `clear_color` override
  returns `theme::BACKGROUND` instead of eframe's near-black default.
- `strong_text_stays_dark_on_the_light_surface` and `theme_text_contrast_meets_wcag_aa`
  — guard the regression where `strong()` headings picked up a white active-widget
  text color and disappeared on light cards; body, muted, card and selected-chip
  contrast ratios are ≥ 4.5:1.
- `sidebar_rail_stays_narrow_while_content_uses_the_width` — the icon rail is ≤130 px
  wide at 1280 px and the content column starts after it.
- `key_screens_fit_320_390_and_1280_widths` — long Turkish copy wraps inside 320, 390
  and 1280 px windows without overflow.
- `quick_clean_confirmation_dialog_cancels_on_escape` and
  `app_confirmation_dialog_cancels_on_escape` — Escape cancels the confirmation
  dialogs; events are queued through `Harness::event` because kittest feeds its own
  `RawInput`.
- `navigation_icons_decode_to_white_rgba_assets` — every embedded navigation icon and
  the brand mark decode as RGBA PNGs at `icons::ICON_PIXELS` (96 px), contain only
  white pixels with alpha, and are not blank.
- `icon_set_loads_one_texture_per_destination` — `IconSet::load` uploads exactly one
  texture per destination plus the brand mark into the live egui context.
- Icon artwork is generated at development time with the `agy` CLI on
  `gemini-3.8-flash` (stroke-only SVG brief: 24×24 viewBox, `stroke="#ffffff"`,
  `stroke-width="2"`, round caps/joins, geometry inside 2..22). `tools/build-icons.sh`
  rasterizes the SVGs to 96 px PNGs and the PNGs are committed; the app never loads
  artwork from the network or from disk at runtime.
- `interactive_controls_expose_accessible_names_on_every_screen` — walks the AccessKit
  tree of all eleven screens and asserts every Button/CheckBox/ComboBox/RadioButton/
  Slider/SpinButton/TextInput node exposes a name or value.

## Native verification (macOS)

`cargo run` was executed with the final build. The WindowServer listed the MacCare
window at 1060×792 (`CGWindowListCopyWindowInfo`), and window screenshots were
captured with `screencapture -x -o -l<window id>`:

- Default size: light content surface, dark readable headings and card titles, narrow
  icon rail (≈104 px including margins) with fully rendered icons, shortcut captions,
  and a highlighted selected chip in the Overview row.
- Custom icon set: the default capture also confirms the bespoke SVG-derived icons
  (gauge on the selected chip, broom, archive box, globe, pages, photos, app grid,
  rocket, monitor, bar chart, gear) plus the shield brand mark in the rail header and
  the Overview heading, all tinted at draw time.
- Compact size: the app was started once with a temporary `with_inner_size([390, 700])`
  to capture the compact layout (brand, "Araçlar" menu, single-column cards) and the
  size was reverted afterwards. AppleScript window resizing is unavailable in this
  environment (Accessibility permission), so the compact capture used the temporary
  size instead.

Environment caveats observed:

- The first `screencapture` attempts failed with "could not create image from window"
  until Screen Recording was effective for the terminal; the failure mode is
  environmental, not product-related.
- No cleanup, uninstall, startup change or scan was executed in the native runs; the
  app opens idle by design.
- Compact layouts at 320/390 px are additionally verified by the kittest geometry
  assertions.

## Accessibility review

- The AccessKit sweep found no unlabeled interactive controls on any screen, and the
  Settings numeric controls expose accessible names with min/max ranges.
- Manual VoiceOver/Accessibility Inspector passes were not possible from this terminal
  session and remain recommended before release; the sweep is a deterministic floor,
  not a full substitute.
- Reduced motion: egui 0.36 exposes no reduced-motion API, so there is no motion to
  reduce beyond standard window animations. Documented as a v1 exclusion.

## Visual differential notes

Compared with the supplied CCleaner macOS reference:

- Matched: narrow icon rail with a selected chip, light card-based content area,
  Turkish labels, keyboard shortcuts, per-tool introductions, review-before-action
  wording.
- Deliberately different: MacCare shows its own safety card, avoids cross-promotion
  panels, and the Startup screen states that it lists only LaunchAgent/Daemon plists.
- Remaining differences to revisit: card spacing is slightly looser than the reference.

## Safety notes for future verification

- Tests must keep using temporary directories and fake Trash backends; do not inspect
  or mutate real user caches, apps or startup items.
- Never run `cargo run` actions that scan, move or uninstall real user data during
  verification; the automated suites cover those flows with fixtures.
- Keep the `.superpowers/sdd/<plan>/` reports updated with RED/GREEN evidence whenever
  a review round changes behavior.

