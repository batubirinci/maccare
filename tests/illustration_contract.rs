use std::fs;
use std::path::Path;

const REQUIRED_SCENES: [&str; 5] = ["overview_hero", "scanning", "results", "cleaned", "empty"];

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
    "svg",
    "g",
    "path",
    "circle",
    "ellipse",
    "rect",
    "line",
    "polyline",
    "polygon",
    "defs",
    "linearGradient",
    "radialGradient",
    "stop",
];

const DISALLOWED_ELEMENTS: [&str; 6] = [
    "text",
    "image",
    "filter",
    "style",
    "script",
    "foreignObject",
];

const ALLOWED_GROUP_IDS: [&str; 6] = [
    "background",
    "subject",
    "actor",
    "particles",
    "sparkles",
    "progress",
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

            if tag == "g"
                && node.parent_element() == Some(root)
                && let Some(id) = node.attribute("id")
            {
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
