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
- `Destination::icon()` uses only glyphs present in the bundled fonts
  (◎ 🗑 🗄 🗺 🗐 🖼 ▣ ⏶ 🖥 ⏱ ⚙); the visible selection marker is `⏺`; accessible names and
  hover text keep the full Turkish titles and shortcuts.
- The sidebar became an ~88 px icon rail (≈104 px including margins) with a fixed
  width, compact item spacing, a full-height background, and a scroll area so short
  windows keep every destination reachable.
- Confirmation dialogs cancel on Escape and request a repaint.

## RED / GREEN evidence

- `navigation_glyphs_render_with_the_bundled_fonts` was RED before the icon change
  with exactly the missing glyph list (⌂ ✦ ▤ ▧ ▦ ↗ ◉ ▥ and the marker) and is GREEN
  after.
- Mutation RED checks during the fix: removing the AccessKit settings labels,
  `AppsView::set_selected`'s confirmation reset, and the metrics `is_finite` guard each
  failed their focused tests before being restored.
- Paint-shape assertions were RED while the dark/oversized layout existed
  (879k px² "dark" area was traced to a transparent `#00000000` rect, then the real
  light-frame area and 58k px² sidebar were asserted and are GREEN).

## Commands

- `cargo test` — 123 passed (13 unit, 21 selected, 19 task4, 70 ui).
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `git diff --check`
  — pass.
- `cargo run` — window listed at 1060×792 by the WindowServer; captures at default and
  compact sizes show the light surface, the icon rail, and readable Turkish copy. No
  scan, move, or uninstall was executed.

## Limitations

- Manual VoiceOver/Accessibility Inspector passes were not possible from the terminal
  session; the AccessKit sweep is the automated floor.
- Reduced motion is unsupported because egui 0.36 exposes no such API.
- Icon artwork is glyph-based; a bespoke icon set remains a future improvement.
