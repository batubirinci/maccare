use std::{
    io,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver},
    },
};

use cap_std::fs::MetadataExt;
use eframe::egui;

use crate::{
    cleanup::{self, AppCleanupPlan, CleanupReport, SystemTrash},
    persistence::{LocalStore, OperationKind},
    scanner::{self, apps::AppScanResult, selected::SelectedRoot},
};

#[derive(Default)]
pub struct AppsView {
    pub result: Option<AppScanResult>,
    pub report: Option<CleanupReport>,
    pub error: Option<String>,
    pub confirm: bool,
    scan_receiver: Option<Receiver<AppScanResult>>,
    cleanup_receiver: Option<Receiver<io::Result<CleanupReport>>>,
    cancelled: Option<Arc<AtomicBool>>,
    progress: Arc<AtomicUsize>,
}

impl AppsView {
    /// Start inventory only after the user chooses an Applications folder.
    pub fn start_scan_path(&mut self, path: &Path) -> io::Result<()> {
        if self.scan_receiver.is_some() || self.cleanup_receiver.is_some() {
            return Err(io::Error::new(io::ErrorKind::WouldBlock, "worker active"));
        }
        let root = SelectedRoot::open(path)?;
        let (sender, receiver) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let progress = Arc::new(AtomicUsize::new(0));
        let worker_progress = Arc::clone(&progress);
        std::thread::spawn(move || {
            let result = scanner::apps::scan(root, &worker_cancelled, |count| {
                worker_progress.store(count, Ordering::Relaxed)
            });
            let _ = sender.send(result);
        });
        self.scan_receiver = Some(receiver);
        self.cancelled = Some(cancelled);
        self.progress = progress;
        self.result = None;
        self.report = None;
        self.error = None;
        self.confirm = false;
        Ok(())
    }

    pub fn poll(&mut self) {
        if let Some(receiver) = &self.scan_receiver {
            match receiver.try_recv() {
                Ok(result) => {
                    self.result = Some(result);
                    self.scan_receiver = None;
                    self.cancelled = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = Some("Uygulama taraması kesildi.".to_owned());
                    self.scan_receiver = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(receiver) = &self.cleanup_receiver {
            match receiver.try_recv() {
                Ok(Ok(report)) => {
                    self.report = Some(report);
                    self.result = None;
                    self.cleanup_receiver = None;
                    self.cancelled = None;
                }
                Ok(Err(error)) => {
                    self.error = Some(error.to_string());
                    self.result = None;
                    self.cleanup_receiver = None;
                    self.cancelled = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error =
                        Some("Taşıma işçisi kesildi; Çöp Sepeti'ni denetleyin.".to_owned());
                    self.result = None;
                    self.cleanup_receiver = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    pub fn cancel(&self) {
        if let Some(cancelled) = &self.cancelled {
            cancelled.store(true, Ordering::Relaxed);
        }
    }

    fn start_cleanup(&mut self) -> io::Result<()> {
        if self.cleanup_receiver.is_some() || self.scan_receiver.is_some() {
            return Err(io::Error::new(io::ErrorKind::WouldBlock, "worker active"));
        }
        let result = self
            .result
            .as_ref()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no scan result"))?;
        let bundles = result
            .bundles
            .iter()
            .zip(&result.selected)
            .filter_map(|(bundle, selected)| selected.then_some(bundle.clone()))
            .collect::<Vec<_>>();
        if bundles.is_empty() || !self.confirm {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "select and confirm bundles",
            ));
        }
        let root = result.root.clone();
        let home_path = std::env::var_os("HOME")
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME unavailable"))?;
        let home = scanner::open_verified_home(Path::new(&home_path))?;
        if home.metadata(".")?.dev() != root.device {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "external device is analysis only",
            ));
        }
        let enabled = LocalStore::for_home(Path::new(&home_path))
            .load_preferences()
            .value
            .keep_local_statistics;
        let store = LocalStore::for_home(Path::new(&home_path));
        let plan = AppCleanupPlan {
            bundles,
            confirmed: true,
        };
        let (sender, receiver) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let progress = Arc::new(AtomicUsize::new(0));
        let worker_progress = Arc::clone(&progress);
        std::thread::spawn(move || {
            let mut backend = SystemTrash::default();
            let report = cleanup::move_app_plan(
                &home,
                &root,
                &plan,
                &worker_cancelled,
                |count| worker_progress.store(count, Ordering::Relaxed),
                &mut backend,
            );
            if let Ok(report) = &report {
                for (bundle, outcome) in plan.bundles.iter().zip(&report.outcomes) {
                    if outcome.1.is_ok() {
                        let _ = store.record_success(
                            OperationKind::Application,
                            bundle.logical_bytes,
                            enabled,
                        );
                    }
                }
            }
            let _ = sender.send(report);
        });
        self.cleanup_receiver = Some(receiver);
        self.cancelled = Some(cancelled);
        self.progress = progress;
        self.confirm = false;
        Ok(())
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.poll();
        if ui.button("Uygulamalar klasörünü seç").clicked()
            && let Some(path) = rfd::FileDialog::new().pick_folder()
            && let Err(error) = self.start_scan_path(&path)
        {
            self.error = Some(error.to_string());
        }
        if self.scan_receiver.is_some() || self.cleanup_receiver.is_some() {
            ui.label(format!(
                "İşleniyor: {} öğe",
                self.progress.load(Ordering::Relaxed)
            ));
            if ui.button("İptal et").clicked() {
                self.cancel();
            }
        }
        if let Some(error) = &self.error {
            ui.label(error);
        }
        if let Some(report) = &self.report {
            ui.label(format!(
                "Taşınan: {} · Hata: {} · İptal: {}",
                report.moved, report.failed, report.cancelled
            ));
        }
        if let Some(result) = &mut self.result {
            ui.label(format!("{} uygulama bulundu", result.bundles.len()));
            for issue in &result.issues {
                ui.label(issue);
            }
            for (bundle, selected) in result.bundles.iter().zip(&mut result.selected) {
                let completeness = if bundle.complete {
                    ""
                } else {
                    " · eksik tahmin"
                };
                let label = format!(
                    "{} · yaklaşık {} bayt{completeness}",
                    bundle.relative_path.display(),
                    bundle.logical_bytes
                );
                ui.checkbox(selected, label);
            }
            let count = result.selected.iter().filter(|selected| **selected).count();
            if count > 0 {
                ui.checkbox(
                    &mut self.confirm,
                    format!("{count} uygulamayı Çöp Sepeti'ne taşımayı onaylıyorum"),
                );
            }
            if ui
                .add_enabled(
                    count > 0 && self.confirm && self.cleanup_receiver.is_none(),
                    egui::Button::new("Seçili uygulamaları Çöp Sepeti'ne taşı"),
                )
                .clicked()
                && let Err(error) = self.start_cleanup()
            {
                self.error = Some(error.to_string());
                self.result = None;
            }
        }
    }
}
