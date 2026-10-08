mod app;
#[allow(dead_code)]
mod charts;
mod cleanup;
mod icons;
#[allow(dead_code)]
mod illustration;
mod model;
mod motion;
mod persistence;
mod scanner;
mod startup;
mod system_metrics;
mod theme;
mod vector;
mod views;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MacCare")
            .with_inner_size([1060.0, 760.0])
            .with_min_inner_size([360.0, 460.0]),
        ..Default::default()
    };
    eframe::run_native(
        "MacCare",
        options,
        Box::new(|context| Ok(Box::new(app::MacCareApp::new(context)))),
    )
}
