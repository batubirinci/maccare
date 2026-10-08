use eframe::egui::{self, RichText};

use crate::{icons, model::Destination, theme};

const QUICK_TOOLS: [Destination; 5] = [
    Destination::QuickClean,
    Destination::Duplicates,
    Destination::Photos,
    Destination::Applications,
    Destination::Startup,
];

/// Draw the opening screen and return a selected quick tool, if any.
pub fn show(ui: &mut egui::Ui, icons: &icons::IconSet) -> Option<Destination> {
    let mut selected = None;
    ui.horizontal(|ui| {
        ui.add(
            egui::Image::from_texture(icons.brand())
                .fit_to_exact_size(egui::vec2(30.0, 30.0))
                .tint(theme::BLUE),
        );
        ui.heading(RichText::new("Genel Bakış").size(30.0).strong());
    });
    ui.add_space(10.0);
    ui.label(RichText::new("Mac'iniz için yerel ve açık kaynaklı bakım.").size(17.0));
    ui.add_space(24.0);

    theme::card().show(ui, |ui| {
        ui.label(RichText::new("Güvenli işlem").strong().color(theme::AMBER));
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
                    ui.add(
                        egui::Image::from_texture(icons.texture(*tool))
                            .fit_to_exact_size(egui::vec2(24.0, 24.0))
                            .tint(theme::BLUE),
                    );
                    ui.label(RichText::new(tool.title()).strong().size(17.0));
                    ui.label(RichText::new(tool.introduction()).color(theme::MUTED));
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
