//! Dedicated browser cleanup and guidance view.
//!
//! Explains browser cache locations, session cookies, and safe cleaning
//! policies without running automatic or destructive operations.

use eframe::egui::{self, RichText};

use crate::{model::Destination, theme, views::common};

/// Dedicated view explaining browser data handling and safe cleanup routing.
#[derive(Default)]
pub struct BrowserView;

impl BrowserView {
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<Destination> {
        let is_dark = ui.visuals().dark_mode;

        common::hero_header(
            ui,
            Destination::Browser,
            Destination::Browser.title(),
            Destination::Browser.introduction(),
            is_dark,
        );

        ui.add_space(14.0);

        common::info_box(
            ui,
            "Gizlilik ve Oturum Güvenliği",
            "Tarayıcı çerezleri silindiğinde web sitelerindeki aktif oturumlarınız kapanabilir. Bu nedenle çerez ve geçmiş temizliği MacCare'de her zaman isteğe bağlıdır ve varsayılan olarak seçilmez.",
            false,
        );

        ui.add_space(14.0);

        theme::card().show(ui, |ui| {
            let title_resp = ui.label(RichText::new("Desteklenen Tarayıcılar").strong().size(16.0));
            title_resp.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Label,
                    ui.is_enabled(),
                    "Desteklenen Tarayıcılar".to_string(),
                )
            });

            ui.add_space(4.0);
            let desc_resp = ui.label(
                RichText::new(
                    "Geçici önbellekler açık oturumlarınızı kapatmadan temizlenebilir. Çerez ve geçmiş temizliği isteğe bağlıdır.",
                )
                .size(13.0)
                .color(theme::muted()),
            );
            desc_resp.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Label,
                    ui.is_enabled(),
                    "Geçici önbellekler açık oturumlarınızı kapatmadan temizlenebilir. Çerez ve geçmiş temizliği isteğe bağlıdır.".to_string(),
                )
            });
        });

        ui.add_space(14.0);

        let browsers = [
            ("🧭", "Safari", "~/Library/Containers/com.apple.Safari"),
            (
                "🌐",
                "Google Chrome",
                "~/Library/Application Support/Google/Chrome",
            ),
            (
                "🦊",
                "Mozilla Firefox",
                "~/Library/Application Support/Firefox",
            ),
        ];

        let is_compact = ui.available_width() < 560.0;
        let cols = if is_compact { 1 } else { 3 };
        ui.columns(cols, |col_uis| {
            for (idx, (icon, name, path)) in browsers.iter().enumerate() {
                let target_ui = if cols == 1 {
                    &mut col_uis[0]
                } else {
                    &mut col_uis[idx]
                };
                theme::card().show(target_ui, |ui| {
                    ui.label(RichText::new(*icon).size(28.0));
                    ui.add_space(4.0);
                    let name_resp = ui.label(RichText::new(*name).strong().size(15.0));
                    name_resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Label,
                            ui.is_enabled(),
                            (*name).to_string(),
                        )
                    });
                    ui.add_space(2.0);
                    let path_resp = ui.label(RichText::new(*path).size(11.0).color(theme::muted()));
                    path_resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Label,
                            ui.is_enabled(),
                            (*path).to_string(),
                        )
                    });
                    ui.add_space(6.0);
                    common::status_pill(
                        ui,
                        "Çerezler Korunuyor",
                        egui::Color32::from_rgb(78, 205, 196),
                        egui::Color32::from_rgb(20, 50, 45),
                    );
                });
            }
        });

        ui.add_space(16.0);

        let mut navigate_quick_clean = false;
        theme::card().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Hızlı Temizlik Entegrasyonu").strong().size(14.0));
                    ui.label(
                        RichText::new(
                            "Tarayıcı verilerini sistem önbellekleriyle birlikte tek ekranda inceleyin.",
                        )
                        .size(12.0)
                        .color(theme::muted()),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let button_resp = common::primary_button(
                        ui,
                        "Hızlı Temizlikte Tarayıcı Verilerini İncele",
                    );
                    if button_resp.clicked() {
                        navigate_quick_clean = true;
                    }
                });
            });
        });

        if navigate_quick_clean {
            return Some(Destination::QuickClean);
        }

        None
    }
}
