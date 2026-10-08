use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver},
    },
    time::{Duration, SystemTime},
};

use cap_std::fs::MetadataExt;
use eframe::egui;

use crate::{
    cleanup::{self, CleanupReport, SystemTrash},
    scanner::{
        self,
        duplicates::DuplicateResult,
        photos::PhotoResult,
        selected::{ClutterResult, SelectedFile, SelectedRoot},
    },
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
    fn reviewed_files(&self) -> std::io::Result<Vec<SelectedFile>> {
        match self {
            Self::Duplicates(value) => value
                .reviewed_files()
                .map(|files| files.into_iter().cloned().collect()),
            Self::Photos(value) => Ok(value
                .images
                .iter()
                .zip(&value.selected)
                .filter_map(|(item, selected)| selected.then_some(item.file.clone()))
                .collect()),
            Self::Clutter(value) => Ok(value
                .files
                .iter()
                .zip(&value.selected)
                .filter_map(|(file, selected)| selected.then_some(file.clone()))
                .collect()),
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
    duplicate_rows: Vec<(usize, usize)>,
}

impl FolderView {
    pub fn new(mode: FolderMode) -> Self {
        Self {
            mode,
            ..Self::default()
        }
    }

    /// Begin scanning a chosen path; also used by tests without a native dialog.
    pub fn start_scan_path(&mut self, path: &Path) -> std::io::Result<()> {
        let root = SelectedRoot::open(path)?;
        let (sender, receiver) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let progress = Arc::new(AtomicUsize::new(0));
        let worker_progress = Arc::clone(&progress);
        let mode = self.mode;
        std::thread::spawn(move || {
            let publish = |count| {
                worker_progress.store(count, Ordering::Relaxed);
            };
            let result = match mode {
                FolderMode::Duplicates => FolderResult::Duplicates(scanner::duplicates::scan(
                    root,
                    &worker_cancelled,
                    publish,
                )),
                FolderMode::Photos => {
                    FolderResult::Photos(scanner::photos::scan(root, &worker_cancelled, publish))
                }
                FolderMode::Clutter => FolderResult::Clutter(scanner::selected::scan_clutter(
                    root,
                    100 * 1024 * 1024,
                    Duration::from_secs(365 * 24 * 3600),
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
        self.duplicate_rows.clear();
        Ok(())
    }

    fn poll(&mut self) {
        if let Some(result) = self
            .receiver
            .as_ref()
            .and_then(|receiver| receiver.try_recv().ok())
        {
            if let FolderResult::Duplicates(duplicates) = &result {
                self.duplicate_rows = duplicates
                    .groups
                    .iter()
                    .enumerate()
                    .flat_map(|(group, value)| {
                        (0..value.files.len()).map(move |index| (group, index))
                    })
                    .collect();
            }
            self.result = Some(result);
            self.receiver = None;
            self.cancelled = None;
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.poll();
        if matches!(self.mode, FolderMode::Clutter) {
            ui.label("Google Drive ve OneDrive: yalnızca yerel olarak eşitlenen klasörler incelenir. Çevrimiçi hesaba bağlanılmaz.");
        }
        if ui.button("Klasör seç").clicked()
            && let Some(path) = rfd::FileDialog::new().pick_folder()
            && let Err(error) = self.start_scan_path(&path)
        {
            self.error = Some(format!("Klasör açılamadı: {error}"));
        }
        if let Some(error) = &self.error {
            ui.label(format!("Hata: {error}"));
        }
        if self.receiver.is_some() {
            ui.label(format!(
                "Taranan öğe: {}",
                self.progress.load(Ordering::Relaxed)
            ));
            if ui.button("Taramayı iptal et").clicked()
                && let Some(cancelled) = &self.cancelled
            {
                cancelled.store(true, Ordering::Relaxed);
            }
            ui.ctx().request_repaint();
            return;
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
        for issue in result.issues() {
            ui.label(format!("Atlandı: {issue}"));
        }
        let writable = std::env::var_os("HOME")
            .and_then(|path| scanner::open_verified_home(Path::new(&path)).ok())
            .and_then(|home| home.metadata(".").ok())
            .is_some_and(|home| home.dev() == result.root().device);
        if !writable {
            ui.label("Bu klasör başka bir aygıtta veya ev klasörüne erişilemiyor: yalnızca analiz yapılabilir; taşıma devre dışı.");
        }
        match result {
            FolderResult::Duplicates(value) => {
                show_duplicates(ui, value, &self.duplicate_rows, writable)
            }
            FolderResult::Photos(value) => show_photos(ui, value, writable),
            FolderResult::Clutter(value) => show_clutter(ui, value, writable),
        }
        if let Some(report) = &self.report {
            ui.label(format!(
                "Çöp Sepeti: {} taşındı, {} başarısız.",
                report.moved, report.failed
            ));
            egui::ScrollArea::vertical()
                .id_salt("selected-outcomes")
                .max_height(180.0)
                .show_rows(ui, 28.0, report.outcomes.len(), |ui, rows| {
                    for row in rows {
                        let (path, outcome) = &report.outcomes[row];
                        ui.label(crate::views::quick_clean::QuickCleanView::format_outcome(
                            path, outcome,
                        ));
                    }
                });
        }
        let selected_count = result.reviewed_files().map_or(0, |files| files.len());
        if ui
            .add_enabled(
                writable && selected_count > 0,
                egui::Button::new("Seçilenleri Çöp Sepeti'ne taşı"),
            )
            .clicked()
        {
            self.confirm = true;
        }
        if self.confirm {
            egui::Window::new("Taşımayı onayla")
                .collapsible(false)
                .show(ui.ctx(), |ui| {
                    ui.label(format!("{selected_count} dosya Çöp Sepeti'ne taşınacak."));
                    if ui.button("İptal").clicked() {
                        self.confirm = false;
                    }
                    if ui.button("Onayla ve Çöp Sepeti'ne taşı").clicked() {
                        self.confirm = false;
                        self.move_reviewed();
                    }
                });
        }
    }

    fn move_reviewed(&mut self) {
        let Some(result) = &self.result else {
            return;
        };
        let files = match result.reviewed_files() {
            Ok(files) => files,
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        let home_path = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let outcome = scanner::open_verified_home(&home_path).and_then(|home| {
            cleanup::move_selected_folder(
                &home,
                result.root(),
                &files,
                &vec![true; files.len()],
                true,
                &mut SystemTrash::default(),
            )
        });
        match outcome {
            Ok(report) => self.report = Some(report),
            Err(error) => self.error = Some(error.to_string()),
        }
    }
}

fn checkbox(ui: &mut egui::Ui, selected: &mut bool, label: String, enabled: bool) {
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
    });
}

fn show_duplicates(
    ui: &mut egui::Ui,
    result: &mut DuplicateResult,
    rows: &[(usize, usize)],
    writable: bool,
) {
    ui.label(format!("{} yinelenen grup", result.groups.len()));
    egui::ScrollArea::vertical()
        .id_salt("duplicates-rows")
        .max_height(330.0)
        .show_rows(ui, 54.0, rows.len(), |ui, visible| {
            for row in visible {
                let (group_index, file_index) = rows[row];
                let group = &mut result.groups[group_index];
                let file = &group.files[file_index];
                let label = format!(
                    "{} · {} bayt",
                    result.root.path.join(&file.relative_path).display(),
                    file.identity.size
                );
                ui.horizontal(|ui| {
                    let keep_response = ui
                        .radio(group.keep == Some(file_index), "Tut")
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
                        group.keep = Some(file_index);
                        group.selected[file_index] = false;
                    }
                    checkbox(
                        ui,
                        &mut group.selected[file_index],
                        label,
                        writable && group.keep.is_some() && group.keep != Some(file_index),
                    );
                });
            }
        });
}

fn show_photos(ui: &mut egui::Ui, result: &mut PhotoResult, writable: bool) {
    ui.label(format!("{} görsel bulundu", result.images.len()));
    egui::ScrollArea::vertical()
        .id_salt("photos-rows")
        .max_height(330.0)
        .show_rows(ui, 32.0, result.images.len(), |ui, rows| {
            for index in rows {
                let image = &result.images[index];
                let status = match (image.dimensions, &image.error) {
                    (Some((width, height)), _) => format!("{width} × {height} · okunabilir"),
                    (_, Some(error)) => format!("bozuk/okunamadı: {error}"),
                    _ => "okunamadı".to_owned(),
                };
                let label = format!(
                    "{} · {} bayt · {status}",
                    result.root.path.join(&image.file.relative_path).display(),
                    image.file.identity.size
                );
                checkbox(
                    ui,
                    &mut result.selected[index],
                    label,
                    writable && image.error.is_none(),
                );
            }
        });
}

fn show_clutter(ui: &mut egui::Ui, result: &mut ClutterResult, writable: bool) {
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
                checkbox(ui, &mut result.selected[index], label, writable);
            }
        });
}
