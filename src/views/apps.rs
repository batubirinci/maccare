use std::{
    io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver},
    },
    time::Duration,
};

use cap_std::fs::{Dir, MetadataExt};
use eframe::egui;

use crate::{
    cleanup::{self, AppCleanupPlan, CleanupReport, SystemTrash},
    icons::Glyph,
    model::Destination,
    motion,
    persistence::{LocalStore, OperationKind},
    scanner::{self, apps::AppScanResult, selected::SelectedRoot},
    theme,
    views::common,
};

/// CCleaner-style app listing filters. "Unused apps" is deliberately absent:
/// macOS offers no reliable public last-use API (diagnosed in the parity spec).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AppFilter {
    #[default]
    All,
    Large,
}

impl AppFilter {
    pub const fn title(self) -> &'static str {
        match self {
            Self::All => "Tümü",
            Self::Large => "Büyük uygulamalar",
        }
    }
}

/// Order app bundles for display under the current filter and sort.
pub fn app_order(
    bundles: &[scanner::apps::AppBundle],
    filter: AppFilter,
    large_threshold_bytes: u64,
    sort: crate::views::common::SortKey,
) -> Vec<usize> {
    let mut order: Vec<usize> = (0..bundles.len())
        .filter(|index| match filter {
            AppFilter::All => true,
            AppFilter::Large => bundles[*index].logical_bytes >= large_threshold_bytes,
        })
        .collect();
    match sort {
        crate::views::common::SortKey::Name => {
            order.sort_by(|a, b| bundles[*a].relative_path.cmp(&bundles[*b].relative_path))
        }
        crate::views::common::SortKey::Size => {
            order.sort_by(|a, b| bundles[*b].logical_bytes.cmp(&bundles[*a].logical_bytes))
        }
        crate::views::common::SortKey::Modified => {
            order.sort_by(|a, b| bundles[*b].modified.cmp(&bundles[*a].modified))
        }
    }
    order
}

#[derive(Default)]
pub struct AppsView {
    pub result: Option<AppScanResult>,
    pub report: Option<CleanupReport>,
    pub error: Option<String>,
    pub confirm: bool,
    pub cleanup_available: bool,
    pub large_app_bytes: u64,
    app_filter: AppFilter,
    app_sort: crate::views::common::SortKey,
    home_path: Option<PathBuf>,
    statistics_store: Option<LocalStore>,
    pending_plan: Option<AppCleanupPlan>,
    scan_receiver: Option<Receiver<AppScanResult>>,
    cleanup_receiver: Option<Receiver<io::Result<CleanupReport>>>,
    cancelled: Option<Arc<AtomicBool>>,
    progress: Arc<AtomicUsize>,
}

impl AppsView {
    /// Configure a home used only after the user asks to inventory or remove apps.
    pub fn configure_home(&mut self, home: PathBuf, store: Option<LocalStore>) {
        self.home_path = Some(home);
        self.statistics_store = store;
    }

    /// Start inventory only after a user chooses an Applications folder.
    pub fn start_scan_path(&mut self, path: &Path) -> io::Result<()> {
        if self.scan_receiver.is_some() || self.cleanup_receiver.is_some() {
            return Err(io::Error::new(io::ErrorKind::WouldBlock, "worker active"));
        }
        let root = SelectedRoot::open(path)?;
        self.cleanup_available = self.verified_home(&root).is_ok();
        self.error = (!self.cleanup_available).then(|| {
            "Bu klasör yalnız analiz edilebilir; doğrulanmış aynı disk Çöp Sepeti yok.".to_owned()
        });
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
        self.cancel_confirmation();
        Ok(())
    }

    fn verified_home(&self, root: &SelectedRoot) -> io::Result<Dir> {
        let path = self
            .home_path
            .as_ref()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME unavailable"))?;
        let home = scanner::open_verified_home(path)?;
        let home_device = home.metadata(".")?.dev();
        let trash = home.symlink_metadata(".Trash")?;
        if root.device != home_device
            || trash.file_type().is_symlink()
            || !trash.is_dir()
            || trash.dev() != home_device
        {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "same-device Trash unavailable",
            ));
        }
        let opened = home.open_dir(".Trash")?.metadata(".")?;
        if opened.dev() != trash.dev() || opened.ino() != trash.ino() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Trash changed while opening",
            ));
        }
        Ok(home)
    }

    /// Change one reviewed bundle and invalidate any prior confirmation.
    pub fn set_selected(&mut self, index: usize, selected: bool) -> io::Result<()> {
        let result = self
            .result
            .as_mut()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no inventory"))?;
        if !self.cleanup_available || result.cancelled {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "analysis only"));
        }
        let slot = result
            .selected
            .get_mut(index)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid bundle index"))?;
        if *slot != selected {
            *slot = selected;
            self.cancel_confirmation();
        }
        Ok(())
    }

    /// Freeze the exact bundle identities before final confirmation.
    pub fn prepare_confirmation(&mut self) -> io::Result<()> {
        let result = self
            .result
            .as_ref()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no inventory"))?;
        if !self.cleanup_available || result.cancelled || self.scan_receiver.is_some() {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "analysis only"));
        }
        let bundles = result
            .bundles
            .iter()
            .zip(&result.selected)
            .filter_map(|(bundle, selected)| selected.then_some(bundle.clone()))
            .collect::<Vec<_>>();
        if bundles.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "choose an app first",
            ));
        }
        self.pending_plan = Some(AppCleanupPlan {
            bundles,
            confirmed: false,
        });
        self.confirm = true;
        Ok(())
    }

    pub fn cancel_confirmation(&mut self) {
        self.confirm = false;
        self.pending_plan = None;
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
                    self.finish_cleanup();
                }
                Ok(Err(error)) => {
                    self.error = Some(error.to_string());
                    self.finish_cleanup();
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error =
                        Some("Taşıma işçisi kesildi; Çöp Sepeti'ni denetleyin.".to_owned());
                    self.finish_cleanup();
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    fn finish_cleanup(&mut self) {
        self.result = None;
        self.cleanup_receiver = None;
        self.cancelled = None;
        self.cancel_confirmation();
    }

    pub fn cancel(&self) {
        if let Some(cancelled) = &self.cancelled {
            cancelled.store(true, Ordering::Relaxed);
        }
    }

    fn start_cleanup(&mut self) -> io::Result<()> {
        if self.cleanup_receiver.is_some() || self.scan_receiver.is_some() || !self.confirm {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "confirmation required",
            ));
        }
        let root = self
            .result
            .as_ref()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no inventory"))?
            .root
            .clone();
        let home = self.verified_home(&root)?;
        let home_path = self
            .home_path
            .clone()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME unavailable"))?;
        let mut plan = self
            .pending_plan
            .take()
            .ok_or_else(|| io::Error::new(io::ErrorKind::PermissionDenied, "review expired"))?;
        plan.confirmed = true;
        let statistics_store = self.statistics_store.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let progress = Arc::new(AtomicUsize::new(0));
        let worker_progress = Arc::clone(&progress);
        std::thread::spawn(move || {
            let report = cleanup::move_app_plan_with_policy(
                &home,
                &root,
                &plan,
                &worker_cancelled,
                |count| worker_progress.store(count, Ordering::Relaxed),
                &|app| LocalStore::exclusion_rules(&home_path).require_app(app),
                &mut SystemTrash::default(),
            );
            if let (Ok(report), Some(store)) = (&report, statistics_store) {
                let sizes = plan
                    .bundles
                    .iter()
                    .zip(&report.outcomes)
                    .filter_map(|(bundle, outcome)| {
                        outcome.1.is_ok().then_some(bundle.logical_bytes)
                    })
                    .collect::<Vec<_>>();
                let _ = store.record_success_batch_with_category(
                    OperationKind::Application,
                    crate::persistence::StatsCategory::Application,
                    &sizes,
                );
            }
            let _ = sender.send(report);
        });
        self.cleanup_receiver = Some(receiver);
        self.cancelled = Some(cancelled);
        self.progress = progress;
        self.confirm = false;
        Ok(())
    }

    /// Keep the full failed path and recovery location in the accessible result.
    pub fn format_outcome(path: &Path, outcome: &Result<(), String>) -> String {
        match outcome {
            Ok(()) => format!("Taşındı: {}", path.display()),
            Err(error) => format!("Taşınamadı: {} · {error}", path.display()),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.poll();
        let is_dark = ui.visuals().dark_mode;
        common::hero_header(
            ui,
            Destination::Applications,
            Destination::Applications.title(),
            Destination::Applications.introduction(),
            is_dark,
        );
        ui.add_space(14.0);

        if self.result.is_none()
            && self.report.is_none()
            && self.scan_receiver.is_none()
            && self.cleanup_receiver.is_none()
            && self.pending_plan.is_none()
        {
            theme::card_show(ui, |ui| {
                let card_title_resp = ui.label(
                    egui::RichText::new("Uygulama Taraması Başlatın")
                        .strong()
                        .size(16.0),
                );
                card_title_resp.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Label,
                        ui.is_enabled(),
                        "Uygulama Taraması Başlatın".to_string(),
                    )
                });
                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new(
                        "Yüklü uygulamaları, paket boyutlarını ve gereksiz bileşenleri tespit edin.",
                    )
                    .size(12.0)
                    .color(theme::muted()),
                );
            });
            ui.add_space(10.0);

            let is_compact = ui.available_width() < 560.0;
            let cols = if is_compact { 1 } else { 2 };
            ui.columns(cols, |col_uis| {
                if common::location_card(
                    &mut col_uis[0],
                    Glyph::Rocket,
                    theme::coral(),
                    "Sistem Uygulamaları",
                    "Tüm kullanıcılar için yüklü olan ana uygulamalar (/Applications).",
                    "Sistem Uygulamaları (/Applications)",
                ) {
                    let _ = self.start_scan_path(Path::new("/Applications"));
                }
                let target_col = if cols > 1 {
                    &mut col_uis[1]
                } else {
                    &mut col_uis[0]
                };
                if common::location_card(
                    target_col,
                    Glyph::Folder,
                    theme::mint(),
                    "Kullanıcı Uygulamaları",
                    "Yalnızca bu kullanıcı hesabına özel kurulu uygulamalar (~/Applications).",
                    "Kullanıcı Uygulamaları (~/Applications)",
                ) && let Some(home) = std::env::var_os("HOME")
                {
                    let user_apps = PathBuf::from(home).join("Applications");
                    if user_apps.exists() {
                        let _ = self.start_scan_path(&user_apps);
                    }
                }
            });
            ui.add_space(10.0);
            let picker_enabled = self.scan_receiver.is_none() && self.cleanup_receiver.is_none();
            if common::custom_folder_card(
                ui,
                "Özel Uygulama Klasörü Seçin",
                "Harici disk veya özel bir dizindeki .app paketlerini inceleyin.",
                "Uygulamalar klasörünü seç",
                picker_enabled,
            ) && let Some(path) = rfd::FileDialog::new().pick_folder()
                && let Err(error) = self.start_scan_path(&path)
            {
                self.error = Some(error.to_string());
            }

            ui.add_space(14.0);

            common::info_box(
                ui,
                "Güvenli Uygulama Kaldırma",
                "Yalnızca seçtiğiniz .app paketleri Mac Çöp Sepeti'ne taşınır. Kalıcı silme yapılmaz; dilediğiniz zaman Çöp Sepeti'nden geri yükleyebilirsiniz.",
                false,
            );
        }

        if self.scan_receiver.is_some() || self.cleanup_receiver.is_some() {
            ui.horizontal(|ui| {
                motion::spinner(ui, 16.0, theme::accent());
                ui.label(format!(
                    "İşleniyor: {} öğe",
                    self.progress.load(Ordering::Relaxed)
                ));
            });
            if ui.button("İptal et").clicked() {
                self.cancel();
            }
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if let Some(error) = &self.error {
            ui.label(error);
        }
        if let Some(report) = &self.report {
            ui.label(format!(
                "Taşınan: {} · Hata: {} · İptal: {}",
                report.moved, report.failed, report.cancelled
            ));
            egui::ScrollArea::vertical()
                .id_salt("app-outcomes")
                .max_height(220.0)
                .show_rows(ui, 32.0, report.outcomes.len(), |ui, rows| {
                    for row in rows {
                        let (path, outcome) = &report.outcomes[row];
                        let full = Self::format_outcome(path, outcome);
                        ui.add(
                            egui::Label::new(
                                super::quick_clean::QuickCleanView::single_line_preview(&full, 48),
                            )
                            .wrap_mode(egui::TextWrapMode::Truncate),
                        )
                        .on_hover_text(&full)
                        .widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Label,
                                ui.is_enabled(),
                                full.clone(),
                            )
                        });
                    }
                });
        }
        self.show_inventory(ui);
        if self.confirm {
            egui::Window::new("Uygulamaları taşımayı onayla")
                .collapsible(false)
                .show(ui.ctx(), |ui| {
                    if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                        self.cancel_confirmation();
                        ui.ctx().request_repaint();
                    }
                    let count = self
                        .pending_plan
                        .as_ref()
                        .map_or(0, |plan| plan.bundles.len());
                    ui.label(format!(
                        "{count} uygulama bütünüyle Çöp Sepeti'ne taşınacak."
                    ));
                    if ui.button("İptal").clicked() {
                        self.cancel_confirmation();
                    }
                    if ui.button("Onayla ve Çöp Sepeti'ne taşı").clicked()
                        && let Err(error) = self.start_cleanup()
                    {
                        self.error = Some(error.to_string());
                        self.finish_cleanup();
                    }
                });
        }
    }

    fn show_inventory(&mut self, ui: &mut egui::Ui) {
        let Some(result) = &mut self.result else {
            return;
        };
        ui.label(format!(
            "{} uygulama bulundu · {} öğe incelendi",
            result.bundles.len(),
            result.inspected
        ));
        if result.cancelled {
            ui.label("Tarama iptal edildi; boyut tahminleri eksik olabilir.");
        }
        for issue in &result.issues {
            ui.label(issue);
        }
        theme::card_show(ui, |ui| {
            ui.label(
                egui::RichText::new("Uygulama Filtreleri")
                    .strong()
                    .size(14.0),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for filter in [AppFilter::All, AppFilter::Large] {
                    let active = self.app_filter == filter;
                    if ui
                        .add(egui::Button::new(
                            egui::RichText::new(filter.title())
                                .size(12.0)
                                .strong()
                                .color(if active {
                                    egui::Color32::WHITE
                                } else {
                                    theme::text()
                                }),
                        ))
                        .clicked()
                    {
                        self.app_filter = filter;
                    }
                }
            });
            ui.add_space(4.0);
            common::sort_selector(ui, &mut self.app_sort);
        });
        ui.add_space(10.0);
        let order = app_order(
            &result.bundles,
            self.app_filter,
            self.large_app_bytes,
            self.app_sort,
        );
        if order.is_empty() {
            ui.label("Bu filtrede uygulama yok.");
        }
        let mut changed = Vec::new();
        let bundles = &result.bundles;
        let selected = &mut result.selected;
        egui::ScrollArea::vertical()
            .id_salt("app-bundles")
            .max_height(300.0)
            .show_rows(ui, 30.0, order.len(), |ui, rows| {
                for row in rows {
                    let index = order[row];
                    let bundle = &bundles[index];
                    let completeness = if bundle.complete {
                        ""
                    } else {
                        " · eksik tahmin"
                    };
                    let full = format!(
                        "{} · yaklaşık {} bayt{completeness}",
                        bundle.relative_path.display(),
                        bundle.logical_bytes
                    );
                    let mut row_selected = selected[index];
                    let response = ui
                        .add_enabled(
                            self.cleanup_available
                                && !self.confirm
                                && !result.cancelled
                                && self.cleanup_receiver.is_none(),
                            egui::Checkbox::new(
                                &mut row_selected,
                                super::quick_clean::QuickCleanView::single_line_preview(&full, 48),
                            ),
                        )
                        .on_hover_text(&full);
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::Checkbox,
                            ui.is_enabled(),
                            row_selected,
                            full.clone(),
                        )
                    });
                    if response.changed() {
                        changed.push((index, row_selected));
                    }
                }
            });
        for (index, selected) in changed {
            let _ = self.set_selected(index, selected);
        }
        if !self.cleanup_available {
            ui.label("Yalnız analiz: bu diskte güvenli Çöp Sepeti taşıması kullanılamıyor.");
        }
        let count = self.result.as_ref().map_or(0, |result| {
            result.selected.iter().filter(|selected| **selected).count()
        });
        if ui
            .add_enabled(
                self.cleanup_available && !self.confirm && count > 0,
                egui::Button::new("Seçili uygulamaları incele"),
            )
            .clicked()
            && let Err(error) = self.prepare_confirmation()
        {
            self.error = Some(error.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{path::Path, time::Duration};

    use super::AppsView;

    fn applications_root(home: &Path) -> std::path::PathBuf {
        let applications = home.join("Applications");
        std::fs::create_dir_all(applications.join("Alpha.app/Contents")).unwrap();
        std::fs::write(applications.join("Alpha.app/Contents/file"), b"alpha").unwrap();
        std::fs::create_dir_all(applications.join("Beta.app/Contents")).unwrap();
        std::fs::write(applications.join("Beta.app/Contents/file"), b"beta").unwrap();
        applications
    }

    fn index_of(view: &AppsView, name: &str) -> usize {
        view.result
            .as_ref()
            .unwrap()
            .bundles
            .iter()
            .position(|bundle| bundle.relative_path == Path::new(name))
            .expect("bundle present")
    }

    fn wait_for_scan(view: &mut AppsView) {
        for _ in 0..400 {
            view.poll();
            if view.result.is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("app inventory did not arrive");
    }

    fn wait_for_report(view: &mut AppsView) {
        for _ in 0..800 {
            view.poll();
            if view.report.is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("app cleanup report did not arrive");
    }

    #[test]
    fn selection_change_clears_the_frozen_confirmation() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().canonicalize().unwrap();
        std::fs::create_dir(home.join(".Trash")).unwrap();
        let applications = applications_root(&home);
        let mut view = AppsView::default();
        view.configure_home(home.clone(), None);
        view.start_scan_path(&applications).unwrap();
        wait_for_scan(&mut view);
        assert!(view.cleanup_available);
        let alpha = index_of(&view, "Alpha.app");
        let beta = index_of(&view, "Beta.app");
        view.set_selected(alpha, true).unwrap();
        view.prepare_confirmation().unwrap();
        assert!(view.confirm);
        assert_eq!(
            view.pending_plan.as_ref().unwrap().bundles[0].relative_path,
            Path::new("Alpha.app")
        );
        // Switching the selection must drop the frozen plan and its confirmation.
        view.set_selected(alpha, false).unwrap();
        view.set_selected(beta, true).unwrap();
        assert!(!view.confirm);
        assert!(view.pending_plan.is_none());
        assert!(
            view.start_cleanup().is_err(),
            "a stale confirmation must not start cleanup"
        );
        // Only a fresh confirmation for the new selection can move Beta.
        view.prepare_confirmation().unwrap();
        view.start_cleanup().unwrap();
        wait_for_report(&mut view);
        let report = view.report.as_ref().expect("cleanup report");
        assert_eq!(report.moved, 1);
        assert!(!home.join("Applications/Beta.app").exists());
        assert!(home.join("Applications/Alpha.app").exists());
    }

    #[test]
    fn missing_verified_trash_keeps_apps_analysis_only() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().canonicalize().unwrap();
        let applications = applications_root(&home);
        let mut view = AppsView::default();
        view.configure_home(home.clone(), None);
        view.start_scan_path(&applications).unwrap();
        wait_for_scan(&mut view);
        assert!(!view.cleanup_available);
        assert!(
            view.error
                .as_deref()
                .unwrap_or_default()
                .contains("yalnız analiz")
        );
        assert!(view.set_selected(0, true).is_err());
        assert!(view.prepare_confirmation().is_err());
        // Even a forged confirmation cannot bypass the missing Trash check.
        view.confirm = true;
        assert!(view.start_cleanup().is_err());
        assert!(home.join("Applications/Alpha.app").exists());
        assert!(home.join("Applications/Beta.app").exists());
    }
}
