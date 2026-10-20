#[path = "../src/charts.rs"]
mod charts;
#[allow(dead_code)]
#[path = "../src/cleanup.rs"]
mod cleanup;
#[allow(dead_code)]
#[path = "../src/eraser.rs"]
mod eraser;
#[allow(dead_code)]
#[path = "../src/icons.rs"]
mod icons;
#[allow(dead_code)]
#[path = "../src/model.rs"]
mod model;
#[allow(dead_code)]
#[path = "../src/motion.rs"]
mod motion;
#[allow(dead_code)]
#[path = "../src/persistence.rs"]
mod persistence;
#[allow(dead_code)]
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[allow(dead_code)]
#[path = "../src/theme.rs"]
mod theme;
#[allow(dead_code)]
#[path = "../src/vector.rs"]
mod vector;

use eframe::egui;
use egui_kittest::Harness;
use model::CleanCategory;

#[test]
fn storage_ring_renders_with_valid_and_zero_values() {
    let mut harness = Harness::builder().build_ui(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(160.0, 160.0), egui::Sense::hover());
        charts::storage_ring(
            ui,
            rect,
            200 * 1024 * 1024 * 1024,
            500 * 1024 * 1024 * 1024,
            25 * 1024 * 1024 * 1024,
        );
        charts::storage_ring(ui, rect, 0, 0, 0);
    });
    harness.run();
}

#[test]
fn metric_gauge_renders_smoothly() {
    let mut harness = Harness::builder().build_ui(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(120.0, 80.0), egui::Sense::hover());
        charts::metric_gauge(ui, rect, "CPU", 45.0, egui::Color32::from_rgb(78, 205, 196));
        charts::metric_gauge(
            ui,
            rect,
            "RAM",
            f32::NAN,
            egui::Color32::from_rgb(255, 107, 107),
        );
        charts::metric_gauge(
            ui,
            rect,
            "Disk",
            120.0,
            egui::Color32::from_rgb(255, 195, 56),
        );
    });
    harness.run();
}

#[test]
fn cleanable_bar_renders_segments() {
    let mut harness = Harness::builder().build_ui(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(280.0, 24.0), egui::Sense::hover());
        let categories = vec![
            (CleanCategory::Caches, 500 * 1024 * 1024),
            (CleanCategory::Logs, 150 * 1024 * 1024),
        ];
        charts::cleanable_bar(ui, rect, &categories, 650 * 1024 * 1024);
        charts::cleanable_bar(ui, rect, &[], 0);
    });
    harness.run();
}

#[test]
fn storage_ring_handles_degenerate_sizes_and_full_capacity() {
    let mut harness = Harness::builder().build_ui(|ui| {
        // Degenerate rects
        let (zero_rect, _) = ui.allocate_exact_size(egui::vec2(0.0, 0.0), egui::Sense::hover());
        charts::storage_ring(ui, zero_rect, 100, 200, 50);

        let (tiny_rect, _) = ui.allocate_exact_size(egui::vec2(3.0, 3.0), egui::Sense::hover());
        charts::storage_ring(ui, tiny_rect, 100, 200, 50);

        // 100% full capacity
        let (normal_rect, _) =
            ui.allocate_exact_size(egui::vec2(200.0, 200.0), egui::Sense::hover());
        charts::storage_ring(ui, normal_rect, 500, 500, 250);
    });
    harness.run();
}

#[test]
fn metric_gauge_handles_negative_zero_and_extreme_values() {
    let mut harness = Harness::builder().build_ui(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(100.0, 60.0), egui::Sense::hover());
        charts::metric_gauge(ui, rect, "Neg", -25.0, egui::Color32::RED);
        charts::metric_gauge(ui, rect, "Zero", 0.0, egui::Color32::GREEN);
        charts::metric_gauge(ui, rect, "Full", 100.0, egui::Color32::BLUE);
        charts::metric_gauge(ui, rect, "Extreme", 999.0, egui::Color32::YELLOW);

        let (tiny, _) = ui.allocate_exact_size(egui::vec2(2.0, 2.0), egui::Sense::hover());
        charts::metric_gauge(ui, tiny, "Tiny", 50.0, egui::Color32::WHITE);
    });
    harness.run();
}

#[test]
fn cleanable_bar_handles_zero_bytes_and_degenerate_sizes() {
    let mut harness = Harness::builder().build_ui(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(200.0, 20.0), egui::Sense::hover());
        let cats = vec![
            (CleanCategory::Caches, 0),
            (CleanCategory::Logs, 100),
            (CleanCategory::BrowserCookies, 200),
            (CleanCategory::BrowserHistory, 300),
        ];
        charts::cleanable_bar(ui, rect, &cats, 600);

        let (tiny, _) = ui.allocate_exact_size(egui::vec2(1.0, 1.0), egui::Sense::hover());
        charts::cleanable_bar(ui, tiny, &cats, 600);
    });
    harness.run();
}

#[test]
fn category_colors_are_distinct() {
    let colors = [
        charts::category_color(CleanCategory::Caches),
        charts::category_color(CleanCategory::Logs),
        charts::category_color(CleanCategory::BrowserCookies),
        charts::category_color(CleanCategory::BrowserHistory),
    ];
    for i in 0..colors.len() {
        for j in (i + 1)..colors.len() {
            assert_ne!(
                colors[i], colors[j],
                "Each CleanCategory must have a distinct color"
            );
        }
    }
}

#[test]
fn format_bytes_correctly_formats_units() {
    assert_eq!(charts::format_bytes(0), "0 B");
    assert_eq!(charts::format_bytes(512), "512 B");
    assert_eq!(charts::format_bytes(1024), "1.0 KB");
    assert_eq!(charts::format_bytes(10 * 1024 * 1024), "10.0 MB");
    assert_eq!(charts::format_bytes(250 * 1024 * 1024 * 1024), "250.0 GB");
    assert_eq!(
        charts::format_bytes(2 * 1024 * 1024 * 1024 * 1024),
        "2.0 TB"
    );
}
