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

    let expected_viewbox = if is_scene { "0 0 480 300" } else { "0 0 96 96" };
    assert_eq!(
        root.attribute("viewBox"),
        Some(expected_viewbox),
        "File {} must have viewBox='{}'",
        path.display(),
        expected_viewbox
    );

    let mut group_ids = Vec::new();

    // Verify all direct child elements of <svg> are strictly either <defs> or a valid named <g id="...">
    for child in root.children() {
        if child.is_element() {
            let child_tag = child.tag_name().name();
            if child_tag == "defs" {
                continue;
            }
            assert_eq!(
                child_tag,
                "g",
                "Direct child of <svg> in {} must be <g> or <defs>, found <{}>",
                path.display(),
                child_tag
            );
            let id = child.attribute("id").unwrap_or_else(|| {
                panic!(
                    "Direct child <g> in {} must have an id attribute",
                    path.display()
                )
            });
            assert!(
                ALLOWED_GROUP_IDS.contains(&id),
                "Invalid top-level group id '{}' in {}",
                id,
                path.display()
            );
            group_ids.push(id);
        }
    }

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
        }
    }

    assert!(
        group_ids.contains(&"background"),
        "Asset {} must have a 'background' layer group",
        path.display()
    );
    assert!(
        group_ids.contains(&"subject"),
        "Asset {} must have a 'subject' layer group",
        path.display()
    );

    if path.to_string_lossy().contains("scanning.svg") {
        assert!(
            group_ids.contains(&"actor"),
            "Scanning scene {} must have an 'actor' layer group",
            path.display()
        );
        assert!(
            group_ids.contains(&"progress"),
            "Scanning scene {} must have a 'progress' layer group",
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
