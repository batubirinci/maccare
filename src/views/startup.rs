use std::sync::mpsc::{self, Receiver};

use eframe::egui;

use crate::startup::{self, StartupInventory};

#[derive(Default)]
pub struct StartupView {
    result: Option<StartupInventory>,
    receiver: Option<Receiver<StartupInventory>>,
}

impl StartupView {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.heading("LaunchAgents ve LaunchDaemons");
        ui.label(
            "Tüm Login Items öğeleri için Sistem Ayarları > Genel > Giriş Öğeleri bölümünü açın.",
        );
        if ui.button("Başlangıç öğelerini tara").clicked()
            && self.receiver.is_none()
            && let Some(home) = std::env::var_os("HOME")
        {
            let (sender, receiver) = mpsc::sync_channel(1);
            std::thread::spawn(move || {
                let _ = sender.send(startup::scan_standard(std::path::Path::new(&home)));
            });
            self.result = None;
            self.receiver = Some(receiver);
        }
        if let Some(receiver) = &self.receiver {
            match receiver.try_recv() {
                Ok(result) => {
                    self.result = Some(result);
                    self.receiver = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.receiver = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.label("Taranıyor…");
                }
            }
        }
        if let Some(result) = &self.result {
            ui.label(format!("{} launchd öğesi", result.entries.len()));
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    for entry in &result.entries {
                        ui.label(format!(
                            "{} · {} · {} · {} · RunAtLoad: {} · KeepAlive: {}",
                            entry.category,
                            entry.label,
                            entry.program.as_deref().unwrap_or("Desteklenmiyor"),
                            entry.source.display(),
                            entry.run_at_load,
                            entry.keep_alive
                        ));
                    }
                });
            for issue in &result.issues {
                ui.label(issue);
            }
        }
    }
}
