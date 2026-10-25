use std::{
    path::Path,
    sync::mpsc::{self, Receiver},
    time::Duration,
};

use eframe::egui::{self, RichText};

use crate::icons::Glyph;
use crate::model::Destination;
use crate::startup::{self, StartupInventory};
use crate::views::common;
use crate::{motion, theme};

#[derive(Default)]
pub struct StartupView {
    pub result: Option<StartupInventory>,
    receiver: Option<Receiver<StartupInventory>>,
}

impl StartupView {
    /// Start a read-only inventory on a worker for a home directory.
    pub fn start_scan_with(
        &mut self,
        home: &Path,
        scan: impl FnOnce(&Path) -> StartupInventory + Send + 'static,
    ) {
        if self.receiver.is_some() {
            return;
        }
        let home = home.to_path_buf();
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let _ = sender.send(scan(&home));
        });
        self.result = None;
        self.receiver = Some(receiver);
    }

    pub fn poll(&mut self) {
        if let Some(receiver) = &self.receiver {
            match receiver.try_recv() {
                Ok(result) => {
                    self.result = Some(result);
                    self.receiver = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.receiver = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.poll();
        let is_dark = ui.visuals().dark_mode;
        common::hero_header(
            ui,
            Destination::Startup,
            Destination::Startup.title(),
            Destination::Startup.introduction(),
            is_dark,
        );
        ui.add_space(14.0);

        if self.result.is_none() && self.receiver.is_none() {
            let is_compact = ui.available_width() < 560.0;
            let cols = if is_compact { 1 } else { 2 };
            ui.columns(cols, |col_uis| {
                theme::card_show(&mut col_uis[0], |ui| {
                    common::glyph_tile(ui, Glyph::Bolt, theme::coral());
                    ui.add_space(4.0);
                    ui.label(RichText::new("Launchd Arka Plan Servisleri").strong().size(14.0));
                    ui.label(
                        RichText::new("Kullanıcı ve sistem seviyesinde başlayan servisleri tarayın.")
                            .size(11.0)
                            .color(theme::muted()),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let scan_resp = common::primary_button(ui, "Başlangıç öğelerini tara");
                        if scan_resp.clicked()
                            && let Some(home) = std::env::var_os("HOME")
                        {
                            self.start_scan_with(Path::new(&home), startup::scan_standard);
                        }
                    });
                });
                let target_col = if cols > 1 { &mut col_uis[1] } else { &mut col_uis[0] };
                theme::card_show(target_col, |ui| {
                    common::glyph_tile(ui, Glyph::Gear, theme::sunflower());
                    ui.add_space(4.0);
                    ui.label(RichText::new("macOS Giriş Öğeleri Rehberi").strong().size(14.0));
                    ui.label(
                        RichText::new("Pencereli uygulamalar için Sistem Ayarları > Giriş Öğeleri bölümünü açın.")
                            .size(11.0)
                            .color(theme::muted()),
                    );
                    ui.add_space(8.0);
                    common::status_pill(
                        ui,
                        "Sistem Ayarları",
                        egui::Color32::from_rgb(78, 205, 196),
                        egui::Color32::from_rgb(20, 50, 45),
                    );
                });
            });

            ui.add_space(14.0);

            common::info_box(
                ui,
                "macOS Başlangıç Servisleri (Launchd)",
                "Bu araç kullanıcı ve sistem LaunchAgent/Daemon servislerini listeler. Standart kullanıcı giriş öğeleri için Sistem Ayarları > Genel > Giriş Öğeleri bölümünü inceleyebilirsiniz.",
                false,
            );

            ui.add_space(10.0);

            common::info_box(
                ui,
                "Güvenli işlem",
                "Taramalar sizin başlatmanızla çalışır. Sonuçları inceleyip seçmeden hiçbir dosya taşınmaz.",
                true,
            );
        }

        if self.receiver.is_some() {
            ui.horizontal(|ui| {
                motion::spinner(ui, 16.0, theme::accent());
                ui.label("Taranıyor…");
            });
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }

        let mut rescan = false;
        if let Some(result) = &self.result {
            ui.horizontal(|ui| {
                let heading_resp = ui.label(
                    RichText::new(format!("{} launchd öğesi", result.entries.len()))
                        .strong()
                        .size(16.0),
                );
                heading_resp.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Label,
                        ui.is_enabled(),
                        format!("{} launchd öğesi", result.entries.len()),
                    )
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Yeniden tara").clicked() {
                        rescan = true;
                    }
                });
            });
            ui.add_space(8.0);

            egui::ScrollArea::vertical()
                .id_salt("startup-entries")
                .max_height(360.0)
                .show(ui, |ui| {
                    for entry in &result.entries {
                        theme::card_show(ui, |ui| {
                            let label_resp = ui.label(RichText::new(&entry.label).strong());
                            label_resp.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::WidgetType::Label,
                                    ui.is_enabled(),
                                    entry.label.clone(),
                                )
                            });
                            ui.add_space(2.0);
                            let sub_text =
                                format!("{} · {}", entry.category, entry.source.display());
                            let sub_resp =
                                ui.label(RichText::new(&sub_text).size(12.0).color(theme::muted()));
                            sub_resp.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::WidgetType::Label,
                                    ui.is_enabled(),
                                    sub_text.clone(),
                                )
                            });
                            if let Some(program) = &entry.program {
                                let prog_text = format!("Program: {program}");
                                let prog_resp = ui.label(
                                    RichText::new(&prog_text).size(11.0).color(theme::muted()),
                                );
                                prog_resp.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::Label,
                                        ui.is_enabled(),
                                        prog_text.clone(),
                                    )
                                });
                            }
                            if entry.run_at_load || entry.keep_alive {
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if entry.run_at_load {
                                        common::status_pill(
                                            ui,
                                            "Açılışta Çalışır",
                                            egui::Color32::from_rgb(78, 205, 196),
                                            egui::Color32::from_rgb(20, 50, 45),
                                        );
                                    }
                                    if entry.keep_alive {
                                        common::status_pill(
                                            ui,
                                            "Sürekli Aktif",
                                            egui::Color32::from_rgb(255, 107, 107),
                                            egui::Color32::from_rgb(60, 20, 20),
                                        );
                                    }
                                });
                            }
                        });
                        ui.add_space(6.0);
                    }
                });

            for issue in &result.issues {
                ui.label(issue);
            }
        }

        if rescan && let Some(home) = std::env::var_os("HOME") {
            self.start_scan_with(Path::new(&home), startup::scan_standard);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::StartupView;
    use crate::startup;

    fn good_plist() -> &'static [u8] {
        b"<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>Label</key><string>example.good</string></dict></plist>"
    }

    #[test]
    fn startup_worker_result_reaches_the_view_without_user_input() {
        let home = tempfile::tempdir().unwrap();
        let agents = home.path().join("Library/LaunchAgents");
        std::fs::create_dir_all(&agents).unwrap();
        std::fs::write(agents.join("good.plist"), good_plist()).unwrap();
        let home = home.path().canonicalize().unwrap();
        let mut view = StartupView::default();
        view.start_scan_with(&home, |home| {
            startup::scan_directory(&home.join("Library/LaunchAgents"), "Kullanıcı LaunchAgents")
        });
        for _ in 0..400 {
            view.poll();
            if view.result.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let result = view.result.as_ref().expect("startup inventory arrived");
        assert_eq!(result.entries.len(), 1);
        assert_eq!(result.entries[0].label, "example.good");
    }

    #[test]
    fn a_second_start_while_a_worker_runs_is_ignored() {
        let mut view = StartupView::default();
        view.start_scan_with(std::path::Path::new("/tmp"), |_| {
            startup::StartupInventory {
                entries: vec![startup::StartupEntry {
                    source: std::path::PathBuf::from("kept.plist"),
                    category: "Kullanıcı LaunchAgents".to_owned(),
                    label: "kept.entry".to_owned(),
                    program: None,
                    run_at_load: false,
                    keep_alive: false,
                    plist_disabled: false,
                }],
                issues: Vec::new(),
            }
        });
        view.start_scan_with(std::path::Path::new("/tmp"), |_| {
            startup::StartupInventory::default()
        });
        for _ in 0..400 {
            view.poll();
            if view.result.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let result = view.result.as_ref().expect("first inventory arrived");
        assert_eq!(result.entries.len(), 1);
        assert_eq!(result.entries[0].label, "kept.entry");
    }
}
