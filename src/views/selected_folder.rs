use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    time::{Duration, SystemTime},
};

use cap_std::fs::MetadataExt;
use eframe::egui;

use crate::{
    cleanup::{
        self, CleanupReport, SelectedCleanupGroup, SelectedCleanupPlan, SelectedTrashBackend,
        SystemTrash,
    },
    icons::Glyph,
    model::Destination,
    motion,
    persistence::{LocalStore, OperationKind},
    scanner::{
        self,
        duplicates::DuplicateResult,
        photos::PhotoResult,
        selected::{ClutterResult, SelectedRoot},
    },
    theme,
    views::common,
};

#[derive(Clone, Copy, Debug, Default)]
pub enum FolderMode {
    #[default]
    Duplicates,
    Photos,
    Clutter,
}

pub enum FolderResult {
    Duplicates(DuplicateResult),
    Photos(PhotoResult),
    Clutter(ClutterResult),
}

impl FolderResult {
    fn root(&self) -> &SelectedRoot {
        match self {
            Self::Duplicates(value) => &value.root,
            Self::Photos(value) => &value.root,
            Self::Clutter(value) => &value.root,
        }
    }
    fn issues(&self) -> &[String] {
        match self {
            Self::Duplicates(value) => &value.issues,
            Self::Photos(value) => &value.issues,
            Self::Clutter(value) => &value.issues,
        }
    }
    fn cancelled(&self) -> bool {
        match self {
            Self::Duplicates(value) => value.cancelled,
            Self::Photos(value) => value.cancelled,
            Self::Clutter(value) => value.cancelled,
        }
    }
    fn inspected(&self) -> usize {
        match self {
            Self::Duplicates(value) => value.inspected,
            Self::Photos(value) => value.inspected,
            Self::Clutter(value) => value.inspected,
        }
    }
    fn cleanup_plan(&self) -> std::io::Result<SelectedCleanupPlan> {
        let mut groups = Vec::new();
        match self {
            Self::Duplicates(value) => {
                value.reviewed_files()?;
                for group in &value.groups {
                    if !group.selected.iter().any(|selected| *selected) {
                        continue;
                    }
                    let keep = group.keep.ok_or_else(|| {
                        std::io::Error::new(
                            std::io::ErrorKind::InvalidInput,
                            "tutulacak kopyayı seçin",
                        )
                    })?;
                    if keep >= group.files.len() || group.selected.get(keep) != Some(&false) {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::InvalidInput,
                            "geçersiz tutulacak kopya",
                        ));
                    }
                    groups.push(SelectedCleanupGroup {
                        keeper: Some(group.files[keep].clone()),
                        files: group
                            .files
                            .iter()
                            .zip(&group.selected)
                            .filter_map(|(file, selected)| selected.then_some(file.clone()))
                            .collect(),
                    });
                }
            }
            Self::Photos(value) => groups.push(SelectedCleanupGroup {
                keeper: None,
                files: value
                    .images
                    .iter()
                    .zip(&value.selected)
                    .filter_map(|(item, selected)| {
                        (*selected && item.error.is_none()).then_some(item.file.clone())
                    })
                    .collect(),
            }),
            Self::Clutter(value) => groups.push(SelectedCleanupGroup {
                keeper: None,
                files: value
                    .files
                    .iter()
                    .zip(&value.selected)
                    .filter_map(|(file, selected)| selected.then_some(file.clone()))
                    .collect(),
            }),
        }
        Ok(SelectedCleanupPlan {
            groups,
            confirmed: false,
        })
    }
}

#[derive(Clone, Copy)]
enum DuplicateRow {
    Header(usize),
    File(usize, usize),
}

#[derive(Default)]
struct SelectionSummary {
    count: usize,
    bytes: u64,
}

impl SelectionSummary {
    fn changed(&mut self, size: u64, selected: bool) {
        if selected {
            self.count += 1;
            self.bytes += size;
        } else {
            self.count -= 1;
            self.bytes -= size;
        }
    }
}

#[derive(Default)]
pub struct FolderView {
    pub mode: FolderMode,
    pub result: Option<FolderResult>,
    pub report: Option<CleanupReport>,
    pub confirm: bool,
    pub error: Option<String>,
    receiver: Option<Receiver<FolderResult>>,
    cancelled: Option<Arc<AtomicBool>>,
    progress: Arc<AtomicUsize>,
    cleanup_receiver: Option<Receiver<std::io::Result<CleanupReport>>>,
    cleanup_cancelled: Option<Arc<AtomicBool>>,
    cleanup_progress: Arc<AtomicUsize>,
    cleanup_total: usize,
    pending_plan: Option<SelectedCleanupPlan>,
    selection: SelectionSummary,
    cleanup_available: Option<bool>,
    duplicate_rows: Vec<DuplicateRow>,
    pub clutter_minimum_bytes: u64,
    pub clutter_minimum_age_days: u32,
    pub duplicate_minimum_bytes: u64,
    pub ignore_hidden_files: bool,
    pub statistics_store: Option<LocalStore>,
    duplicate_filter: Option<scanner::duplicates::FileKindGroup>,
    duplicate_sort: common::SortKey,
}

impl FolderView {
    pub fn new(mode: FolderMode) -> Self {
        Self {
            mode,
            clutter_minimum_bytes: 100 * 1024 * 1024,
            clutter_minimum_age_days: 365,
            ..Self::default()
        }
    }

    /// Begin scanning a chosen path; also used by tests without a native dialog.
    pub fn start_scan_path(&mut self, path: &Path) -> std::io::Result<()> {
        if self.scan_active() || self.cleanup_active() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::WouldBlock,
                "worker still active",
            ));
        }
        let root = SelectedRoot::open(path)?;
        let (sender, receiver) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let progress = Arc::new(AtomicUsize::new(0));
        let worker_progress = Arc::clone(&progress);
        let mode = self.mode;
        let clutter_minimum_bytes = self.clutter_minimum_bytes;
        let clutter_minimum_age_days = self.clutter_minimum_age_days;
        let duplicate_minimum_bytes = self.duplicate_minimum_bytes;
        let ignore_hidden_files = self.ignore_hidden_files;
        std::thread::spawn(move || {
            let publish = |count| {
                worker_progress.store(count, Ordering::Relaxed);
            };
            let result = match mode {
                FolderMode::Duplicates => FolderResult::Duplicates(scanner::duplicates::scan(
                    root,
                    &scanner::duplicates::DuplicateOptions {
                        minimum_bytes: duplicate_minimum_bytes,
                        ignore_hidden: ignore_hidden_files,
                    },
                    &worker_cancelled,
                    publish,
                )),
                FolderMode::Photos => {
                    FolderResult::Photos(scanner::photos::scan(root, &worker_cancelled, publish))
                }
                FolderMode::Clutter => FolderResult::Clutter(scanner::selected::scan_clutter(
                    root,
                    clutter_minimum_bytes,
                    Duration::from_secs(u64::from(clutter_minimum_age_days) * 24 * 3600),
                    SystemTime::now(),
                    &worker_cancelled,
                    publish,
                )),
            };
            let _ = sender.send(result);
        });
        self.receiver = Some(receiver);
        self.cancelled = Some(cancelled);
        self.progress = progress;
        self.result = None;
        self.report = None;
        self.confirm = false;
        self.error = None;
        self.pending_plan = None;
        self.cleanup_available = None;
        self.selection = SelectionSummary::default();
        self.duplicate_rows.clear();
        Ok(())
    }

    pub fn scan_active(&self) -> bool {
        self.receiver.is_some()
    }

    pub fn cleanup_active(&self) -> bool {
        self.cleanup_receiver.is_some()
    }

    pub fn cancel_scan(&self) {
        if let Some(cancelled) = &self.cancelled {
            cancelled.store(true, Ordering::Relaxed);
        }
    }

    pub fn cancel_cleanup(&self) {
        if let Some(cancelled) = &self.cleanup_cancelled {
            cancelled.store(true, Ordering::Relaxed);
        }
    }

    pub fn poll_workers(&mut self) {
        if let Some(receiver) = &self.receiver {
            match receiver.try_recv() {
                Ok(result) => {
                    self.result = Some(result);
                    self.receiver = None;
                    self.cancelled = None;
                    self.build_duplicate_rows();
                }
                Err(TryRecvError::Disconnected) => {
                    self.receiver = None;
                    self.cancelled = None;
                    self.error = Some(
                        "Tarama işçisi bağlantısı kesildi. Yeniden klasör seçebilirsiniz."
                            .to_owned(),
                    );
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(receiver) = &self.cleanup_receiver {
            match receiver.try_recv() {
                Ok(Ok(report)) => {
                    self.report = Some(report);
                    self.finish_cleanup();
                }
                Ok(Err(error)) => {
                    self.error = Some(format!("Taşıma başarısız: {error}"));
                    self.finish_cleanup();
                }
                Err(TryRecvError::Disconnected) => {
                    self.error = Some("Taşıma işçisi bağlantısı kesildi. İşlemlerin durumunu Çöp Sepeti'nde kontrol edin.".to_owned());
                    self.finish_cleanup();
                }
                Err(TryRecvError::Empty) => {}
            }
        }
    }

    fn finish_cleanup(&mut self) {
        self.cleanup_receiver = None;
        self.cleanup_cancelled = None;
        self.pending_plan = None;
        self.result = None;
        self.duplicate_rows.clear();
        self.selection = SelectionSummary::default();
    }

    fn build_duplicate_rows(&mut self) {
        self.duplicate_rows.clear();
        if let Some(FolderResult::Duplicates(result)) = &mut self.result {
            rebuild_duplicate_rows(
                result,
                self.duplicate_filter,
                self.duplicate_sort,
                &mut self.duplicate_rows,
            );
        }
    }

    /// CCleaner-style duplicates controls: type filter chips, keep-newest/oldest
    /// preselection and sort. Never starts a scan or move on its own.
    fn draw_duplicate_controls(
        ui: &mut egui::Ui,
        result: &mut scanner::duplicates::DuplicateResult,
        rows: &mut Vec<DuplicateRow>,
        filter: &mut Option<scanner::duplicates::FileKindGroup>,
        sort: &mut common::SortKey,
        confirm: &mut bool,
    ) {
        theme::card_show(ui, |ui| {
            ui.label(
                egui::RichText::new("Yinelenen Kontrolleri")
                    .strong()
                    .size(14.0),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let all_active = filter.is_none();
                if ui
                    .add(egui::Button::new(
                        egui::RichText::new("Tümü")
                            .size(12.0)
                            .strong()
                            .color(if all_active {
                                egui::Color32::WHITE
                            } else {
                                theme::text()
                            }),
                    ))
                    .clicked()
                {
                    *filter = None;
                    rebuild_duplicate_rows(result, *filter, *sort, rows);
                }
                for kind in [
                    scanner::duplicates::FileKindGroup::Document,
                    scanner::duplicates::FileKindGroup::Image,
                    scanner::duplicates::FileKindGroup::Audio,
                    scanner::duplicates::FileKindGroup::Video,
                    scanner::duplicates::FileKindGroup::Other,
                ] {
                    let active = *filter == Some(kind);
                    if ui
                        .add(egui::Button::new(
                            egui::RichText::new(kind.title()).size(12.0).strong().color(
                                if active {
                                    egui::Color32::WHITE
                                } else {
                                    theme::text()
                                },
                            ),
                        ))
                        .clicked()
                    {
                        *filter = Some(kind);
                        rebuild_duplicate_rows(result, *filter, *sort, rows);
                    }
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("En yeni kopyayı koru").clicked() {
                    scanner::duplicates::protect_newest(&mut result.groups);
                    *confirm = false;
                }
                if ui.button("En eski kopyayı koru").clicked() {
                    scanner::duplicates::protect_oldest(&mut result.groups);
                    *confirm = false;
                }
            });
            ui.add_space(4.0);
            common::sort_selector(ui, sort);
        });
        ui.add_space(10.0);
    }

    /// Freeze the visible review when the user opens the confirmation dialog.
    pub fn prepare_confirmation(&mut self) -> std::io::Result<()> {
        if self.scan_active() || self.cleanup_active() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::WouldBlock,
                "worker still active",
            ));
        }
        let result = self.result.as_ref().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "scan result required")
        })?;
        let plan = result.cleanup_plan()?;
        let count = plan
            .groups
            .iter()
            .map(|group| group.files.len())
            .sum::<usize>();
        if count == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "choose files first",
            ));
        }
        self.cleanup_total = count;
        self.pending_plan = Some(plan);
        self.confirm = true;
        Ok(())
    }

    /// Record the user's confirmation and start the frozen plan on a worker.
    pub fn start_cleanup_with<B: SelectedTrashBackend + Send + 'static>(
        &mut self,
        home: cap_std::fs::Dir,
        mut backend: B,
    ) -> std::io::Result<()> {
        if !self.confirm {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "cleanup requires confirmation",
            ));
        }
        if self.scan_active() || self.cleanup_active() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::WouldBlock,
                "worker still active",
            ));
        }
        let root = self
            .result
            .as_ref()
            .ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::InvalidInput, "scan result required")
            })?
            .root()
            .clone();
        let mut plan = self.pending_plan.take().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "cleanup requires confirmation",
            )
        })?;
        plan.confirmed = true;
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let progress = Arc::new(AtomicUsize::new(0));
        let worker_progress = Arc::clone(&progress);
        let (sender, receiver) = mpsc::sync_channel(1);
        let statistics_store = self.statistics_store.clone();
        let category = match self.mode {
            FolderMode::Duplicates => crate::persistence::StatsCategory::Duplicate,
            FolderMode::Photos => crate::persistence::StatsCategory::Photo,
            FolderMode::Clutter => crate::persistence::StatsCategory::Other,
        };
        std::thread::spawn(move || {
            let outcome = cleanup::move_selected_plan(
                &home,
                &root,
                &plan,
                &worker_cancelled,
                |count| {
                    worker_progress.store(count, Ordering::Relaxed);
                },
                &mut backend,
            );
            if let (Ok(report), Some(store)) = (&outcome, statistics_store) {
                let sizes = plan
                    .groups
                    .iter()
                    .flat_map(|group| &group.files)
                    .zip(&report.outcomes)
                    .filter_map(|(file, item)| item.1.is_ok().then_some(file.identity.size))
                    .collect::<Vec<_>>();
                let _ = store.record_success_batch_with_category(
                    OperationKind::SelectedFolder,
                    category,
                    &sizes,
                );
            }
            let _ = sender.send(outcome);
        });
        self.cleanup_receiver = Some(receiver);
        self.cleanup_cancelled = Some(cancelled);
        self.cleanup_progress = progress;
        self.result = None;
        self.report = None;
        self.confirm = false;
        self.duplicate_rows.clear();
        self.selection = SelectionSummary::default();
        Ok(())
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.poll_workers();
        if self.duplicate_rows.is_empty() {
            self.build_duplicate_rows();
        }

        let destination = match self.mode {
            FolderMode::Duplicates => Destination::Duplicates,
            FolderMode::Photos => Destination::Photos,
            FolderMode::Clutter => Destination::JunkFiles,
        };
        let is_dark = ui.visuals().dark_mode;

        common::hero_header(
            ui,
            destination,
            destination.title(),
            destination.introduction(),
            is_dark,
        );
        ui.add_space(14.0);

        if let Some(error) = &self.error {
            ui.label(format!("Hata: {error}"));
        }
        if self.scan_active() {
            ui.horizontal(|ui| {
                motion::spinner(ui, 16.0, theme::accent());
                ui.label(format!(
                    "Taranan öğe: {}",
                    self.progress.load(Ordering::Relaxed)
                ));
            });
            if ui.button("Taramayı iptal et").clicked() {
                self.cancel_scan();
            }
            ui.ctx().request_repaint();
            return;
        }
        if self.cleanup_active() {
            ui.horizontal(|ui| {
                motion::spinner(ui, 16.0, theme::accent());
                ui.label(format!(
                    "Taşıma sonucu: {} / {}",
                    self.cleanup_progress.load(Ordering::Relaxed),
                    self.cleanup_total
                ));
            });
            ui.label("İptal, devam eden atomik taşıma bittikten sonra sonraki dosyaları durdurur.");
            if ui.button("Taşımayı iptal et").clicked() {
                self.cancel_cleanup();
            }
            ui.ctx().request_repaint();
            return;
        }
        if let Some(report) = &self.report {
            show_report(ui, report);
        }

        if self.result.is_none() && !self.scan_active() && !self.cleanup_active() {
            let mut chosen_preset: Option<&'static str> = None;
            let mut pick_custom = false;

            theme::card_show(ui, |ui| {
                let card_title_resp = ui.label(
                    egui::RichText::new("Taranacak Klasörü Seçin")
                        .strong()
                        .size(16.0),
                );
                card_title_resp.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Label,
                        ui.is_enabled(),
                        "Taranacak Klasörü Seçin".to_string(),
                    )
                });
                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new(
                        "Hızlı konumlardan birini seçin veya Finder üzerinden özel bir dizin belirleyin.",
                    )
                    .size(12.0)
                    .color(theme::muted()),
                );
            });
            ui.add_space(10.0);

            let is_compact = ui.available_width() < 560.0;
            let cols = if is_compact { 1 } else { 2 };

            match self.mode {
                FolderMode::Duplicates => {
                    ui.columns(cols, |col_uis| {
                        if common::location_card(
                            &mut col_uis[0],
                            Glyph::Download,
                            theme::coral(),
                            "İndirilenler Klasörü",
                            "Genellikle en çok mükerrer dosya biriken konum (~/Downloads).",
                            "İndirilenler",
                        ) {
                            chosen_preset = Some("Downloads");
                        }
                        let target_col = if cols > 1 {
                            &mut col_uis[1]
                        } else {
                            &mut col_uis[0]
                        };
                        if common::location_card(
                            target_col,
                            Glyph::Folder,
                            theme::sunflower(),
                            "Belgeler Klasörü",
                            "Çalışma arşivleri, yedekler ve raporlar (~/Documents).",
                            "Belgeler",
                        ) {
                            chosen_preset = Some("Documents");
                        }
                    });
                    ui.add_space(10.0);
                    ui.columns(cols, |col_uis| {
                        if common::location_card(
                            &mut col_uis[0],
                            Glyph::Desktop,
                            theme::mint(),
                            "Masaüstü Klasörü",
                            "Hızlı kaydedilen ekran görüntüleri (~/Desktop).",
                            "Masaüstü",
                        ) {
                            chosen_preset = Some("Desktop");
                        }
                        let target_col = if cols > 1 {
                            &mut col_uis[1]
                        } else {
                            &mut col_uis[0]
                        };
                        theme::card_show(target_col, |ui| {
                            common::glyph_tile(ui, Glyph::Search, theme::sunflower());
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new("Özel Klasör Seçin").strong().size(14.0));
                            ui.label(
                                egui::RichText::new(
                                    "Finder penceresinden dilediğiniz herhangi bir klasörü seçin.",
                                )
                                .size(11.0)
                                .color(theme::muted()),
                            );
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if ui
                                    .add_enabled(
                                        !self.scan_active() && !self.cleanup_active(),
                                        egui::Button::new("Klasör seç"),
                                    )
                                    .clicked()
                                {
                                    pick_custom = true;
                                }
                            });
                        });
                    });
                }
                FolderMode::Photos => {
                    ui.columns(cols, |col_uis| {
                        if common::location_card(
                            &mut col_uis[0],
                            Glyph::Camera,
                            theme::coral(),
                            "Resimler Klasörü",
                            "Kişisel fotoğraf arşivi ve albümler (~/Pictures).",
                            "Resimler",
                        ) {
                            chosen_preset = Some("Pictures");
                        }
                        let target_col = if cols > 1 {
                            &mut col_uis[1]
                        } else {
                            &mut col_uis[0]
                        };
                        if common::location_card(
                            target_col,
                            Glyph::Download,
                            theme::mint(),
                            "İndirilen Görseller",
                            "Mesajlaşma ve web indirmeleri (~/Downloads).",
                            "İndirilenler",
                        ) {
                            chosen_preset = Some("Downloads");
                        }
                    });
                    ui.add_space(10.0);
                    if common::custom_folder_card(
                        ui,
                        "Özel Fotoğraf Klasörü Seçin",
                        "Harici disk veya özel albüm dizinlerini tarayın.",
                        "Klasör seç",
                        !self.scan_active() && !self.cleanup_active(),
                    ) {
                        pick_custom = true;
                    }
                }
                FolderMode::Clutter => {
                    ui.columns(cols, |col_uis| {
                        if common::location_card(
                            &mut col_uis[0],
                            Glyph::Download,
                            theme::coral(),
                            "İndirilenler Klasörü",
                            "Eski veya büyük boyutlu dosyaları inceleyin (~/Downloads).",
                            "İndirilenler",
                        ) {
                            chosen_preset = Some("Downloads");
                        }
                        let target_col = if cols > 1 {
                            &mut col_uis[1]
                        } else {
                            &mut col_uis[0]
                        };
                        if common::location_card(
                            target_col,
                            Glyph::Folder,
                            theme::sunflower(),
                            "Belgeler Klasörü",
                            "Kullanılmayan büyük arşiv dosyaları (~/Documents).",
                            "Belgeler",
                        ) {
                            chosen_preset = Some("Documents");
                        }
                    });
                    ui.add_space(10.0);
                    if common::custom_folder_card(
                        ui,
                        "Özel Klasör Seçin",
                        "Finder penceresinden dilediğiniz herhangi bir klasörü seçin.",
                        "Klasör seç",
                        !self.scan_active() && !self.cleanup_active(),
                    ) {
                        pick_custom = true;
                    }
                }
            }

            if let Some(folder_name) = chosen_preset
                && let Some(home) = std::env::var_os("HOME")
            {
                let path = std::path::PathBuf::from(home).join(folder_name);
                if path.exists() {
                    let _ = self.start_scan_path(&path);
                }
            }

            if pick_custom
                && let Some(path) = rfd::FileDialog::new().pick_folder()
                && let Err(error) = self.start_scan_path(&path)
            {
                self.error = Some(format!("Klasör açılamadı: {error}"));
            }

            ui.add_space(14.0);

            match self.mode {
                FolderMode::Duplicates => {
                    common::info_box(
                        ui,
                        "Akıllı Kopya Koruması",
                        "Her kopya grubunda en az bir orijinal dosya korunur. Yalnızca seçtiğiniz kopyalar güvenli şekilde Çöp Sepeti'ne taşınır.",
                        false,
                    );
                }
                FolderMode::Photos => {
                    common::info_box(
                        ui,
                        "Fotoğraf Kütüphanesi Analizi",
                        "Aynı çözünürlük ve boyuttaki görsel kopyaları incelenir. Orijinal fotoğraflarınız güvenle korunur.",
                        false,
                    );
                }
                FolderMode::Clutter => {
                    common::info_box(
                        ui,
                        "Güvenli Temizlik & Bulut Senkronizasyonu",
                        "Yalnızca yerel olarak eşitlenen dosyalar incelenir. Google Drive ve OneDrive gibi çevrimiçi hesaplara bağlanılmaz.",
                        false,
                    );
                }
            }
        }
        let Some(result) = &mut self.result else {
            return;
        };
        if result.cancelled() {
            ui.label("Tarama iptal edildi.");
            return;
        }
        ui.label(format!("{} öğe incelendi", result.inspected()));
        ui.label(format!("Seçilen klasör: {}", result.root().path.display()));
        show_issues(ui, result.issues());
        let writable = *self.cleanup_available.get_or_insert_with(|| {
            std::env::var_os("HOME")
                .and_then(|path| scanner::open_verified_home(Path::new(&path)).ok())
                .and_then(|home| home.metadata(".").ok())
                .is_some_and(|home| home.dev() == result.root().device)
        });
        if !writable {
            ui.label("Bu klasör başka bir aygıtta veya ev klasörüne erişilemiyor: yalnızca analiz yapılabilir; taşıma devre dışı.");
        }
        if let FolderResult::Duplicates(value) = &mut *result {
            Self::draw_duplicate_controls(
                ui,
                value,
                &mut self.duplicate_rows,
                &mut self.duplicate_filter,
                &mut self.duplicate_sort,
                &mut self.confirm,
            );
        }
        match result {
            FolderResult::Duplicates(value) => show_duplicates(
                ui,
                value,
                &self.duplicate_rows,
                writable && !self.confirm,
                &mut self.selection,
            ),
            FolderResult::Photos(value) => {
                show_photos(ui, value, writable && !self.confirm, &mut self.selection)
            }
            FolderResult::Clutter(value) => {
                show_clutter(ui, value, writable && !self.confirm, &mut self.selection)
            }
        }
        let selected_count = self.selection.count;
        ui.label(format!(
            "{} dosya · {} bayt seçili",
            selected_count, self.selection.bytes
        ));
        if ui
            .add_enabled(
                writable && selected_count > 0 && !self.confirm,
                egui::Button::new("Seçilenleri Çöp Sepeti'ne taşı"),
            )
            .clicked()
            && let Err(error) = self.prepare_confirmation()
        {
            self.error = Some(error.to_string());
        }
        if self.confirm {
            egui::Window::new("Taşımayı onayla")
                .collapsible(false)
                .show(ui.ctx(), |ui| {
                    ui.label(format!(
                        "{} dosya Çöp Sepeti'ne taşınacak.",
                        self.cleanup_total
                    ));
                    if ui.button("İptal").clicked() {
                        self.confirm = false;
                        self.pending_plan = None;
                    }
                    if ui.button("Onayla ve Çöp Sepeti'ne taşı").clicked() {
                        let home_path = std::env::var_os("HOME")
                            .map(PathBuf::from)
                            .unwrap_or_default();
                        let outcome = scanner::open_verified_home(&home_path)
                            .and_then(|home| self.start_cleanup_with(home, SystemTrash::default()));
                        if let Err(error) = outcome {
                            self.error = Some(error.to_string());
                        }
                    }
                });
        }
    }
}

fn show_issues(ui: &mut egui::Ui, issues: &[String]) {
    if issues.is_empty() {
        return;
    }
    ui.label(format!("Atlanan öğeler ({})", issues.len()));
    egui::ScrollArea::vertical()
        .id_salt("selected-issues")
        .max_height(160.0)
        .show_rows(ui, 28.0, issues.len(), |ui, rows| {
            for index in rows {
                full_label(ui, format!("Atlandı: {}", issues[index]));
            }
        });
}

fn show_report(ui: &mut egui::Ui, report: &CleanupReport) {
    ui.label(format!(
        "Çöp Sepeti: {} taşındı, {} başarısız, {} iptal edildi.",
        report.moved, report.failed, report.cancelled
    ));
    egui::ScrollArea::vertical()
        .id_salt("selected-outcomes")
        .max_height(180.0)
        .show_rows(ui, 28.0, report.outcomes.len(), |ui, rows| {
            for index in rows {
                let (path, outcome) = &report.outcomes[index];
                full_label(
                    ui,
                    crate::views::quick_clean::QuickCleanView::format_outcome(path, outcome),
                );
            }
        });
}

fn full_label(ui: &mut egui::Ui, label: String) {
    let preview = crate::views::quick_clean::QuickCleanView::single_line_preview(&label, 56);
    ui.add(egui::Label::new(preview).wrap_mode(egui::TextWrapMode::Truncate))
        .on_hover_text(&label)
        .widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), label.clone())
        });
}

fn checkbox(ui: &mut egui::Ui, selected: &mut bool, label: String, enabled: bool) -> bool {
    ui.scope(|ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
        let preview = crate::views::quick_clean::QuickCleanView::single_line_preview(&label, 56);
        let response = ui
            .add_enabled(enabled, egui::Checkbox::new(selected, preview))
            .on_hover_text(&label);
        let checked = *selected;
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Checkbox, enabled, checked, label.clone())
        });
        response.changed()
    })
    .inner
}

/// Rebuild the virtualized duplicate rows applying the type filter and sort.
fn rebuild_duplicate_rows(
    result: &scanner::duplicates::DuplicateResult,
    filter: Option<scanner::duplicates::FileKindGroup>,
    sort: common::SortKey,
    rows: &mut Vec<DuplicateRow>,
) {
    rows.clear();
    let mut group_order: Vec<usize> = (0..result.groups.len())
        .filter(|group_index| {
            filter.is_none_or(|kind| {
                result.groups[*group_index].files.iter().any(|file| {
                    scanner::duplicates::FileKindGroup::of_path(&file.relative_path) == kind
                })
            })
        })
        .collect();
    match sort {
        common::SortKey::Name => group_order.sort_by(|a, b| {
            result.groups[*a].files[0]
                .relative_path
                .cmp(&result.groups[*b].files[0].relative_path)
        }),
        common::SortKey::Size => group_order.sort_by(|a, b| {
            result.groups[*b].files[0]
                .identity
                .size
                .cmp(&result.groups[*a].files[0].identity.size)
        }),
        common::SortKey::Modified => group_order.sort_by(|a, b| {
            result.groups[*b].files[0]
                .identity
                .modified
                .cmp(&result.groups[*a].files[0].identity.modified)
        }),
    }
    for group_index in group_order {
        rows.push(DuplicateRow::Header(group_index));
        rows.extend(
            (0..result.groups[group_index].files.len())
                .map(|file_index| DuplicateRow::File(group_index, file_index)),
        );
    }
}

fn fixed_row(ui: &mut egui::Ui, height: f32, add_contents: impl FnOnce(&mut egui::Ui)) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    add_contents(&mut row);
}

fn show_duplicates(
    ui: &mut egui::Ui,
    result: &mut DuplicateResult,
    rows: &[DuplicateRow],
    writable: bool,
    summary: &mut SelectionSummary,
) {
    ui.label(format!("{} yinelenen grup", result.groups.len()));
    egui::ScrollArea::vertical()
        .id_salt("duplicates-rows")
        .max_height(330.0)
        .show_rows(ui, 54.0, rows.len(), |ui, visible| {
            for row in visible {
                fixed_row(ui, 54.0, |ui| {
                    let (group_index, file_index) = match rows[row] {
                        DuplicateRow::Header(group_index) => {
                            let group = &result.groups[group_index];
                            ui.strong(format!(
                                "Grup {} · {} kopya",
                                group_index + 1,
                                group.files.len()
                            ));
                            return;
                        }
                        DuplicateRow::File(group_index, file_index) => (group_index, file_index),
                    };
                    let group = &mut result.groups[group_index];
                    let file = &group.files[file_index];
                    let label = format!(
                        "{} · {} bayt",
                        result.root.path.join(&file.relative_path).display(),
                        file.identity.size
                    );
                    ui.horizontal(|ui| {
                        let keep_response = ui
                            .add_enabled(
                                writable,
                                egui::RadioButton::new(group.keep == Some(file_index), "Tut"),
                            )
                            .on_hover_text(&label);
                        keep_response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::RadioButton,
                                writable,
                                group.keep == Some(file_index),
                                format!("Tut: {label}"),
                            )
                        });
                        if keep_response.clicked() {
                            if group.selected[file_index] {
                                summary.changed(file.identity.size, false);
                            }
                            group.keep = Some(file_index);
                            group.selected[file_index] = false;
                        }
                        if checkbox(
                            ui,
                            &mut group.selected[file_index],
                            label,
                            writable && group.keep.is_some() && group.keep != Some(file_index),
                        ) {
                            summary.changed(file.identity.size, group.selected[file_index]);
                        }
                    });
                });
            }
        });
}

fn show_photos(
    ui: &mut egui::Ui,
    result: &mut PhotoResult,
    writable: bool,
    summary: &mut SelectionSummary,
) {
    ui.label(format!("{} görsel bulundu", result.images.len()));
    let similar_count = result.similar_groups.len();
    if similar_count > 0 {
        ui.label(format!("{similar_count} benzer fotoğraf grubu bulundu"));
    }
    egui::ScrollArea::vertical()
        .id_salt("photos-rows")
        .max_height(330.0)
        .show_rows(ui, 68.0, result.images.len(), |ui, rows| {
            for index in rows {
                fixed_row(ui, 68.0, |ui| {
                    let image = &result.images[index];
                    let status = match (image.dimensions, &image.error) {
                        (Some((width, height)), _) => format!("{width} × {height} · okunabilir"),
                        (_, Some(error)) => format!("bozuk/okunamadı: {error}"),
                        _ => "okunamadı".to_owned(),
                    };
                    let path = result
                        .root
                        .path
                        .join(&image.file.relative_path)
                        .display()
                        .to_string();
                    let similar = result
                        .similar_groups
                        .iter()
                        .any(|group| group.contains(&index));
                    let changed = checkbox(
                        ui,
                        &mut result.selected[index],
                        path,
                        writable && image.error.is_none(),
                    );
                    if changed {
                        summary.changed(image.file.identity.size, result.selected[index]);
                    }
                    ui.horizontal(|ui| {
                        ui.label(format!("{} bayt", image.file.identity.size));
                        full_label(ui, status);
                    });
                    ui.horizontal(|ui| {
                        if similar {
                            common::status_pill(
                                ui,
                                "BENZER",
                                egui::Color32::from_rgb(255, 195, 56),
                                egui::Color32::from_rgb(60, 45, 15),
                            );
                        }
                        if let Some(quality) = image.quality {
                            if quality.blurry {
                                common::status_pill(
                                    ui,
                                    "BULANIK",
                                    egui::Color32::from_rgb(255, 107, 107),
                                    egui::Color32::from_rgb(60, 20, 20),
                                );
                            }
                            if quality.dark {
                                common::status_pill(
                                    ui,
                                    "KARANLIK",
                                    egui::Color32::from_rgb(155, 99, 21),
                                    egui::Color32::WHITE,
                                );
                            }
                        }
                    });
                });
            }
        });
}

fn show_clutter(
    ui: &mut egui::Ui,
    result: &mut ClutterResult,
    writable: bool,
    summary: &mut SelectionSummary,
) {
    ui.label(format!(
        "{} büyük veya eski dosya bulundu",
        result.files.len()
    ));
    egui::ScrollArea::vertical()
        .id_salt("clutter-rows")
        .max_height(330.0)
        .show_rows(ui, 32.0, result.files.len(), |ui, rows| {
            for index in rows {
                let file = &result.files[index];
                let label = format!(
                    "{} · {} bayt",
                    result.root.path.join(&file.relative_path).display(),
                    file.identity.size
                );
                if checkbox(ui, &mut result.selected[index], label, writable) {
                    summary.changed(file.identity.size, result.selected[index]);
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use eframe::egui::accesskit::Role;
    use egui_kittest::{
        Harness,
        kittest::{NodeT, Queryable},
    };

    use super::{FolderMode, FolderResult, FolderView};

    #[test]
    fn prepared_cleanup_plan_is_not_yet_user_confirmed() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("candidate"), b"candidate").unwrap();
        let root =
            crate::scanner::selected::SelectedRoot::open(&folder.path().canonicalize().unwrap())
                .unwrap();
        let mut result = crate::scanner::selected::scan_clutter(
            root,
            0,
            std::time::Duration::ZERO,
            std::time::SystemTime::now(),
            &std::sync::atomic::AtomicBool::new(false),
            |_| {},
        );
        result.selected[0] = true;
        let mut view = FolderView::new(FolderMode::Clutter);
        view.result = Some(FolderResult::Clutter(result));
        view.prepare_confirmation().unwrap();
        assert!(view.confirm);
        assert!(!view.pending_plan.as_ref().unwrap().confirmed);
        assert!(!view.cleanup_active());
    }

    #[test]
    fn disconnected_scan_is_visible_and_allows_a_new_selection() {
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        drop(sender);
        let mut view = FolderView::new(FolderMode::Duplicates);
        view.receiver = Some(receiver);
        let mut harness = Harness::new_ui_state(|ui, view| view.show(ui), view);
        harness.run();
        harness.get_by_label_contains("Tarama işçisi bağlantısı kesildi");
        assert!(
            !harness
                .get_by_role_and_label(Role::Button, "Klasör seç")
                .accesskit_node()
                .is_disabled()
        );
        assert!(!harness.state().scan_active());
        let folder = tempfile::tempdir().unwrap();
        assert!(
            harness
                .state_mut()
                .start_scan_path(&folder.path().canonicalize().unwrap())
                .is_ok()
        );
    }

    #[test]
    fn disconnected_cleanup_discards_review_and_allows_rescan() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().canonicalize().unwrap();
        let root = crate::scanner::selected::SelectedRoot::open(&path).unwrap();
        let result = crate::scanner::selected::scan_clutter(
            root,
            0,
            std::time::Duration::ZERO,
            std::time::SystemTime::now(),
            &std::sync::atomic::AtomicBool::new(false),
            |_| {},
        );
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        drop(sender);
        let mut view = FolderView::new(FolderMode::Clutter);
        view.result = Some(FolderResult::Clutter(result));
        view.cleanup_receiver = Some(receiver);
        view.pending_plan = Some(crate::cleanup::SelectedCleanupPlan {
            groups: Vec::new(),
            confirmed: false,
        });
        let mut harness = Harness::new_ui_state(|ui, view| view.show(ui), view);
        harness.run();
        harness.get_by_label_contains("Taşıma işçisi bağlantısı kesildi");
        assert!(!harness.state().cleanup_active());
        assert!(harness.state().result.is_none());
        assert!(harness.state().pending_plan.is_none());
        assert!(
            !harness
                .get_by_role_and_label(Role::Button, "Klasör seç")
                .accesskit_node()
                .is_disabled()
        );
        assert!(harness.state_mut().start_scan_path(&path).is_ok());
    }
}
