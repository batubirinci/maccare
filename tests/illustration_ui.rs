#[allow(dead_code)]
#[path = "../src/app.rs"]
mod app;
#[allow(dead_code)]
#[path = "../src/charts.rs"]
mod charts;
#[path = "../src/cleanup.rs"]
#[allow(dead_code)]
mod cleanup;
#[allow(dead_code)]
#[path = "../src/eraser.rs"]
mod eraser;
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
use model::Destination;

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

#[test]
fn illustration_draws_all_scenes_and_characters_light_and_dark() {
    let mut harness = Harness::builder().build_ui(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(96.0, 96.0), egui::Sense::hover());
        for is_dark in [false, true] {
            for scene in [
                SceneId::OverviewHero,
                SceneId::Scanning,
                SceneId::Results,
                SceneId::Cleaned,
                SceneId::Empty,
            ] {
                illustration::draw(
                    ui,
                    rect,
                    Illustration::Scene(scene),
                    0.7,
                    2.0,
                    false,
                    is_dark,
                );
            }
            for tool in Destination::ALL {
                illustration::draw(
                    ui,
                    rect,
                    Illustration::Character(tool),
                    0.0,
                    0.0,
                    true,
                    is_dark,
                );
            }
        }
    });
    harness.run();
}

#[test]
fn illustration_handles_degenerate_rect_and_draw_character() {
    let mut harness = Harness::builder().build_ui(|ui| {
        // Zero rect
        let zero_rect = egui::Rect::ZERO;
        illustration::draw(
            ui,
            zero_rect,
            Illustration::Scene(SceneId::OverviewHero),
            0.5,
            1.0,
            false,
            false,
        );

        // draw_character helper
        let (rect, _) = ui.allocate_exact_size(egui::vec2(64.0, 64.0), egui::Sense::hover());
        illustration::draw_character(ui, rect, Destination::QuickClean, false);
        illustration::draw_character(ui, rect, Destination::QuickClean, true);
    });
    harness.run();
}
