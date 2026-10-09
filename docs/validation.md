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

Latest full verification on this workstation (after the warm-flat illustrated UI round):

- `cargo test` — 227 passed (9 suites): 26 unit tests (`src/main.rs` target), 22 (`tests/charts.rs`), 5 (`tests/illustration_compile.rs`), 1 (`tests/illustration_contract.rs`), 8 (`tests/illustration_rig.rs`), 2 (`tests/illustration_ui.rs`), 25 (`tests/selected.rs`), 21 (`tests/task4.rs`), 117 (`tests/ui.rs`).
- `cargo fmt --check` — pass.
- `cargo clippy --all-targets -- -D warnings` — pass, no warnings.
- `git diff --check` — pass.

## What the suites cover

- Unit tests (26): local-store capability and transaction seams, preference
  propagation into scan views, app selection/confirmation invalidation, startup
  worker feedback, statistics timestamp formatting, virtualized-row helpers,
  SVG path parsing (lines, curves, arcs, shorthand and implicit repetition,
  element geometry, stroke scaling, rejection of unsupported constructs),
  animation helpers (easing bounds, convergence without overshoot, colour
  interpolation, arc geometry, palette fade), and appearance resolution
  (system/light/dark → palette).
- `tests/selected.rs` (25): capability-rooted selected-folder scanning, symlink and
  device rejection, duplicate keeper rules, image limits, and cancellation.
- `tests/task4.rs` (21): app inventory and whole-bundle Trash moves, startup plist
  parsing, injected system metrics, batched statistics with the live privacy opt-out,
  cleanup→statistics integration, cancellable bundle size walk, Turkish operation
  titles, and preference round-trips that carry the appearance key.
- `tests/ui.rs` (85): shell navigation, AccessKit labels and selected state,
  responsive layouts at 320/390/1280 px, quick-clean and selected-folder confirm
  flows, error/outcome rendering, virtualized rows, palette guards in both themes,
  appearance switching from the settings screen, the animated rail chip, dialog
  Escape handling, the interactive-control accessible-name sweep, and the embedded
  vector-icon checks.

## Vector-rendering / dark-theme round additions

- `motion::tests::*` — ease-out bounds and monotonicity, exponential approach that
  converges within ~0.75 s without overshooting, colour interpolation endpoints,
  arc geometry staying inside its rect (spinner and gauge painted through a live
  egui context with the texture upload queue cleared).
- `vector::tests::*` — `M L H V` line commands, arc geometry staying one radius from
  its chord, cubic/quadratic shorthand plus implicit repetition, `circle`/`ellipse`/
  `rect`/`line` element geometry, stroke width scaling with the target rect, and
  rejection of `<g>`, missing roots and unknown commands.
- `theme::tests::appearance_maps_system_to_the_macos_theme` — `Light`/`Dark` always
  resolve to their palette; `System` follows the reported macOS theme.
- `theme::tests::palette_transition_fades_and_settles_on_the_target` — the fade
  renders intermediate palettes and settles on the target within 60 frames.
- `every_icon_source_parses_into_stroke_geometry` — all 15 embedded sources stay
  inside the supported subset (no `<g>`, transforms, styles or fills), parse, stay
  inside the 24×24 viewBox and are not degenerate.
- `icon_set_draws_distinct_vector_shapes_for_every_destination` — each destination
  produces ≥2 stroke shapes, none of them `Mesh`/`Rect` (i.e. no raster or surface
  draws), with ≥10 visually distinct signature sets; the appearance options map to
  sun/moon and `System` reuses the monitor icon.
- `theme_text_contrast_meets_wcag_aa` — body, card, muted, selected-chip and warning
  contrast ≥ 4.5:1 in **both** palettes.
- `a_palette_is_written_into_both_theme_slots` and
  `window_backdrop_matches_the_active_palette` — the palette reaches both egui theme
  slots and eframe's `clear_color`, so a macOS theme flip cannot override it.
- `dark_appearance_paints_the_dark_surface_and_stays_readable` — with the saved
  appearance set to Dark, ≥500k px² of the window is painted in
  `DARK_PALETTE.background` and the light surface is gone after the fade settles.
- `appearance_selector_exposes_accessible_options_and_switches` — the settings screen
  exposes `Görünüm: Sistem/Açık/Koyu` as accessible buttons; clicking "Koyu" switches
  the preference and the rendered palette.
- `the_selected_chip_animates_towards_its_target` — the selected rail chip fades to
  1.0 while unselected chips stay at 0.0.
- kittest note: animation-driven repaints mean `Harness::run` would exceed its
  4-step budget, so this suite builds harnesses with
  `Harness::builder().with_max_steps(600)` and uses `run_steps` where an animation
  must settle.


- `the_content_surface_is_actually_painted_light` — inspects `FullOutput.shapes` and
  asserts the content surface (≥500k px²) and sidebar (≥20k px²) are painted in the
  active palette's background/sidebar colours.
- `sidebar_rail_stays_narrow_while_content_uses_the_width` — the icon rail is ≤130 px
  wide at 1280 px and the content column starts after it.
- `key_screens_fit_320_390_and_1280_widths` — long Turkish copy wraps inside 320, 390
  and 1280 px windows without overflow.
- `quick_clean_confirmation_dialog_cancels_on_escape` and
  `app_confirmation_dialog_cancels_on_escape` — Escape cancels the confirmation
  dialogs; events are queued through `Harness::event` because kittest feeds its own
  `RawInput`.
- `interactive_controls_expose_accessible_names_on_every_screen` — walks the AccessKit
  tree of all eleven screens and asserts every Button/CheckBox/ComboBox/RadioButton/
  Slider/SpinButton/TextInput node exposes a name or value.
- Icon artwork (navigation, brand, appearance) is generated at development time with
  the `agy` CLI on `gemini-3.8-flash` (stroke-only SVG brief: 24×24 viewBox,
  `stroke="#ffffff"`, `stroke-width="2"`, round caps/joins, geometry inside 2..22).
  The SVG sources are committed and embedded; the app never loads artwork from the
  network or from disk at runtime.
- Superseded in this round: `navigation_icons_decode_to_white_rgba_assets` and
  `icon_set_loads_one_texture_per_destination` (PNG/texture based) were replaced by
  `every_icon_source_parses_into_stroke_geometry` and
  `icon_set_draws_distinct_vector_shapes_for_every_destination`, plus
  `strong_text_stays_dark_on_the_light_surface` →
  `strong_text_stays_readable_in_both_palettes` and
  `light_surface_survives_a_dark_system_theme` →
  `a_palette_is_written_into_both_theme_slots`.

## Native verification (macOS)

`./target/debug/maccare` was executed with the final build. The WindowServer listed the
MacCare window at 1060×792 (`CGWindowListCopyWindowInfo`), and window screenshots were
captured with `screencapture -x -o -l<window id>`:

- Light appearance (`appearance = "light"` in a scratch `HOME`): light content surface,
  dark readable headings and card titles, narrow icon rail (≈104 px including margins)
  with fully rendered vector icons, shortcut captions, the animated highlighted chip in
  the Overview row, and the amber spark badge on the "Güvenli işlem" card.
- Dark appearance (`appearance = "dark"`): dark surfaces with light ink, blue accent
  icons, the same layout and wording — no low-contrast text observed.
- Settings screen, dark: the "Görünüm" selector shows the monitor/sun/moon vector icons
  with "Koyu" selected, next to the labelled numeric preference rows. Captured with a
  temporary default destination (`Destination::Settings`) that was reverted afterwards,
  because only ⌘1…⌘9 are bound and the settings screen has no shortcut.
- Compact size: the app was started once with a temporary `with_inner_size([390, 700])`
  to capture the compact layout in both appearances (brand row, "Araçlar" menu,
  single-column content, "Görünüm" selector intact) and the size was reverted
  afterwards. AppleScript window resizing is unavailable in this environment
  (Accessibility permission), so the compact captures used the temporary size instead.
- The scratch `HOME` must be a real directory: `/tmp/...` is a symlink on macOS and
  `open_verified_home` intentionally rejects symlinked ancestors ("home ancestor is not
  a real directory"), which silently falls back to default preferences. Verification
  homes were therefore created under `target/verify-*` and removed afterwards.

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
  Settings numeric controls expose accessible names with min/max ranges. The "Görünüm"
  selector exposes `Görünüm: Sistem/Açık/Koyu` buttons, and the new motion toggle exposes
  `Hareketi azalt` as an accessible CheckBox.
- All 5 quick tool buttons on Overview expose explicit accessible names:
  `format!("{} aracını aç", tool.title())`.
- Manual VoiceOver/Accessibility Inspector passes were not possible from this terminal
  session and remain recommended before release; the sweep is a deterministic floor,
  not a full substitute.
- Reduced motion: Fully implemented via `preferences.reduce_motion` and togglable in
  Settings ("Hareketi azalt"). When enabled, `rig::layer_transform` returns static
  identity transforms (only progress updates smoothly), and the 33ms animation repaint
  loop in `app.rs` is deactivated, reverting to passive event-driven rendering.

## Warm-flat illustrated UI round additions

- `tests/illustration_contract.rs` (1): XML structural validation, strict element allowlist,
  top-level layer group ID constraints (`background`, `subject`, `actor`, `particles`, `sparkles`, `progress`),
  and <= 16KB file size cap across all 32 light and dark SVG assets.
- `tests/illustration_compile.rs` (5): usvg Tree parsing and Lyon fill/stroke tessellation into
  `CompiledLayer` meshes with bounding boxes, group opacity propagation, and `WHITE_UV` coordinates.
- `tests/illustration_rig.rs` (8): mathematical rigging transforms for particle drift, sparkle twinkling,
  actor sweeps/bobs, progress clamping (handling NaN and extremes), and static identity transforms under `reduce_motion`.
- `tests/charts.rs` (22): Lyon-tessellated data-driven vector charts: `storage_ring` (used, total, cleanable slices),
  `metric_gauge` (180-degree semicircular gauge arc with safe percentage formatting), `cleanable_bar` (segmented category
  breakdown), plus byte formatting and contrast border helpers.
- `tests/illustration_ui.rs` (2): process-wide cache and multi-scene/character drawing into egui rects without panics.
- Visual inspection via `screencapture` and `view_file`: verified Light Overview (cream `#FFF8EC` background, hero disk/broom
  illustration, color character badges), Dark Overview (deep navy `#1E2230`, high-contrast borders), Compact layout
  (390x700 responsive single-column wrap and scaled hero), Quick Clean idle scene (`SceneId::Empty` sleeping character),
  and Settings ("Hareketi azalt" toggle).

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

