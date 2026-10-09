use eframe::egui::{self, RichText};

use crate::{icons, illustration, model::Destination, theme};

const QUICK_TOOLS: [Destination; 5] = [
    Destination::QuickClean,
    Destination::Duplicates,
    Destination::Photos,
    Destination::Applications,
    Destination::Startup,
];

/// Draw the opening screen and return a selected quick tool, if any.
pub fn show(
    ui: &mut egui::Ui,
    icons: &icons::IconSet,
    time_seconds: f32,
    reduce_motion: bool,
) -> Option<Destination> {
    let is_dark = ui.visuals().dark_mode;
    let mut selected = None;
    ui.horizontal(|ui| {
        icons.brand_image(ui, 30.0, theme::accent());
        ui.heading(RichText::new("Genel Bakış").size(30.0).strong());
    });
    ui.add_space(10.0);
    ui.label(RichText::new("Mac'iniz için yerel ve açık kaynaklı bakım.").size(17.0));
    ui.add_space(16.0);

    let hero_height = if ui.available_width() < 560.0 {
        160.0
    } else {
        220.0
    };
    let hero_width = ui.available_width().min(480.0);
    let (hero_rect, _) =
        ui.allocate_exact_size(egui::vec2(hero_width, hero_height), egui::Sense::hover());
    illustration::draw(
        ui,
        hero_rect,
        illustration::Illustration::Scene(illustration::SceneId::OverviewHero),
        1.0,
        time_seconds,
        reduce_motion,
        is_dark,
    );
    ui.add_space(16.0);

    theme::card().show(ui, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(18.0), egui::Sense::hover());
            icons.spark().paint(ui.painter(), rect, theme::warn());
            ui.label(RichText::new("Güvenli işlem").strong().color(theme::warn()));
        });
        ui.add_space(6.0);
        ui.label("Dosyalar yalnızca seçiminiz ve onayınızla Çöp Sepeti'ne taşınır.");
    });

    ui.add_space(24.0);
    ui.label(RichText::new("Hızlı araçlar").size(21.0).strong());
    ui.add_space(12.0);
    let columns = if ui.available_width() < 560.0 { 1 } else { 2 };
    for row in QUICK_TOOLS.chunks(columns) {
        ui.columns(columns, |column_uis| {
            for (column, tool) in row.iter().enumerate() {
                theme::card().show(&mut column_uis[column], |ui| {
                    let (char_rect, _) =
                        ui.allocate_exact_size(egui::Vec2::splat(36.0), egui::Sense::hover());
                    illustration::draw_character(ui, char_rect, *tool, is_dark);
                    ui.add_space(4.0);
                    ui.label(RichText::new(tool.title()).strong().size(17.0));
                    ui.label(RichText::new(tool.introduction()).color(theme::muted()));
                    ui.add_space(8.0);
                    let response = ui.button("Aracı aç");
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            ui.is_enabled(),
                            format!("{} aracını aç", tool.title()),
                        )
                    });
                    if response.clicked() {
                        selected = Some(*tool);
                    }
                });
            }
        });
        ui.add_space(12.0);
    }
    selected
}
