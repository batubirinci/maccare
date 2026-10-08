use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::AtomicBool,
        atomic::AtomicUsize,
        mpsc::{self, Receiver},
    },
    time::{Duration, SystemTime},
};

use eframe::egui;

use crate::{
    cleanup::{self, SystemTrash},
    model::CleanCategory,
    persistence::{LocalStore, OperationKind},
    scanner::{self, ScanConfig, ScanEvent, ScanResult},
};

#[derive(Clone, Default)]
pub struct ScanProgress(Arc<AtomicUsize>);

impl ScanProgress {
    pub fn publish(&self, inspected: usize) {
        if inspected == 1 || inspected.is_multiple_of(64) {
            self.0
                .store(inspected, std::sync::atomic::Ordering::Relaxed);
        }
    }
    pub fn current(&self) -> usize {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }
}

pub struct QuickCleanView {
    pub(crate) receiver: Option<Receiver<ScanEvent>>,
    pub(crate) cancelled: Option<Arc<AtomicBool>>,
    pub(crate) result: Option<ScanResult>,
    pub(crate) progress: ScanProgress,
    pub(crate) inspected: usize,
    pub(crate) last_poll_count: usize,
    pub(crate) confirm: bool,
    pub(crate) report: Option<cleanup::CleanupReport>,
    pub age_days: u32,
    pub statistics_store: Option<LocalStore>,
}

impl Default for QuickCleanView {
    fn default() -> Self {
        Self {
            receiver: None,
            cancelled: None,
            result: None,
            progress: ScanProgress::default(),
            inspected: 0,
            last_poll_count: 0,
            confirm: false,
            report: None,
            age_days: 30,
            statistics_store: None,
        }
    }
}

impl QuickCleanView {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.poll_scan_result();
        ui.label("Tarayıcı geçmişi ve çerezler taranmaz; oturumları etkileyebilir.");
        if self.receiver.is_none() && self.result.is_none() {
            if ui.button("Taramayı başlat").clicked() {
                self.start_scan();
            }
            return;
        }
        if self.receiver.is_some() {
            self.inspected = self.progress.current();
            ui.label(format!("Taranan öğe: {}", self.inspected));
            if ui.button("Taramayı iptal et").clicked()
                && let Some(flag) = &self.cancelled
            {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            ui.ctx().request_repaint();
            return;
        }
        if let Some(result) = &mut self.result {
            if result.cancelled {
                ui.label("Tarama iptal edildi.");
                if ui.button("Yeniden tara").clicked() {
                    self.reset_for_new_scan();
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
            egui::ScrollArea::vertical()
                .id_salt("quick-clean-candidates")
                .max_height(260.0)
                .show_rows(
                    ui,
                    30.0,
                    result.review.candidates.len(),
                    |ui, visible_rows| {
                        for index in visible_rows {
                            let candidate = &result.review.candidates[index];
                            let full_label = format!(
                                "{} · {} bayt",
                                Self::candidate_display_path(candidate).display(),
                                candidate.identity.size
                            );
                            ui.scope(|ui| {
                                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                let response = ui
                                    .checkbox(
                                        &mut result.review.selected[index],
                                        Self::single_line_preview(&full_label, 38),
                                    )
                                    .on_hover_text(&full_label);
                                let checked = result.review.selected[index];
                                response.widget_info(|| {
                                    egui::WidgetInfo::selected(
                                        egui::WidgetType::Checkbox,
                                        ui.is_enabled(),
                                        checked,
                                        full_label.clone(),
                                    )
                                });
                            });
                        }
                    },
                );
            ui.label("Geçmiş ve çerezler seçili değildir.");
            if let Some(report) = &self.report {
                ui.label(format!(
                    "Çöp Sepeti: {} taşındı, {} başarısız.",
                    report.moved, report.failed
                ));
                ui.label(format!("Dosya sonuçları ({})", report.outcomes.len()));
                egui::ScrollArea::vertical()
                    .id_salt("quick-clean-outcomes")
                    .max_height(220.0)
                    .show_rows(ui, 36.0, report.outcomes.len(), |ui, visible_rows| {
                        for row in visible_rows {
                            let (path, outcome) = &report.outcomes[row];
                            let full_label = Self::format_outcome(path, outcome);
                            ui.add(
                                egui::Label::new(Self::single_line_preview(&full_label, 42))
                                    .wrap_mode(egui::TextWrapMode::Truncate),
                            )
                            .on_hover_text(&full_label)
                            .widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::WidgetType::Label,
                                    ui.is_enabled(),
                                    full_label.clone(),
                                )
                            });
                        }
                    });
            }
            if ui.button("Seçilenleri temizle").clicked() && result.review.selected_count() > 0 {
                self.confirm = true;
            }
            if ui.button("Yeni tarama").clicked() {
                self.reset_for_new_scan();
                self.start_scan();
                return;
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
                                if let (Some(report), Some(store)) =
                                    (&self.report, &self.statistics_store)
                                {
                                    let enabled =
                                        store.load_preferences().value.keep_local_statistics;
                                    for (candidate, outcome) in result
                                        .review
                                        .candidates
                                        .iter()
                                        .zip(&result.review.selected)
                                        .filter_map(|(candidate, selected)| {
                                            selected.then_some(candidate)
                                        })
                                        .zip(&report.outcomes)
                                    {
                                        if outcome.1.is_ok() {
                                            let _ = store.record_success(
                                                OperationKind::QuickClean,
                                                candidate.identity.size,
                                                enabled,
                                            );
                                        }
                                    }
                                }
                            }
                            self.confirm = false;
                        }
                    });
                });
        }
    }

    fn start_scan(&mut self) {
        let (sender, receiver) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        self.progress = ScanProgress::default();
        let worker_progress = self.progress.clone();
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let config = ScanConfig::for_home(
            home,
            Duration::from_secs(u64::from(self.age_days) * 24 * 60 * 60),
            SystemTime::now(),
        );
        std::thread::spawn(move || {
            let result = scanner::scan(&config, &worker_cancelled, |event| {
                if let scanner::ScanEvent::Progress { inspected } = event {
                    worker_progress.publish(inspected);
                }
            });
            let _ = sender.send(ScanEvent::Finished(result));
        });
        self.receiver = Some(receiver);
        self.cancelled = Some(cancelled);
    }

    pub(crate) fn poll_scan_result(&mut self) {
        self.last_poll_count = 0;
        let result = self
            .receiver
            .as_ref()
            .and_then(|receiver| receiver.try_recv().ok())
            .and_then(|event| match event {
                ScanEvent::Finished(result) => Some(result),
                ScanEvent::Progress { .. } => None,
            });
        if let Some(result) = result {
            self.last_poll_count = 1;
            self.result = Some(result);
            self.receiver = None;
            self.cancelled = None;
        }
    }

    pub(crate) fn reset_for_new_scan(&mut self) {
        self.receiver = None;
        self.cancelled = None;
        self.result = None;
        self.report = None;
        self.confirm = false;
        self.inspected = 0;
        self.last_poll_count = 0;
        self.progress = ScanProgress::default();
    }

    pub fn format_outcome(path: &std::path::Path, outcome: &Result<(), String>) -> String {
        match outcome {
            Ok(()) => format!("Çöp Sepeti'ne taşındı: {}", path.display()),
            Err(error) => format!("Taşınamadı: {} · {error}", path.display()),
        }
    }

    fn candidate_display_path(candidate: &scanner::FileCandidate) -> PathBuf {
        Self::display_rooted_path(candidate.root, &candidate.relative_path)
    }

    pub(crate) fn single_line_preview(text: &str, max_chars: usize) -> String {
        let single_line = text
            .chars()
            .map(|character| match character {
                '\n' | '\r' | '\t' | '\u{2028}' | '\u{2029}' => ' ',
                _ if character.is_control() => ' ',
                _ => character,
            })
            .collect::<String>();
        let mut characters = single_line.chars();
        let preview = characters.by_ref().take(max_chars).collect::<String>();
        if characters.next().is_some() {
            let mut truncated = preview
                .chars()
                .take(max_chars.saturating_sub(1))
                .collect::<String>();
            truncated.push('…');
            truncated
        } else {
            preview
        }
    }

    fn display_rooted_path(
        root_kind: scanner::roots::RootKind,
        relative_path: &std::path::Path,
    ) -> PathBuf {
        let root = match root_kind {
            scanner::roots::RootKind::Caches => "~/Library/Caches",
            scanner::roots::RootKind::Logs => "~/Library/Logs",
        };
        PathBuf::from(root).join(relative_path)
    }
}
