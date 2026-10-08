use std::{
    path::Path,
    sync::mpsc::{self, Receiver},
    time::Duration,
};

use eframe::egui;

use crate::startup::{self, StartupInventory};
use crate::{motion, theme};

#[derive(Default)]
pub struct StartupView {
    result: Option<StartupInventory>,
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
        ui.heading("LaunchAgents ve LaunchDaemons");
        ui.label(
            "Tüm Login Items öğeleri için Sistem Ayarları > Genel > Giriş Öğeleri bölümünü açın.",
        );
        if ui.button("Başlangıç öğelerini tara").clicked()
            && let Some(home) = std::env::var_os("HOME")
        {
            self.start_scan_with(Path::new(&home), startup::scan_standard);
        }
        self.poll();
        if self.receiver.is_some() {
            ui.horizontal(|ui| {
                motion::spinner(ui, 16.0, theme::accent());
                ui.label("Taranıyor…");
            });
            ui.ctx().request_repaint_after(Duration::from_millis(100));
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
