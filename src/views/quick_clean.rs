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
    charts,
    cleanup::{self, SystemTrash},
    illustration,
    model::CleanCategory,
    motion,
    persistence::{LocalStore, OperationKind},
    scanner::{self, ScanConfig, ScanEvent, ScanResult},
    theme,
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
    pub(crate) cleanup_receiver: Option<Receiver<std::io::Result<cleanup::CleanupReport>>>,
    pub(crate) cleanup_error: Option<String>,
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
            cleanup_receiver: None,
            cleanup_error: None,
            age_days: 30,
            statistics_store: None,
        }
    }
}

impl QuickCleanView {
    pub fn show(&mut self, ui: &mut egui::Ui, time_seconds: f32, reduce_motion: bool) {
        let is_dark = ui.visuals().dark_mode;
        crate::views::common::hero_header(
            ui,
            crate::model::Destination::QuickClean,
            crate::model::Destination::QuickClean.title(),
            crate::model::Destination::QuickClean.introduction(),
            is_dark,
        );
        ui.add_space(14.0);
        self.poll_scan_result();
        self.poll_cleanup_result();
        if self.cleanup_receiver.is_some() {
            ui.label("Seçili dosyalar Çöp Sepeti'ne taşınıyor…");
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if let Some(error) = &self.cleanup_error {
            ui.label(error);
        }
        if self.receiver.is_none() && self.result.is_none() {
            let is_compact = ui.available_width() < 560.0;
            let cols = if is_compact { 1 } else { 3 };
            ui.columns(cols, |col_uis| {
                theme::card().show(&mut col_uis[0], |ui| {
                    ui.label(egui::RichText::new("🧹").size(22.0));
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new("Sistem Önbellekleri")
                            .strong()
                            .size(14.0),
                    );
                    ui.label(
                        egui::RichText::new("~/Library/Caches altındaki geçici dosyalar.")
                            .size(12.0)
                            .color(theme::muted()),
                    );
                    ui.add_space(6.0);
                    crate::views::common::status_pill(
                        ui,
                        "SEÇİLİ",
                        egui::Color32::from_rgb(78, 205, 196),
                        egui::Color32::from_rgb(20, 50, 45),
                    );
                });
                if cols > 1 {
                    theme::card().show(&mut col_uis[1], |ui| {
                        ui.label(egui::RichText::new("📄").size(22.0));
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new("Uygulama Günlükleri")
                                .strong()
                                .size(14.0),
                        );
                        ui.label(
                            egui::RichText::new("~/Library/Logs hata ve çalışma raporları.")
                                .size(12.0)
                                .color(theme::muted()),
                        );
                        ui.add_space(6.0);
                        crate::views::common::status_pill(
                            ui,
                            "SEÇİLİ",
                            egui::Color32::from_rgb(255, 195, 56),
                            egui::Color32::from_rgb(60, 45, 15),
                        );
                    });
                    theme::card().show(&mut col_uis[2], |ui| {
                        ui.label(egui::RichText::new("🌐").size(22.0));
                        ui.add_space(2.0);
                        ui.label(egui::RichText::new("Tarayıcı Verileri").strong().size(14.0));
                        ui.label(
                            egui::RichText::new("Gizlilik korumalı. Oturumlar taranmaz.")
                                .size(12.0)
                                .color(theme::muted()),
                        );
                        ui.add_space(6.0);
                        crate::views::common::status_pill(
                            ui,
                            "İSTEĞE BAĞLI",
                            egui::Color32::from_rgb(255, 107, 107),
                            egui::Color32::from_rgb(60, 20, 20),
                        );
                    });
                }
            });
            if is_compact {
                ui.add_space(8.0);
                theme::card().show(ui, |ui| {
                    ui.label(egui::RichText::new("📄").size(22.0));
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new("Uygulama Günlükleri")
                            .strong()
                            .size(14.0),
                    );
                    ui.label(
                        egui::RichText::new("~/Library/Logs hata ve çalışma raporları.")
                            .size(12.0)
                            .color(theme::muted()),
                    );
                    ui.add_space(6.0);
                    crate::views::common::status_pill(
                        ui,
                        "SEÇİLİ",
                        egui::Color32::from_rgb(255, 195, 56),
                        egui::Color32::from_rgb(60, 45, 15),
                    );
                });
                ui.add_space(8.0);
                theme::card().show(ui, |ui| {
                    ui.label(egui::RichText::new("🌐").size(22.0));
                    ui.add_space(2.0);
                    ui.label(egui::RichText::new("Tarayıcı Verileri").strong().size(14.0));
                    ui.label(
                        egui::RichText::new("Gizlilik korumalı. Oturumlar taranmaz.")
                            .size(12.0)
                            .color(theme::muted()),
                    );
                    ui.add_space(6.0);
                    crate::views::common::status_pill(
                        ui,
                        "İSTEĞE BAĞLI",
                        egui::Color32::from_rgb(255, 107, 107),
                        egui::Color32::from_rgb(60, 20, 20),
                    );
                });
            }
            ui.add_space(14.0);
            Self::draw_scene(
                ui,
                illustration::SceneId::Empty,
                0.0,
                time_seconds,
                reduce_motion,
                is_dark,
            );
            ui.add_space(14.0);
            theme::card().show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new("🛡️ Güvenli İşlem Garantisi").strong().size(14.0));
                            ui.label(
                                egui::RichText::new(
                                    "Taramalar sizin başlatmanızla çalışır. Sonuçları inceleyip seçmeden hiçbir dosya taşınmaz.",
                                )
                                .size(12.0)
                                .color(theme::muted()),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::views::common::primary_button(ui, "Taramayı başlat").clicked() {
                                self.start_scan();
                            }
                        });
                    });
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("Tarayıcı geçmişi ve çerezler taranmaz; oturumları etkileyebilir.")
                            .size(11.0)
                            .color(theme::muted()),
                    );
                });
            });
            return;
        }
        if self.receiver.is_some() {
            self.inspected = self.progress.current();
            let progress_val = (self.inspected as f32 / 1000.0).clamp(0.0, 1.0);
            Self::draw_scene(
                ui,
                illustration::SceneId::Scanning,
                progress_val,
                time_seconds,
                reduce_motion,
                is_dark,
            );
            ui.horizontal(|ui| {
                motion::spinner(ui, 16.0, theme::accent());
                ui.label(format!("Taranan öğe: {}", self.inspected));
            });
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
                Self::draw_scene(
                    ui,
                    illustration::SceneId::Empty,
                    0.0,
                    time_seconds,
                    reduce_motion,
                    is_dark,
                );
                ui.label("Tarama iptal edildi.");
                if ui.button("Yeniden tara").clicked() {
                    self.reset_for_new_scan();
                    self.start_scan();
                }
                return;
            }

            let mut category_sums = [0u64; CleanCategory::ALL.len()];
            let mut category_counts = [0usize; CleanCategory::ALL.len()];
            for candidate in &result.review.candidates {
                let idx = candidate.category as usize;
                if idx < category_sums.len() {
                    category_sums[idx] += candidate.identity.size;
                    category_counts[idx] += 1;
                }
            }

            if self.report.is_some() {
                Self::draw_scene(
                    ui,
                    illustration::SceneId::Cleaned,
                    1.0,
                    time_seconds,
                    reduce_motion,
                    is_dark,
                );
            } else if result.candidates.is_empty() {
                Self::draw_scene(
                    ui,
                    illustration::SceneId::Empty,
                    0.0,
                    time_seconds,
                    reduce_motion,
                    is_dark,
                );
            } else {
                Self::draw_scene(
                    ui,
                    illustration::SceneId::Results,
                    1.0,
                    time_seconds,
                    reduce_motion,
                    is_dark,
                );
                let categories: Vec<(CleanCategory, u64)> = CleanCategory::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(i, cat)| (cat, category_sums[i]))
                    .collect();
                let total_bytes: u64 = category_sums.iter().sum();
                let bar_width = (ui.available_width() - 8.0).max(100.0);
                let (bar_rect, bar_resp) =
                    ui.allocate_exact_size(egui::vec2(bar_width, 16.0), egui::Sense::hover());
                bar_resp.on_hover_text("Temizlenebilir alan kategori dağılımı");
                charts::cleanable_bar(ui, bar_rect, &categories, total_bytes);
                ui.add_space(8.0);
            }

            for (idx, category) in CleanCategory::ALL.iter().enumerate() {
                let count = category_counts[idx];
                let mut selected = result.review.category_selected(*category);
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
                    result.review.set_category_selected(*category, selected);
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
            if ui
                .add_enabled(
                    self.cleanup_receiver.is_none() && self.report.is_none(),
                    egui::Button::new("Seçilenleri temizle"),
                )
                .clicked()
                && result.review.selected_count() > 0
            {
                self.confirm = true;
            }
            if ui
                .add_enabled(
                    self.cleanup_receiver.is_none(),
                    egui::Button::new("Yeni tarama"),
                )
                .clicked()
            {
                self.reset_for_new_scan();
                self.start_scan();
                return;
            }
        }
        if self.confirm {
            egui::Window::new("Temizlemeyi onayla")
                .collapsible(false)
                .show(ui.ctx(), |ui| {
                    if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                        self.confirm = false;
                        ui.ctx().request_repaint();
                    }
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
                                if let Some(home) = &result.home {
                                    let home = Arc::clone(home);
                                    let review = result.review.clone();
                                    let store = self.statistics_store.clone();
                                    let (sender, receiver) = mpsc::sync_channel(1);
                                    std::thread::spawn(move || {
                                        let report = cleanup::move_selected(
                                            &home,
                                            &review,
                                            &mut SystemTrash::default(),
                                        );
                                        if let (Ok(report), Some(store)) = (&report, store) {
                                            let sizes = review
                                                .candidates
                                                .iter()
                                                .zip(&review.selected)
                                                .filter_map(|(candidate, selected)| {
                                                    selected.then_some(candidate.identity.size)
                                                })
                                                .zip(&report.outcomes)
                                                .filter_map(|(size, outcome)| {
                                                    outcome.1.is_ok().then_some(size)
                                                })
                                                .collect::<Vec<_>>();
                                            let _ = store.record_success_batch(
                                                OperationKind::QuickClean,
                                                &sizes,
                                            );
                                        }
                                        let _ = sender.send(report);
                                    });
                                    self.cleanup_receiver = Some(receiver);
                                }
                            }
                            self.confirm = false;
                        }
                    });
                });
        }
    }

    fn poll_cleanup_result(&mut self) {
        if let Some(receiver) = &self.cleanup_receiver {
            match receiver.try_recv() {
                Ok(Ok(report)) => {
                    self.report = Some(report);
                    self.cleanup_receiver = None;
                }
                Ok(Err(error)) => {
                    self.cleanup_error = Some(error.to_string());
                    self.cleanup_receiver = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.cleanup_error =
                        Some("Taşıma işçisi kesildi; Çöp Sepeti'ni denetleyin.".to_owned());
                    self.cleanup_receiver = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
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

    fn draw_scene(
        ui: &mut egui::Ui,
        scene: illustration::SceneId,
        progress: f32,
        time_seconds: f32,
        reduce_motion: bool,
        is_dark: bool,
    ) {
        let ill_height = if ui.available_width() < 560.0 {
            130.0
        } else {
            160.0
        };
        let ill_width = ui.available_width().min(380.0);
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ill_width, ill_height), egui::Sense::hover());
        illustration::draw(
            ui,
            rect,
            illustration::Illustration::Scene(scene),
            progress,
            time_seconds,
            reduce_motion,
            is_dark,
        );
        ui.add_space(8.0);
    }
}
