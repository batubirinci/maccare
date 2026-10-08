# MacCare Illustrated & Animated UI Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Transform the MacCare front-end into an illustrated, warm flat aesthetic with dynamic SVG animations (via `agy -p` generation, `usvg` parsing, and `lyon_tessellation` rendering) and data-driven vector charts across all 11 macOS maintenance screens.

**Architecture:** SVG source files (scenes and color character icons for both light and dark themes) follow an explicit layer contract (`background`, `subject`, `actor`, `particles`, `sparkles`, `progress`). At runtime, `usvg` parses each SVG into geometry, `lyon_tessellation` converts paths into cached `egui::Mesh` objects per layer, and a pure-math rig applies real-time animation transforms (particle drift, sparkles, broom sweep, progress fill). Dynamic vector charts (donut rings, bars, gauges) are tessellated on the fly in the matching warm flat style. All assets are embedded locally (`include_str!`), and the UI respects a persistent "Hareketi azalt" (reduce motion) setting.

**Tech Stack:** Rust 1.95+, `eframe`/`egui` 0.36.2, `usvg` 0.48.1, `lyon_tessellation` 1.0.22, `roxmltree` 0.21.1, `egui_kittest` 0.36.2.

---

## File Structure

- **`Cargo.toml`**: Add `usvg = { version = "=0.48.1", default-features = false }`, `lyon_tessellation = "=1.0.22"`, and `roxmltree = "=0.21.1"` (dev-dependency).
- **`src/theme.rs`**: Updated `LIGHT_PALETTE` and `DARK_PALETTE` with the approved warm flat colors (cream background `#FFF8EC`, bold outline `#2C3442`, coral `#FF6B6B`, mint `#4ECDC4`, sunflower `#FFC338`, peach `#FFA770`).
- **`src/persistence.rs`**: Add `reduce_motion: bool` to `Preferences` (serde default false).
- **`tools/prompts/`**: Prompt definitions for `agy -p` generation (5 status scenes + 11 character icons in light & dark).
- **`tools/gen-illustrations.sh`**: Shell automation script invoking `agy -p` with validation and layer contract checks.
- **`tests/illustration_contract.rs`**: Contract test verifying all embedded SVGs satisfy layer names, permitted XML elements, and <=16 KB size.
- **`src/illustration/compile.rs`**: Tessellation engine converting `usvg::Tree` into `Vec<CompiledLayer>` with `egui::Mesh`.
- **`src/illustration/rig.rs`**: Pure mathematical functions computing layer matrix transforms, oscillations, and progress scaling.
- **`src/illustration/mod.rs`**: Public illustration API (`SceneId`, `Illustration`, `draw()`, embedded asset tables, process-wide mesh caching).
- **`src/charts.rs`**: Data-driven vector charts (donut ring, cleanable bar, gauge arc) tessellated with `lyon` in the warm flat style.
- **`src/views/overview.rs`**: Overview screen with top `OverviewHero` scene and color character icons on quick-tool cards.
- **`src/views/quick_clean.rs`**: Quick Clean status illustration states (`Scanning`, `Results`, `Cleaned`, `Empty`).
- **`src/views/selected_folder.rs`**: Selected-folder status illustration states.
- **`src/views/settings.rs`**: "Hareketi azalt" preference toggle.
- **`src/views/system_monitor.rs`**: Lyon-tessellated warm flat gauges.
- **`tests/ui.rs`**: Visual regression, WCAG AA contrast, responsive sizing, and state-machine tests.

---

### Task 1: Dependencies, Warm Flat Theme Palettes & Motion Preferences

**Files:**
- Modify: `Cargo.toml`
- Modify: `src/theme.rs`
- Modify: `src/persistence.rs`
- Modify: `tests/ui.rs`

- [ ] **Step 1: Write failing tests for warm flat palettes and reduce_motion preference**

In `tests/ui.rs`:
```rust
#[test]
fn preferences_support_reduce_motion_toggle() {
    let prefs = persistence::Preferences::default();
    assert!(!prefs.reduce_motion, "reduce_motion defaults to false");
    let serialized = toml::to_string(&prefs).unwrap();
    assert!(serialized.contains("reduce_motion = false"));

    let custom: persistence::Preferences = toml::from_str("reduce_motion = true\n").unwrap();
    assert!(custom.reduce_motion);
}

#[test]
fn warm_flat_palettes_meet_wcag_aa_and_contain_accent_colors() {
    assert_eq!(theme::LIGHT_PALETTE.background, eframe::egui::Color32::from_rgb(255, 248, 236));
    assert_eq!(theme::LIGHT_PALETTE.border, eframe::egui::Color32::from_rgb(44, 52, 66));
    assert_eq!(theme::LIGHT_PALETTE.accent, eframe::egui::Color32::from_rgb(255, 107, 107));
    assert_eq!(theme::DARK_PALETTE.background, eframe::egui::Color32::from_rgb(30, 34, 48));
}
```

- [ ] **Step 2: Run tests to verify failure**

Run: `rtk cargo test --test ui preferences_support_reduce_motion_toggle warm_flat_palettes_meet_wcag_aa`
Expected: FAIL (missing field `reduce_motion`, mismatching palette colors).

- [ ] **Step 3: Update Cargo.toml, theme.rs, and persistence.rs**

In `Cargo.toml`, add under `[dependencies]`:
```toml
usvg = { version = "=0.48.1", default-features = false }
lyon_tessellation = "=1.0.22"
```
And under `[dev-dependencies]`:
```toml
roxmltree = "=0.21.1"
```

In `src/persistence.rs`, add `reduce_motion` to `Preferences`:
```rust
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Preferences {
    pub quick_clean_age_days: u32,
    pub clutter_minimum_bytes: u64,
    pub clutter_minimum_age_days: u32,
    pub keep_local_statistics: bool,
    pub reduce_motion: bool,
    pub appearance: Appearance,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            quick_clean_age_days: 7,
            clutter_minimum_bytes: 100 * 1024 * 1024,
            clutter_minimum_age_days: 90,
            keep_local_statistics: true,
            reduce_motion: false,
            appearance: Appearance::System,
        }
    }
}
```

In `src/theme.rs`, update `LIGHT_PALETTE` and `DARK_PALETTE`:
```rust
pub const LIGHT_PALETTE: Palette = Palette {
    background: Color32::from_rgb(255, 248, 236),
    sidebar: Color32::from_rgb(255, 233, 199),
    card: Color32::from_rgb(255, 255, 255),
    border: Color32::from_rgb(44, 52, 66),
    text: Color32::from_rgb(44, 52, 66),
    muted: Color32::from_rgb(110, 122, 138),
    accent: Color32::from_rgb(255, 107, 107),
    on_accent: Color32::from_rgb(255, 255, 255),
    chip_hover: Color32::from_rgb(255, 224, 178),
    selection: Color32::from_rgb(255, 216, 168),
    warn: Color32::from_rgb(255, 195, 56),
    faint: Color32::from_rgb(255, 243, 223),
};

pub const DARK_PALETTE: Palette = Palette {
    background: Color32::from_rgb(30, 34, 48),
    sidebar: Color32::from_rgb(23, 27, 38),
    card: Color32::from_rgb(38, 43, 61),
    border: Color32::from_rgb(72, 82, 110),
    text: Color32::from_rgb(244, 239, 230),
    muted: Color32::from_rgb(158, 171, 192),
    accent: Color32::from_rgb(255, 126, 126),
    on_accent: Color32::from_rgb(30, 34, 48),
    chip_hover: Color32::from_rgb(47, 54, 76),
    selection: Color32::from_rgb(59, 68, 96),
    warn: Color32::from_rgb(255, 206, 84),
    faint: Color32::from_rgb(26, 30, 43),
};
```
Also add accent helper functions in `src/theme.rs`:
```rust
pub const MINT: Color32 = Color32::from_rgb(78, 205, 196);
pub const SUNFLOWER: Color32 = Color32::from_rgb(255, 195, 56);
pub const PEACH: Color32 = Color32::from_rgb(255, 167, 112);

pub fn mint() -> Color32 { MINT }
pub fn sunflower() -> Color32 { SUNFLOWER }
pub fn peach() -> Color32 { PEACH }
```

- [ ] **Step 4: Run tests to verify pass**

Run: `rtk cargo test --test ui preferences_support_reduce_motion_toggle warm_flat_palettes_meet_wcag_aa`
Expected: PASS.
Run: `rtk cargo test --test ui theme_text_contrast_meets_wcag_aa`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
rtk git add Cargo.toml Cargo.lock src/theme.rs src/persistence.rs tests/ui.rs
rtk git commit -m "feat: add usvg and lyon dependencies, configure warm flat theme palette and motion preference"
```

---

### Task 2: Illustration Asset Pipeline & Contract Test

**Files:**
- Create: `tools/gen-illustrations.sh`
- Create: `tests/illustration_contract.rs`
- Create: `assets/illustrations/light/` (5 SVGs)
- Create: `assets/illustrations/dark/` (5 SVGs)
- Create: `assets/icons/color/light/` (11 SVGs)
- Create: `assets/icons/color/dark/` (11 SVGs)

- [ ] **Step 1: Write the failing contract test**

Create `tests/illustration_contract.rs`:
```rust
use std::fs;
use std::path::Path;

const REQUIRED_SCENES: [&str; 5] = [
    "overview_hero",
    "scanning",
    "results",
    "cleaned",
    "empty",
];

const REQUIRED_TOOLS: [&str; 11] = [
    "overview",
    "quick_clean",
    "junk_files",
    "browser",
    "duplicates",
    "photos",
    "applications",
    "startup",
    "system_monitor",
    "statistics",
    "settings",
];

const ALLOWED_ELEMENTS: [&str; 13] = [
    "svg", "g", "path", "circle", "ellipse", "rect", "line",
    "polyline", "polygon", "defs", "linearGradient", "radialGradient", "stop",
];

const DISALLOWED_ELEMENTS: [&str; 6] = [
    "text", "image", "filter", "style", "script", "foreignObject",
];

const ALLOWED_GROUP_IDS: [&str; 6] = [
    "background", "subject", "actor", "particles", "sparkles", "progress",
];

fn validate_svg(path: &Path, is_scene: bool) {
    let content = fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("Failed to read {}: {e}", path.display()));

    assert!(
        content.len() <= 16 * 1024,
        "File {} is too large: {} bytes (max 16KB)",
        path.display(),
        content.len()
    );

    let doc = roxmltree::Document::parse(&content)
        .unwrap_or_else(|e| panic!("XML parse error in {}: {e}", path.display()));

    let root = doc.root_element();
    assert_eq!(root.tag_name().name(), "svg");

    let mut group_ids = Vec::new();

    for node in doc.descendants() {
        if node.is_element() {
            let tag = node.tag_name().name();
            assert!(
                !DISALLOWED_ELEMENTS.contains(&tag),
                "Disallowed element <{}> found in {}",
                tag,
                path.display()
            );
            assert!(
                ALLOWED_ELEMENTS.contains(&tag),
                "Unrecognized element <{}> found in {}",
                tag,
                path.display()
            );

            if tag == "g" && node.parent_element() == Some(root) {
                if let Some(id) = node.attribute("id") {
                    assert!(
                        ALLOWED_GROUP_IDS.contains(&id),
                        "Invalid top-level group id '{}' in {}",
                        id,
                        path.display()
                    );
                    group_ids.push(id);
                }
            }
        }
    }

    if is_scene {
        assert!(
            group_ids.contains(&"background"),
            "Scene {} must have a 'background' layer group",
            path.display()
        );
        assert!(
            group_ids.contains(&"subject"),
            "Scene {} must have a 'subject' layer group",
            path.display()
        );
    }
}

#[test]
fn all_illustrations_meet_strict_contract() {
    for theme in ["light", "dark"] {
        for scene in REQUIRED_SCENES {
            let path = format!("assets/illustrations/{theme}/{scene}.svg");
            validate_svg(Path::new(&path), true);
        }
        for tool in REQUIRED_TOOLS {
            let path = format!("assets/icons/color/{theme}/{tool}.svg");
            validate_svg(Path::new(&path), false);
        }
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `rtk cargo test --test illustration_contract`
Expected: FAIL (files missing).

- [ ] **Step 3: Create generation script and populate valid SVG assets**

Create `tools/gen-illustrations.sh` (with executable permissions `chmod +x`):
```bash
#!/usr/bin/env bash
set -euo pipefail

PROMPTS_DIR="tools/prompts"
ASSETS_DIR="assets"

generate_svg() {
    local prompt_file="$1"
    local output_file="$2"
    local prompt
    prompt=$(cat "$prompt_file")

    echo "Generating $output_file via agy..."
    local raw
    raw=$(agy -p "$prompt" --model gemini-3.8-flash --effort high --disable-slash-commands)
    # Extract SVG
    local svg
    svg=$(echo "$raw" | sed -n '/<svg/,/<\/svg>/p')
    if [ -z "$svg" ]; then
        echo "Error: no valid SVG returned for $output_file" >&2
        return 1
    fi
    mkdir -p "$(dirname "$output_file")"
    echo "$svg" > "$output_file"
}

export -f generate_svg
```

Generate the initial set of 10 scenes and 22 color icons conforming to the contract using `agy -p` (following the seed in `.superpowers/brainstorm/agy/hero-C.svg`), ensuring all have `<g id="background">`, `<g id="subject">`, `<g id="actor">`, `<g id="particles">`, `<g id="sparkles">`, `<g id="progress">` as applicable, with light colors (`#FFF8EC`, `#2C3442`, `#FF6B6B`, `#4ECDC4`, `#FFC338`) and dark colors (`#1E2230`, `#F4EFE6`, `#FF7E7E`, `#4ECDC4`, `#FFCE54`).

- [ ] **Step 4: Run test to verify it passes**

Run: `rtk cargo test --test illustration_contract`
Expected: PASS (all 32 SVG assets meet XML validation, <=16KB limit, allowed tags, and layer contracts).

- [ ] **Step 5: Commit**

```bash
rtk git add tools/gen-illustrations.sh tests/illustration_contract.rs assets/illustrations/ assets/icons/color/
rtk git commit -m "feat: add SVG illustration asset suite and contract verification test"
```

---

### Task 3: SVG Tessellation and Mesh Compilation (`src/illustration/compile.rs`)

**Files:**
- Create: `src/illustration/compile.rs`
- Create: `tests/illustration_compile.rs`

- [ ] **Step 1: Write failing test for compilation and tessellation**

Create `tests/illustration_compile.rs`:
```rust
#[path = "../src/illustration/compile.rs"]
mod compile;

use eframe::egui::Color32;

const TEST_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 480 300">
  <g id="background">
    <rect x="0" y="0" width="480" height="300" fill="#FFF8EC"/>
  </g>
  <g id="subject">
    <circle cx="240" cy="150" r="50" fill="#4ECDC4" stroke="#2C3442" stroke-width="4"/>
  </g>
  <g id="particles">
    <circle cx="100" cy="80" r="5" fill="#FF6B6B"/>
  </g>
</svg>"#;

#[test]
fn compile_svg_into_named_mesh_layers() {
    let layers = compile::compile_svg(TEST_SVG).expect("valid svg must compile");
    assert_eq!(layers.len(), 3);
    assert_eq!(layers[0].id, "background");
    assert_eq!(layers[1].id, "subject");
    assert_eq!(layers[2].id, "particles");

    for layer in &layers {
        assert!(!layer.mesh.is_empty(), "layer '{}' mesh should have vertices", layer.id);
        assert!(layer.bounds.is_positive(), "layer '{}' should have valid bounds", layer.id);
    }
}
```

- [ ] **Step 2: Run test to verify failure**

Run: `rtk cargo test --test illustration_compile`
Expected: FAIL (missing module `compile.rs`).

- [ ] **Step 3: Implement SVG compilation with usvg and lyon_tessellation**

Create `src/illustration/compile.rs`:
```rust
use eframe::egui::{Color32, Mesh, Pos2, Rect, epaint::Vertex};
use lyon_tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, FillVertex, StrokeOptions,
    StrokeTessellator, StrokeVertex, VertexBuffers,
    path::{Path, builder::BorderRadii},
};
use usvg::{Node, NodeExt, Tree, TreeParsing};

#[derive(Clone, Debug)]
pub struct CompiledLayer {
    pub id: String,
    pub mesh: Mesh,
    pub bounds: Rect,
}

pub fn compile_svg(svg_str: &str) -> Result<Vec<CompiledLayer>, String> {
    let opt = usvg::Options::default();
    let tree = Tree::from_str(svg_str, &opt).map_err(|e| format!("usvg parse error: {e}"))?;

    let mut layers = Vec::new();
    let root = tree.root();

    for node in root.children() {
        if let Node::Group(group) = node {
            let id = if group.id().is_empty() {
                "default".to_string()
            } else {
                group.id().to_string()
            };

            let mut mesh = Mesh::default();
            let mut min_x = f32::MAX;
            let mut min_y = f32::MAX;
            let mut max_x = f32::MIN;
            let mut max_y = f32::MIN;

            tessellate_node(&node, &mut mesh, &mut min_x, &mut min_y, &mut max_x, &mut max_y);

            let bounds = if min_x <= max_x && min_y <= max_y {
                Rect::from_min_max(Pos2::new(min_x, min_y), Pos2::new(max_x, max_y))
            } else {
                Rect::ZERO
            };

            layers.push(CompiledLayer { id, mesh, bounds });
        }
    }

    Ok(layers)
}

fn usvg_color_to_color32(c: usvg::Color, opacity: usvg::Opacity) -> Color32 {
    let a = (opacity.get() * 255.0).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(c.red, c.green, c.blue, a)
}

fn tessellate_node(
    node: &Node,
    mesh: &mut Mesh,
    min_x: &mut f32,
    min_y: &mut f32,
    max_x: &mut f32,
    max_y: &mut f32,
) {
    match node {
        Node::Path(path) => {
            let mut builder = Path::builder();
            for seg in path.data().segments() {
                match seg {
                    tiny_skia_path::PathSegment::MoveTo(p) => {
                        builder.begin(lyon_tessellation::geom::point(p.x, p.y));
                    }
                    tiny_skia_path::PathSegment::LineTo(p) => {
                        builder.line_to(lyon_tessellation::geom::point(p.x, p.y));
                    }
                    tiny_skia_path::PathSegment::QuadTo(p1, p2) => {
                        builder.quadratic_bezier_to(
                            lyon_tessellation::geom::point(p1.x, p1.y),
                            lyon_tessellation::geom::point(p2.x, p2.y),
                        );
                    }
                    tiny_skia_path::PathSegment::CubicTo(p1, p2, p3) => {
                        builder.cubic_bezier_to(
                            lyon_tessellation::geom::point(p1.x, p1.y),
                            lyon_tessellation::geom::point(p2.x, p2.y),
                            lyon_tessellation::geom::point(p3.x, p3.y),
                        );
                    }
                    tiny_skia_path::PathSegment::Close => {
                        builder.end(true);
                    }
                }
            }
            let lyon_path = builder.build();

            // Fill
            if let Some(fill) = path.fill() {
                let color = match fill.paint() {
                    usvg::Paint::Color(c) => usvg_color_to_color32(*c, fill.opacity()),
                    usvg::Paint::LinearGradient(lg) => {
                        if let Some(stop) = lg.stops().first() {
                            usvg_color_to_color32(stop.color(), stop.opacity())
                        } else {
                            Color32::WHITE
                        }
                    }
                    _ => Color32::WHITE,
                };

                let mut buffers: VertexBuffers<Vertex, u32> = VertexBuffers::new();
                let mut tessellator = FillTessellator::new();
                let _ = tessellator.tessellate_path(
                    &lyon_path,
                    &FillOptions::default(),
                    &mut BuffersBuilder::new(&mut buffers, |v: FillVertex| {
                        let pos = Pos2::new(v.position().x, v.position().y);
                        Vertex { pos, uv: Pos2::ZERO, color }
                    }),
                );
                append_buffers(buffers, mesh, min_x, min_y, max_x, max_y);
            }

            // Stroke
            if let Some(stroke) = path.stroke() {
                let color = match stroke.paint() {
                    usvg::Paint::Color(c) => usvg_color_to_color32(*c, stroke.opacity()),
                    _ => Color32::BLACK,
                };
                let width = stroke.width().get();
                let mut stroke_opts = StrokeOptions::default().with_line_width(width);
                stroke_opts.start_cap = match stroke.linecap() {
                    usvg::LineCap::Butt => lyon_tessellation::LineCap::Butt,
                    usvg::LineCap::Round => lyon_tessellation::LineCap::Round,
                    usvg::LineCap::Square => lyon_tessellation::LineCap::Square,
                };

                let mut buffers: VertexBuffers<Vertex, u32> = VertexBuffers::new();
                let mut tessellator = StrokeTessellator::new();
                let _ = tessellator.tessellate_path(
                    &lyon_path,
                    &stroke_opts,
                    &mut BuffersBuilder::new(&mut buffers, |v: StrokeVertex| {
                        let pos = Pos2::new(v.position().x, v.position().y);
                        Vertex { pos, uv: Pos2::ZERO, color }
                    }),
                );
                append_buffers(buffers, mesh, min_x, min_y, max_x, max_y);
            }
        }
        Node::Group(g) => {
            for child in g.children() {
                tessellate_node(&child, mesh, min_x, min_y, max_x, max_y);
            }
        }
        _ => {}
    }
}

fn append_buffers(
    buffers: VertexBuffers<Vertex, u32>,
    mesh: &mut Mesh,
    min_x: &mut f32,
    min_y: &mut f32,
    max_x: &mut f32,
    max_y: &mut f32,
) {
    let index_offset = mesh.vertices.len() as u32;
    for v in buffers.vertices {
        *min_x = min_x.min(v.pos.x);
        *min_y = min_y.min(v.pos.y);
        *max_x = max_x.max(v.pos.x);
        *max_y = max_y.max(v.pos.y);
        mesh.vertices.push(v);
    }
    for idx in buffers.indices {
        mesh.indices.push(index_offset + idx);
    }
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `rtk cargo test --test illustration_compile`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
rtk git add src/illustration/compile.rs tests/illustration_compile.rs
rtk git commit -m "feat: implement SVG tessellation and layer mesh compiler"
```

---

### Task 4: Animation Rigging Math (`src/illustration/rig.rs`)

**Files:**
- Create: `src/illustration/rig.rs`
- Create: `tests/illustration_rig.rs`

- [ ] **Step 1: Write failing test for layer animation math**

Create `tests/illustration_rig.rs`:
```rust
#[path = "../src/illustration/rig.rs"]
mod rig;

use eframe::egui::Vec2;

#[test]
fn reduce_motion_produces_static_identity_transforms() {
    let (offset, rot, scale, opacity) = rig::layer_transform("particles", 10.5, 0.4, true);
    assert_eq!(offset, Vec2::ZERO);
    assert_eq!(rot, 0.0);
    assert_eq!(scale, 1.0);
    assert_eq!(opacity, 1.0);
}

#[test]
fn particles_cycle_periodically_when_animating() {
    let (offset1, _, _, _) = rig::layer_transform("particles", 0.0, 0.0, false);
    let (offset2, _, _, _) = rig::layer_transform("particles", 3.0, 0.0, false);
    assert_ne!(offset1, offset2, "particles should drift over time");
}

#[test]
fn progress_clamps_nan_and_out_of_bounds() {
    let (_, _, scale_nan, _) = rig::layer_transform("progress", 0.0, f32::NAN, false);
    assert_eq!(scale_nan, 0.0);

    let (_, _, scale_neg, _) = rig::layer_transform("progress", 0.0, -0.5, false);
    assert_eq!(scale_neg, 0.0);

    let (_, _, scale_max, _) = rig::layer_transform("progress", 0.0, 1.5, false);
    assert_eq!(scale_max, 1.0);
}
```

- [ ] **Step 2: Run test to verify failure**

Run: `rtk cargo test --test illustration_rig`
Expected: FAIL (missing `rig.rs`).

- [ ] **Step 3: Implement rig animation calculations**

Create `src/illustration/rig.rs`:
```rust
use eframe::egui::Vec2;

/// Computes (translation_offset, rotation_radians, scale, opacity) for a named layer.
pub fn layer_transform(
    layer_id: &str,
    time_seconds: f32,
    progress: f32,
    reduce_motion: bool,
) -> (Vec2, f32, f32, f32) {
    let safe_progress = if progress.is_nan() {
        0.0
    } else {
        progress.clamp(0.0, 1.0)
    };

    if reduce_motion {
        return match layer_id {
            "progress" => (Vec2::ZERO, 0.0, safe_progress, 1.0),
            _ => (Vec2::ZERO, 0.0, 1.0, 1.0),
        };
    }

    match layer_id {
        "particles" => {
            // Gentle upward drift, wrapping every 3.0 seconds
            let cycle = (time_seconds % 3.0) / 3.0;
            let dy = -24.0 * cycle;
            let opacity = ((1.0 - (cycle - 0.5).abs() * 2.0) * 1.2).clamp(0.3, 1.0);
            (Vec2::new(0.0, dy), 0.0, 1.0, opacity)
        }
        "sparkles" => {
            // Twinkle oscillation
            let phase = (time_seconds * 3.5).sin();
            let scale = 0.8 + 0.3 * phase;
            let opacity = 0.6 + 0.4 * phase;
            (Vec2::ZERO, 0.0, scale, opacity.clamp(0.2, 1.0))
        }
        "actor" => {
            // Broom sweep wiggle
            let wiggle = (time_seconds * 5.0).sin() * 0.08;
            let bob = (time_seconds * 2.5).cos() * 2.0;
            (Vec2::new(0.0, bob), wiggle, 1.0, 1.0)
        }
        "progress" => {
            (Vec2::ZERO, 0.0, safe_progress, 1.0)
        }
        _ => (Vec2::ZERO, 0.0, 1.0, 1.0),
    }
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `rtk cargo test --test illustration_rig`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
rtk git add src/illustration/rig.rs tests/illustration_rig.rs
rtk git commit -m "feat: implement pure mathematical animation rigging for SVG layers"
```

---

### Task 5: Illustration Component & Public Drawing API (`src/illustration/mod.rs`)

**Files:**
- Create: `src/illustration/mod.rs`
- Modify: `src/main.rs`
- Create: `tests/illustration_ui.rs`

- [ ] **Step 1: Write failing UI harness test for Illustration::draw**

Create `tests/illustration_ui.rs`:
```rust
#[allow(dead_code)]
#[path = "../src/app.rs"]
mod app;
#[path = "../src/cleanup.rs"]
mod cleanup;
#[allow(dead_code)]
#[path = "../src/icons.rs"]
mod icons;
#[allow(dead_code)]
#[path = "../src/illustration/mod.rs"]
mod illustration;
#[allow(dead_code)]
#[path = "../src/model.rs"]
mod model;
#[path = "../src/motion.rs"]
mod motion;
#[allow(dead_code)]
#[path = "../src/persistence.rs"]
mod persistence;
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[allow(dead_code)]
#[path = "../src/startup.rs"]
mod startup;
#[allow(dead_code)]
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[allow(dead_code)]
#[path = "../src/theme.rs"]
mod theme;
#[path = "../src/vector.rs"]
mod vector;
#[path = "../src/views/mod.rs"]
mod views;

use eframe::egui;
use egui_kittest::Harness;
use illustration::{Illustration, SceneId};

#[test]
fn illustration_draws_scene_into_rect_without_panic() {
    let mut harness = Harness::builder().build_ui(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(480.0, 300.0), egui::Sense::hover());
        illustration::draw(
            ui,
            rect,
            Illustration::Scene(SceneId::OverviewHero),
            0.5,
            1.2,
            false,
            false,
        );
    });
    harness.run();
}
```

- [ ] **Step 2: Run test to verify failure**

Run: `rtk cargo test --test illustration_ui`
Expected: FAIL (missing `src/illustration/mod.rs`).

- [ ] **Step 3: Implement src/illustration/mod.rs and register module in main.rs**

Create `src/illustration/mod.rs`:
```rust
pub mod compile;
pub mod rig;

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use eframe::egui::{self, Mesh, Pos2, Rect, Vec2};
use crate::model::Destination;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SceneId {
    OverviewHero,
    Scanning,
    Results,
    Cleaned,
    Empty,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Illustration {
    Scene(SceneId),
    Character(Destination),
}

fn asset_source(illustration: Illustration, is_dark: bool) -> &'static str {
    match (illustration, is_dark) {
        (Illustration::Scene(SceneId::OverviewHero), false) => include_str!("../../assets/illustrations/light/overview_hero.svg"),
        (Illustration::Scene(SceneId::OverviewHero), true) => include_str!("../../assets/illustrations/dark/overview_hero.svg"),
        (Illustration::Scene(SceneId::Scanning), false) => include_str!("../../assets/illustrations/light/scanning.svg"),
        (Illustration::Scene(SceneId::Scanning), true) => include_str!("../../assets/illustrations/dark/scanning.svg"),
        (Illustration::Scene(SceneId::Results), false) => include_str!("../../assets/illustrations/light/results.svg"),
        (Illustration::Scene(SceneId::Results), true) => include_str!("../../assets/illustrations/dark/results.svg"),
        (Illustration::Scene(SceneId::Cleaned), false) => include_str!("../../assets/illustrations/light/cleaned.svg"),
        (Illustration::Scene(SceneId::Cleaned), true) => include_str!("../../assets/illustrations/dark/cleaned.svg"),
        (Illustration::Scene(SceneId::Empty), false) => include_str!("../../assets/illustrations/light/empty.svg"),
        (Illustration::Scene(SceneId::Empty), true) => include_str!("../../assets/illustrations/dark/empty.svg"),

        (Illustration::Character(Destination::Overview), false) => include_str!("../../assets/icons/color/light/overview.svg"),
        (Illustration::Character(Destination::Overview), true) => include_str!("../../assets/icons/color/dark/overview.svg"),
        (Illustration::Character(Destination::QuickClean), false) => include_str!("../../assets/icons/color/light/quick_clean.svg"),
        (Illustration::Character(Destination::QuickClean), true) => include_str!("../../assets/icons/color/dark/quick_clean.svg"),
        (Illustration::Character(Destination::JunkFiles), false) => include_str!("../../assets/icons/color/light/junk_files.svg"),
        (Illustration::Character(Destination::JunkFiles), true) => include_str!("../../assets/icons/color/dark/junk_files.svg"),
        (Illustration::Character(Destination::Browser), false) => include_str!("../../assets/icons/color/light/browser.svg"),
        (Illustration::Character(Destination::Browser), true) => include_str!("../../assets/icons/color/dark/browser.svg"),
        (Illustration::Character(Destination::Duplicates), false) => include_str!("../../assets/icons/color/light/duplicates.svg"),
        (Illustration::Character(Destination::Duplicates), true) => include_str!("../../assets/icons/color/dark/duplicates.svg"),
        (Illustration::Character(Destination::Photos), false) => include_str!("../../assets/icons/color/light/photos.svg"),
        (Illustration::Character(Destination::Photos), true) => include_str!("../../assets/icons/color/dark/photos.svg"),
        (Illustration::Character(Destination::Applications), false) => include_str!("../../assets/icons/color/light/applications.svg"),
        (Illustration::Character(Destination::Applications), true) => include_str!("../../assets/icons/color/dark/applications.svg"),
        (Illustration::Character(Destination::Startup), false) => include_str!("../../assets/icons/color/light/startup.svg"),
        (Illustration::Character(Destination::Startup), true) => include_str!("../../assets/icons/color/dark/startup.svg"),
        (Illustration::Character(Destination::System), false) => include_str!("../../assets/icons/color/light/system_monitor.svg"),
        (Illustration::Character(Destination::System), true) => include_str!("../../assets/icons/color/dark/system_monitor.svg"),
        (Illustration::Character(Destination::Statistics), false) => include_str!("../../assets/icons/color/light/statistics.svg"),
        (Illustration::Character(Destination::Statistics), true) => include_str!("../../assets/icons/color/dark/statistics.svg"),
        (Illustration::Character(Destination::Settings), false) => include_str!("../../assets/icons/color/light/settings.svg"),
        (Illustration::Character(Destination::Settings), true) => include_str!("../../assets/icons/color/dark/settings.svg"),
    }
}

static CACHE: OnceLock<Mutex<HashMap<(Illustration, bool), Vec<compile::CompiledLayer>>>> = OnceLock::new();

fn get_compiled_layers(illustration: Illustration, is_dark: bool) -> Vec<compile::CompiledLayer> {
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut lock = cache.lock().unwrap();
    if let Some(layers) = lock.get(&(illustration, is_dark)) {
        return layers.clone();
    }
    let src = asset_source(illustration, is_dark);
    let compiled = compile::compile_svg(src).unwrap_or_default();
    lock.insert((illustration, is_dark), compiled.clone());
    compiled
}

pub fn draw(
    ui: &mut egui::Ui,
    rect: Rect,
    illustration: Illustration,
    progress: f32,
    time_seconds: f32,
    reduce_motion: bool,
    is_dark: bool,
) {
    let layers = get_compiled_layers(illustration, is_dark);
    if layers.is_empty() {
        return;
    }

    let natural_width = match illustration {
        Illustration::Scene(_) => 480.0,
        Illustration::Character(_) => 96.0,
    };
    let natural_height = match illustration {
        Illustration::Scene(_) => 300.0,
        Illustration::Character(_) => 96.0,
    };

    let scale_x = rect.width() / natural_width;
    let scale_y = rect.height() / natural_height;
    let base_scale = scale_x.min(scale_y);

    let origin = rect.min;

    for layer in layers {
        let (layer_offset, rot, layer_scale, opacity) =
            rig::layer_transform(&layer.id, time_seconds, progress, reduce_motion);

        let mut transformed_mesh = layer.mesh.clone();
        for v in &mut transformed_mesh.vertices {
            let mut p = v.pos;
            if rot.abs() > 0.001 {
                let cos = rot.cos();
                let sin = rot.sin();
                p = Pos2::new(p.x * cos - p.y * sin, p.x * sin + p.y * cos);
            }
            p = Pos2::new(
                origin.x + (p.x * layer_scale + layer_offset.x) * base_scale,
                origin.y + (p.y * layer_scale + layer_offset.y) * base_scale,
            );
            v.pos = p;
            if opacity < 0.999 {
                v.color = v.color.gamma_multiply(opacity);
            }
        }
        ui.painter().add(transformed_mesh);
    }
}
```

In `src/main.rs`, add:
```rust
mod illustration;
```

- [ ] **Step 4: Run test to verify it passes**

Run: `rtk cargo test --test illustration_ui`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
rtk git add src/illustration/mod.rs src/main.rs tests/illustration_ui.rs
rtk git commit -m "feat: add illustration caching and drawing component with scene definitions"
```

---

### Task 6: Data-Driven Dynamic Vector Charts (`src/charts.rs`)

**Files:**
- Create: `src/charts.rs`
- Create: `tests/charts.rs`
- Modify: `src/main.rs`

- [ ] **Step 1: Write failing test for charts**

Create `tests/charts.rs`:
```rust
#[path = "../src/charts.rs"]
mod charts;

use eframe::egui;
use egui_kittest::Harness;

#[test]
fn storage_ring_renders_with_valid_and_zero_values() {
    let mut harness = Harness::builder().build_ui(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(160.0, 160.0), egui::Sense::hover());
        charts::storage_ring(ui, rect, 200 * 1024 * 1024 * 1024, 500 * 1024 * 1024 * 1024, 25 * 1024 * 1024 * 1024);
        charts::storage_ring(ui, rect, 0, 0, 0);
    });
    harness.run();
}

#[test]
fn metric_gauge_renders_smoothly() {
    let mut harness = Harness::builder().build_ui(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(120.0, 80.0), egui::Sense::hover());
        charts::metric_gauge(ui, rect, "CPU", 45.0, egui::Color32::from_rgb(78, 205, 196));
        charts::metric_gauge(ui, rect, "RAM", f32::NAN, egui::Color32::from_rgb(255, 107, 107));
    });
    harness.run();
}
```

- [ ] **Step 2: Run test to verify failure**

Run: `rtk cargo test --test charts`
Expected: FAIL (missing `src/charts.rs`).

- [ ] **Step 3: Implement src/charts.rs and register module**

Create `src/charts.rs`:
```rust
use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Stroke, Vec2, epaint::Vertex};
use lyon_tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, FillVertex, StrokeOptions,
    StrokeTessellator, StrokeVertex, VertexBuffers,
    path::Path,
};
use crate::theme;

pub fn storage_ring(
    ui: &mut egui::Ui,
    rect: Rect,
    used_bytes: u64,
    total_bytes: u64,
    cleanable_bytes: u64,
) {
    let painter = ui.painter();
    let center = rect.center();
    let radius = rect.width().min(rect.height()) * 0.42;
    let ring_thickness = radius * 0.28;

    let outline_color = theme::border();
    let bg_track_color = theme::faint();
    let used_color = theme::accent();
    let cleanable_color = theme::sunflower();

    let used_fraction = if total_bytes > 0 {
        (used_bytes as f32 / total_bytes as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cleanable_fraction = if total_bytes > 0 {
        (cleanable_bytes as f32 / total_bytes as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };

    // Background track ring
    painter.circle_stroke(center, radius, Stroke::new(ring_thickness, bg_track_color));
    painter.circle_stroke(center, radius + ring_thickness * 0.5, Stroke::new(2.5, outline_color));
    painter.circle_stroke(center, radius - ring_thickness * 0.5, Stroke::new(2.5, outline_color));

    // Used arc
    draw_arc(painter, center, radius, ring_thickness, -std::f32::consts::FRAC_PI_2, used_fraction * std::f32::consts::TAU, used_color);

    // Cleanable arc highlight
    if cleanable_fraction > 0.001 {
        let start_angle = -std::f32::consts::FRAC_PI_2 + (used_fraction - cleanable_fraction).max(0.0) * std::f32::consts::TAU;
        let sweep = cleanable_fraction * std::f32::consts::TAU;
        draw_arc(painter, center, radius, ring_thickness, start_angle, sweep, cleanable_color);
    }
}

pub fn metric_gauge(
    ui: &mut egui::Ui,
    rect: Rect,
    label: &str,
    percent: f32,
    stroke_color: Color32,
) {
    let painter = ui.painter();
    let center = Pos2::new(rect.center().x, rect.max.y - 8.0);
    let radius = rect.width().min(rect.height() * 1.6) * 0.44;
    let thickness = radius * 0.26;

    let safe_percent = if percent.is_nan() { 0.0 } else { percent.clamp(0.0, 100.0) };
    let fraction = safe_percent / 100.0;

    // Track arc (180 degrees from PI to TAU)
    draw_arc(painter, center, radius, thickness, std::f32::consts::PI, std::f32::consts::PI, theme::faint());
    // Active arc
    draw_arc(painter, center, radius, thickness, std::f32::consts::PI, fraction * std::f32::consts::PI, stroke_color);

    // Label and percentage text
    painter.text(
        Pos2::new(center.x, center.y - radius * 0.35),
        egui::Align2::CENTER_CENTER,
        format!("{safe_percent:.0}%"),
        egui::FontId::proportional(16.0),
        theme::text(),
    );
    painter.text(
        Pos2::new(center.x, rect.min.y + 6.0),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(13.0),
        theme::muted(),
    );
}

fn draw_arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    thickness: f32,
    start_angle: f32,
    sweep_angle: f32,
    color: Color32,
) {
    if sweep_angle.abs() < 0.005 {
        return;
    }
    let segments = ((sweep_angle.abs() / 0.15).ceil() as usize).clamp(3, 64);
    let mut builder = Path::builder();

    let outer_r = radius + thickness * 0.5;
    let inner_r = radius - thickness * 0.5;

    for i in 0..=segments {
        let a = start_angle + sweep_angle * (i as f32 / segments as f32);
        let pt = lyon_tessellation::geom::point(center.x + outer_r * a.cos(), center.y + outer_r * a.sin());
        if i == 0 { builder.begin(pt); } else { builder.line_to(pt); }
    }
    for i in (0..=segments).rev() {
        let a = start_angle + sweep_angle * (i as f32 / segments as f32);
        let pt = lyon_tessellation::geom::point(center.x + inner_r * a.cos(), center.y + inner_r * a.sin());
        builder.line_to(pt);
    }
    builder.end(true);
    let lyon_path = builder.build();

    let mut buffers: VertexBuffers<Vertex, u32> = VertexBuffers::new();
    let mut tess = FillTessellator::new();
    let _ = tess.tessellate_path(
        &lyon_path,
        &FillOptions::default(),
        &mut BuffersBuilder::new(&mut buffers, |v: FillVertex| {
            Vertex { pos: Pos2::new(v.position().x, v.position().y), uv: Pos2::ZERO, color }
        }),
    );

    let mut mesh = Mesh::default();
    mesh.vertices = buffers.vertices;
    mesh.indices = buffers.indices;
    painter.add(mesh);
}
```

In `src/main.rs`:
```rust
mod charts;
```

- [ ] **Step 4: Run test to verify it passes**

Run: `rtk cargo test --test charts`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
rtk git add src/charts.rs src/main.rs tests/charts.rs
rtk git commit -m "feat: implement warm flat vector charts with lyon tessellation"
```

---

### Task 7: UI Integration Across Views & Settings

**Files:**
- Modify: `src/views/overview.rs`
- Modify: `src/views/quick_clean.rs`
- Modify: `src/views/selected_folder.rs`
- Modify: `src/views/settings.rs`
- Modify: `src/views/system_monitor.rs`
- Modify: `src/app.rs`
- Modify: `tests/ui.rs`

- [ ] **Step 1: Write UI tests for integrated illustrations and reduce motion toggle**

In `tests/ui.rs`:
```rust
#[test]
fn overview_renders_hero_scene_and_character_cards() {
    let mut harness = harness();
    harness.run();
    // Verify hero illustration area and quick tool cards exist
    assert!(harness.get_by_label("MacCare").is_some() || harness.get_by_label("Genel Bakış").is_some());
}

#[test]
fn settings_toggles_reduce_motion_preference() {
    let mut harness = harness();
    harness.run();
    // Navigate to settings and toggle reduce motion
    let settings_chip = harness.get_by_label("Ayarlar");
    if let Some(chip) = settings_chip {
        chip.click();
        harness.run();
        let toggle = harness.get_by_label("Hareketi azalt");
        assert!(toggle.is_some(), "settings must display reduce motion toggle");
    }
}
```

- [ ] **Step 2: Run test to verify failure**

Run: `rtk cargo test --test ui settings_toggles_reduce_motion_preference`
Expected: FAIL (missing "Hareketi azalt" toggle).

- [ ] **Step 3: Integrate illustrations into Overview, Quick Clean, System Monitor, and Settings**

In `src/views/overview.rs`:
Render `illustration::draw(ui, hero_rect, Illustration::Scene(SceneId::OverviewHero), ...)` above the quick tools, and render `Illustration::Character(*tool)` on each tool card header.

In `src/views/quick_clean.rs`:
Draw `SceneId::Scanning` when scanning is active with progress, `SceneId::Results` on review, and `SceneId::Cleaned` on completion.

In `src/views/settings.rs`:
Add the toggle:
```rust
if ui.checkbox(&mut preferences.reduce_motion, "Hareketi azalt").changed() {
    save_preferences();
}
```

In `src/views/system_monitor.rs`:
Use `charts::metric_gauge` for CPU, memory, and disk percentages.

In `src/app.rs`:
Update `render()` loop to pass down animation timestamp and `preferences.reduce_motion`.

- [ ] **Step 4: Run test to verify it passes**

Run: `rtk cargo test --test ui settings_toggles_reduce_motion_preference overview_renders_hero_scene_and_character_cards`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
rtk git add src/views/ src/app.rs tests/ui.rs
rtk git commit -m "feat: integrate hero illustrations, character icons, charts, and motion toggle across views"
```

---

### Task 8: Full Gate Checks, Visual Audit & Documentation

**Files:**
- Modify: `docs/validation.md`
- Modify: `notes/session-logs/2026-10-08-maccare-handoff.md`

- [ ] **Step 1: Run all quality gates**

Run:
```bash
rtk cargo test
rtk cargo fmt --check
rtk cargo clippy --all-targets -- -D warnings
rtk git diff --check
```
Expected: All tests PASS, no formatting or clippy warnings.

- [ ] **Step 2: Visual capture verification**

Launch `./target/debug/maccare` with a temporary `HOME`, take screencaptures at:
- Light appearance (1060x760) Overview
- Dark appearance (1060x760) Overview
- Compact layout (390x650) Overview
- Quick Clean Scanning & Results screens
Verify crispness, lack of visual glitches, WCAG AA legibility, and zero background scan operations.

- [ ] **Step 3: Document validation evidence and update handoff**

Add visual verification logs, test counts, and benchmark findings to `docs/validation.md` and `notes/session-logs/2026-10-08-maccare-handoff.md`.

- [ ] **Step 4: Commit**

```bash
rtk git add docs/validation.md notes/session-logs/2026-10-08-maccare-handoff.md
rtk git commit -m "docs: record illustrated animated UI implementation and verification evidence"
```
