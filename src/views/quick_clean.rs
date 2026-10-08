use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::AtomicBool,
        mpsc::{self, Receiver},
    },
    time::{Duration, SystemTime},
};

use eframe::egui;

use crate::{
    cleanup::{self, SystemTrash},
    model::CleanCategory,
    scanner::{self, ScanConfig, ScanEvent, ScanResult},
};

#[derive(Default)]
pub struct QuickCleanView {
    receiver: Option<Receiver<ScanEvent>>,
    cancelled: Option<Arc<AtomicBool>>,
    result: Option<ScanResult>,
    inspected: usize,
    confirm: bool,
    report: Option<cleanup::CleanupReport>,
}

impl QuickCleanView {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.label("Tarayıcı geçmişi ve çerezler taranmaz; oturumları etkileyebilir.");
        if self.receiver.is_none() && self.result.is_none() {
            if ui.button("Taramayı başlat").clicked() {
                self.start_scan();
            }
            return;
        }
        if let Some(receiver) = &self.receiver {
            while let Ok(event) = receiver.try_recv() {
                match event {
                    ScanEvent::Progress { inspected } => self.inspected = inspected,
                    ScanEvent::Finished(result) => {
                        self.result = Some(result);
                        self.receiver = None;
                        self.cancelled = None;
                        break;
                    }
                }
            }
            if self.receiver.is_some() {
                ui.label(format!("Taranan öğe: {}", self.inspected));
                if ui.button("Taramayı iptal et").clicked()
                    && let Some(flag) = &self.cancelled
                {
                    flag.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                ui.ctx().request_repaint();
                return;
            }
        }
        if let Some(result) = &mut self.result {
            if result.cancelled {
                ui.label("Tarama iptal edildi.");
                if ui.button("Yeniden tara").clicked() {
                    self.result = None;
                    self.start_scan();
                }
                return;
            }
            for category in CleanCategory::ALL {
                let count = result
                    .review
                    .candidates
                    .iter()
                    .filter(|candidate| candidate.category == category)
                    .count();
                let mut selected = result.review.category_selected(category);
                let selectable = matches!(category, CleanCategory::Caches | CleanCategory::Logs);
                if ui
                    .add_enabled(
                        selectable,
                        egui::Checkbox::new(
                            &mut selected,
                            format!("{} · {count}", category.title()),
                        ),
                    )
                    .changed()
                {
                    result.review.set_category_selected(category, selected);
                }
            }
            ui.label(format!("{} öğe incelendi", result.inspected));
            for issue in &result.issues {
                ui.label(format!("Atlandı: {issue}"));
            }
            ui.label(format!(
                "{} dosya bulundu · {} bayt seçili",
                result.candidates.len(),
                result.review.selected_bytes()
            ));
            for (index, candidate) in result.review.candidates.iter().enumerate() {
                ui.checkbox(
                    &mut result.review.selected[index],
                    format!(
                        "{} · {} bayt",
                        candidate.relative_path.display(),
                        candidate.identity.size
                    ),
                );
            }
            ui.label("Geçmiş ve çerezler seçili değildir.");
            if let Some(report) = &self.report {
                ui.label(format!(
                    "Çöp Sepeti: {} taşındı, {} başarısız.",
                    report.moved, report.failed
                ));
            }
            if ui.button("Seçilenleri temizle").clicked() && result.review.selected_count() > 0 {
                self.confirm = true;
            }
        }
        if self.confirm {
            egui::Window::new("Temizlemeyi onayla")
                .collapsible(false)
                .show(ui.ctx(), |ui| {
                    ui.label(format!(
                        "{} dosya, {} bayt Çöp Sepeti'ne taşınacak.",
                        self.result
                            .as_ref()
                            .map_or(0, |r| r.review.selected_count()),
                        self.result
                            .as_ref()
                            .map_or(0, |r| r.review.selected_bytes())
                    ));
                    ui.label("Tarayıcı geçmişi ve çerezleri etkilenmez.");
                    ui.horizontal(|ui| {
                        if ui.button("İptal").clicked() {
                            self.confirm = false;
                        }
                        if ui.button("Onayla ve Çöp Sepeti'ne taşı").clicked() {
                            if let Some(result) = &mut self.result {
                                result.review.confirmed = true;
                                self.report = result.home.as_deref().and_then(|home| {
                                    cleanup::move_selected(
                                        home,
                                        &result.review,
                                        &mut SystemTrash::default(),
                                    )
                                    .ok()
                                });
                            }
                            self.confirm = false;
                        }
                    });
                });
        }
    }

    fn start_scan(&mut self) {
        let (sender, receiver) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let config = ScanConfig::for_home(
            home,
            Duration::from_secs(30 * 24 * 60 * 60),
            SystemTime::now(),
        );
        std::thread::spawn(move || {
            let result = scanner::scan(&config, &worker_cancelled, |event| {
                let _ = sender.send(event);
            });
            let _ = sender.send(ScanEvent::Finished(result));
        });
        self.receiver = Some(receiver);
        self.cancelled = Some(cancelled);
    }
}
