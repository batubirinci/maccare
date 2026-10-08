#[path = "../src/illustration/compile.rs"]
mod compile;

use std::fs;
use std::path::Path;

const TEST_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 480 300">
  <g id="background">
    <rect x="0" y="0" width="480" height="300" fill="#FFF8EC"/>
  </g>
  <g id="subject">
    <circle cx="240" cy="150" r="50" fill="#4ECDC4" stroke="#2C3442" stroke-width="4"/>
  </g>
  <g id="particles">
    <circle cx="100" cy="80" r="5" fill="#FF6B6B"/>
  </g>
</svg>"##;

#[test]
fn compile_svg_into_named_mesh_layers() {
    let layers = compile::compile_svg(TEST_SVG).expect("valid svg must compile");
    assert_eq!(layers.len(), 3);
    assert_eq!(layers[0].id, "background");
    assert_eq!(layers[1].id, "subject");
    assert_eq!(layers[2].id, "particles");

    for layer in &layers {
        assert!(
            !layer.mesh.is_empty(),
            "layer '{}' mesh should have vertices",
            layer.id
        );
        assert!(
            layer.bounds.is_positive(),
            "layer '{}' should have valid bounds",
            layer.id
        );
    }
}

#[test]
fn compile_real_assets_from_disk() {
    let hero = std::fs::read_to_string("assets/illustrations/light/overview_hero.svg")
        .expect("overview_hero.svg must exist");
    let layers = compile::compile_svg(&hero).expect("real asset must compile");
    assert!(layers.iter().any(|l| l.id == "background"));
    assert!(layers.iter().any(|l| l.id == "subject"));
}

#[test]
fn compile_all_disk_scenes_and_icons() {
    let scenes = ["overview_hero", "scanning", "results", "cleaned", "empty"];
    let tools = [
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

    for theme in ["light", "dark"] {
        for scene in scenes {
            let path_str = format!("assets/illustrations/{theme}/{scene}.svg");
            let path = Path::new(&path_str);
            let content = fs::read_to_string(path)
                .unwrap_or_else(|e| panic!("Failed to read {}: {e}", path.display()));
            let layers = compile::compile_svg(&content)
                .unwrap_or_else(|e| panic!("Failed to compile {}: {e}", path.display()));
            assert!(
                !layers.is_empty(),
                "Scene {} should produce layers",
                path.display()
            );
            assert!(
                layers.iter().any(|l| !l.mesh.is_empty()),
                "Scene {} should produce non-empty meshes",
                path.display()
            );
        }

        for tool in tools {
            let path_str = format!("assets/icons/color/{theme}/{tool}.svg");
            let path = Path::new(&path_str);
            let content = fs::read_to_string(path)
                .unwrap_or_else(|e| panic!("Failed to read {}: {e}", path.display()));
            let layers = compile::compile_svg(&content)
                .unwrap_or_else(|e| panic!("Failed to compile {}: {e}", path.display()));
            assert!(
                !layers.is_empty(),
                "Tool {} should produce layers",
                path.display()
            );
            assert!(
                layers.iter().any(|l| !l.mesh.is_empty()),
                "Tool {} should produce non-empty meshes",
                path.display()
            );
        }
    }
}

#[test]
fn compile_invalid_svg_returns_err() {
    let result = compile::compile_svg("<not-svg>broken xml");
    assert!(result.is_err(), "Invalid SVG string must return an Err");
}

#[test]
fn compile_svg_with_various_features() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200">
      <defs>
        <linearGradient id="grad1" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stop-color="#FF0000" stop-opacity="0.8"/>
          <stop offset="100%" stop-color="#0000FF" stop-opacity="1.0"/>
        </linearGradient>
      </defs>
      <g id="features">
        <path d="M 10 10 L 50 10 L 50 50 Z" fill="url(#grad1)" fill-rule="evenodd"/>
        <path d="M 60 10 Q 80 30 100 10" fill="none" stroke="#00FF00" stroke-width="2" stroke-linecap="butt" stroke-linejoin="miter" stroke-miterlimit="4"/>
        <path d="M 110 10 C 120 30 130 30 140 10" fill="none" stroke="#FF00FF" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>
        <path d="M 150 10 L 170 10 L 160 30" fill="none" stroke="#FFFF00" stroke-width="2" stroke-linecap="square" stroke-linejoin="bevel"/>
      </g>
    </svg>"##;

    let layers = compile::compile_svg(svg).expect("features svg should compile");
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].id, "features");
    assert!(!layers[0].mesh.is_empty());
    assert!(layers[0].bounds.is_positive());
}
