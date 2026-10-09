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

            ui.add_space(12.0);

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

            for (icon, name, path) in browsers {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(icon).size(16.0));
                    let name_resp = ui.label(RichText::new(name).strong().size(13.0));
                    name_resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Label,
                            ui.is_enabled(),
                            name.to_string(),
                        )
                    });
                    ui.add_space(8.0);
                    let path_resp = ui.label(RichText::new(path).size(12.0).color(theme::muted()));
                    path_resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Label,
                            ui.is_enabled(),
                            path.to_string(),
                        )
                    });
                });
                ui.add_space(4.0);
            }
        });

        ui.add_space(16.0);

        let button_resp = ui.button(
            RichText::new("Hızlı Temizlikte Tarayıcı Verilerini İncele")
                .size(14.0)
                .strong(),
        );
        button_resp.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                ui.is_enabled(),
                "Hızlı Temizlikte Tarayıcı Verilerini İncele".to_string(),
            )
        });
        if button_resp.clicked() {
            return Some(Destination::QuickClean);
        }

        None
    }
}
