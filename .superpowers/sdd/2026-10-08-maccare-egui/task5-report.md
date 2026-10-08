# Task 5 implementation report

## Goal

Fix the black native content surface, narrow the sidebar toward the reference icon
rail, complete accessibility/responsive checks, and document runtime, safety, and
licensing.

## Root causes found

1. **Near-black content surface.** egui 0.36 defaults `ThemePreference` to `System`
   and `Context::set_visuals` only themes the *active* style slot. When macOS reported
   a dark system theme, the app fell back to egui's default dark style while MacCare's
   own text colors stayed dark, and eframe's default `clear_color` is an opaque
   near-black `(12, 12, 12, 180)`. The window could therefore show a black surface
   with unreadable text.
2. **Row-laid-out content.** `ScrollArea` inherits the layout of its parent, so the
   non-compact `horizontal_top(|ui| { sidebar; separator; ScrollArea })` made the whole
   content column a row: headings, cards and paragraphs were laid out side by side and
   overflowed the window.
3. **Invisible `strong()` text.** `Visuals::strong_text_color()` is
   `widgets.active.text_color()`; the previous theme set the active stroke to white,
   so headings and card titles rendered white on white cards.
4. **Tofu icons.** Most navigation glyphs (⌂ ✦ ▤ ▧ ▦ ↗ ◉ ▥ ✓) and the ⌘/✓ captions are
   absent from the bundled egui fonts, so the rail showed empty boxes.

## Fixes

- `theme::configure` pins `Theme::Light`, writes the same light `Visuals` into both
  theme slots, keeps widget strokes dark, and exposes `clear_color()`; `MacCareApp`
  overrides `eframe::App::clear_color`, re-applies the theme each frame, and wraps the
  window content in an explicit `BACKGROUND` frame.
- The non-compact content column now wraps its `ScrollArea` content in `ui.vertical`
  and uses `auto_shrink([false, false])`.
- `Destination::icon()` was replaced by the embedded icon set (`icons::asset_bytes`):
  see the icon-set follow-up round below.
- The sidebar became an ~88 px icon rail (≈104 px including margins) with a fixed
  width, compact item spacing, a full-height background, and a scroll area so short
  windows keep every destination reachable.
- Confirmation dialogs cancel on Escape and request a repaint.

## RED / GREEN evidence

- `navigation_icons_decode_to_white_rgba_assets` was RED first: the placeholder assets
  were not the committed 96 px white-stroke set, and the test fails on wrong dimensions,
  non-white pixels, or a blank icon.
- `icon_set_loads_one_texture_per_destination` covers the texture upload path; the
  former `navigation_glyphs_render_with_the_bundled_fonts` test was removed with the
  glyph implementation it guarded.
- Mutation RED checks during the fix: removing the AccessKit settings labels,
  `AppsView::set_selected`'s confirmation reset, and the metrics `is_finite` guard each
  failed their focused tests before being restored.
- Paint-shape assertions were RED while the dark/oversized layout existed
  (879k px² "dark" area was traced to a transparent `#00000000` rect, then the real
  light-frame area and 58k px² sidebar were asserted and are GREEN).

## Icon-set follow-up round

The font-glyph rail was replaced with a bespoke monochrome icon set:

- Artwork: 11 destination icons plus a shield/sparkle brand mark, generated at
  development time with the `agy` CLI on `gemini-3.8-flash` from a stroke-only brief
  (24×24 viewBox, `stroke="#ffffff"`, `stroke-width="2"`, round caps/joins, geometry
  inside 2..22, only `path`/`circle`/`ellipse`/`rect`/`line` elements). Browser, broom
  and rocket were regenerated once after a review sheet showed they read poorly at 18 px.
- Build: `tools/build-icons.sh` rasterizes `assets/icons/svg/*.svg` to 96 px PNGs with
  `tools/svgtopng.swift` (macOS AppKit); both SVG sources and PNGs are committed.
- Runtime: `src/icons.rs` embeds the PNGs with `include_bytes!`, loads one texture per
  destination plus the brand mark into the egui context on first frame, and paints them
  tinted (default ink, or white on the selected blue chip), so there is no runtime file
  or network dependency.
- UI: rail items are custom-painted 34×26 chips with an 18 px icon, hover highlight
  (`theme::CHIP_HOVER`), the existing AccessKit button label/selected state, and the
  shortcut caption; the brand mark appears in the rail header, the compact header and
  the Overview heading, and Overview cards use the tool icon tinted `theme::BLUE`.

## Commands

- `cargo test` — 124 passed (13 unit, 21 selected, 19 task4, 71 ui).
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `git diff --check`
  — pass.
- `cargo run` — window listed at 1060×792 by the WindowServer; captures at default and
  compact sizes show the light surface, the icon rail with the bespoke icon set, the
  brand mark, and readable Turkish copy. No scan, move, or uninstall was executed.

## Limitations

- Manual VoiceOver/Accessibility Inspector passes were not possible from the terminal
  session; the AccessKit sweep is the automated floor.
- Reduced motion is unsupported because egui 0.36 exposes no such API.
- The icon set is monochrome by design; a future dark theme needs a palette pass rather
  than new artwork, and per-tool artwork is limited to one glyph each.
