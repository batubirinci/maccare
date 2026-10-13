//! Dedicated browser cleanup view.
//!
//! Discoveries are read-only inventories of Safari, Chrome and Firefox data.
//! Every removal flows through explicit selection, a separate confirmation,
//! revalidation and the same-device no-clobber Trash move used elsewhere.

use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    time::SystemTime,
};

use eframe::egui::{self, RichText};

use crate::{
    charts,
    cleanup::SystemTrash,
    icons::Glyph,
    model::Destination,
    persistence::{LocalStore, OperationKind, StatsCategory},
    scanner::{self, browser::{self, BrowserCategory, BrowserEntry, BrowserKind, BrowserScanResult}},
    theme,
    views::common::{self, PresetKind, SelectionPreset, SortKey},
};

/// Full browser cleaning flow: Idle → Scanning → Review → Confirmed → Moving → Done.
pub struct BrowserView {
    pub(crate) receiver: Option<Receiver<BrowserScanResult>>,
    pub(crate) result: Option<BrowserScanResult>,
    pub(crate) selected: Vec<bool>,
    pub(crate) preset: SelectionPreset,
    pub(crate) sort: SortKey,
    pub(crate) confirm: bool,
    pub(crate) move_receiver: Option<Receiver<Vec<(String, Result<(), String>)>>>,
    pub(crate) report: Option<Vec<(String, Result<(), String>)>>,
    pub(crate) move_error: Option<String>,
    pub statistics_store: Option<LocalStore>,
}

impl Default for BrowserView {
    fn default() -> Self {
        Self {
            receiver: None,
            result: None,
            selected: Vec::new(),
            preset: SelectionPreset::Recommended,
            sort: SortKey::Size,
            confirm: false,
            move_receiver: None,
            report: None,
            move_error: None,
            statistics_store: None,
        }
    }
}

impl BrowserView {
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<Destination> {
        let is_dark = ui.visuals().dark_mode;
        self.poll_scan();
        self.poll_move();

        common::hero_header(
            ui,
            Destination::Browser,
            Destination::Browser.title(),
            Destination::Browser.introduction(),
            is_dark,
        );
        ui.add_space(14.0);

        common::info_box(
            ui,
            "Gizlilik ve Oturum Güvenliği",
            "Tarayıcı çerezleri silindiğinde web sitelerindeki aktif oturumlarınız kapanabilir. Bu nedenle çerez ve geçmiş temizliği MacCare'de her zaman isteğe bağlıdır ve varsayılan olarak seçilmez.",
            false,
        );
        ui.add_space(14.0);

        if self.move_receiver.is_some() {
            ui.label("Seçili tarayıcı dosyaları Çöp Sepeti'ne taşınıyor…");
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            return None;
        }
        if let Some(error) = &self.move_error {
            ui.label(error);
        }

        if let Some(report) = self.report.take() {
            theme::card_show(ui, |ui| {
                ui.label(RichText::new("Taşıma Sonucu").strong().size(15.0));
                ui.add_space(4.0);
                for (path, outcome) in &report {
                    let text = match outcome {
                        Ok(()) => format!("Taşındı: {path}"),
                        Err(error) => format!("Taşınamadı: {path} · {error}"),
                    };
                    let response = ui.label(RichText::new(text.clone()).size(12.0));
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Label,
                            ui.is_enabled(),
                            text.clone(),
                        )
                    });
                }
            });
        }

        let Some(result) = self.result.take() else {
            let destination = self.draw_idle(ui);
            return destination;
        };

        // Review flow: `result` is local so field borrows on `self` stay free.
        common::selection_preset_buttons(ui, &mut self.preset);
        if ui.button("Ön seçimi uygula").clicked() {
            self.confirm = false;
            for (index, entry) in result.entries.iter().enumerate() {
                self.selected[index] = match self.preset {
                    SelectionPreset::All => true,
                    SelectionPreset::None => false,
                    SelectionPreset::Recommended => {
                        preset_kind(entry.category) == PresetKind::CacheLike
                    }
                };
            }
        }
        ui.add_space(6.0);
        common::sort_selector(ui, &mut self.sort);
        ui.add_space(10.0);

        let order = sorted_order(&result.entries, self.sort);
        for browser_kind in [BrowserKind::Safari, BrowserKind::Chrome, BrowserKind::Firefox] {
            let indices: Vec<usize> = order
                .iter()
                .copied()
                .filter(|index| result.entries[*index].browser == browser_kind)
                .collect();
            if indices.is_empty() {
                continue;
            }
            Self::draw_browser_card(ui, browser_kind, &indices, &result, &mut self.selected, &mut self.confirm);
            ui.add_space(10.0);
        }

        let selected_count = self.selected.iter().filter(|flag| **flag).count();
        let selected_bytes = result
            .entries
            .iter()
            .zip(&self.selected)
            .filter(|(_, selected)| **selected)
            .map(|(entry, _)| entry.size)
            .sum();
        let cookies_selected = result
            .entries
            .iter()
            .zip(&self.selected)
            .any(|(entry, selected)| *selected && entry.category == BrowserCategory::Cookies);
        let any_locked = result.entries.iter().any(|entry| entry.locked_hint);
        let protected_count = self
            .statistics_store
            .as_ref()
            .map(|store| store.load_preferences().value.protected_cookie_domains.len())
            .unwrap_or(0);
        let mut start_move = false;
        theme::card_show(ui, |ui| {
            ui.label(
                RichText::new(format!(
                    "{selected_count} dosya seçili · {} geri kazanılabilir",
                    charts::format_bytes(selected_bytes)
                ))
                .strong()
                .size(14.0),
            );
            ui.add_space(6.0);
            if cookies_selected {
                let extra = if protected_count > 0 {
                    format!(
                        " Koruma listenizde {protected_count} etki alanı var; liste bu işlemde uygulanamaz."
                    )
                } else {
                    String::new()
                };
                ui.label(
                    RichText::new(format!(
                        "Uyarı: Çerez temizliği seçilen tarayıcının TÜM çerez dosyasını kapsar.{extra}"
                    ))
                    .size(12.0)
                    .color(theme::warn()),
                );
                ui.add_space(6.0);
            }
            if any_locked {
                ui.label(
                    RichText::new(
                        "Bazı dosyalar açık tarayıcılar tarafından kilitli görünüyor; taşıma sırasında atlanabilir. En iyi sonuç için tarayıcıları kapatın.",
                    )
                    .size(12.0)
                    .color(theme::muted()),
                );
                ui.add_space(6.0);
            }
            if selected_count == 0 {
                ui.label(RichText::new("Taşımak için en az bir dosya seçin.").size(12.0));
            } else if !self.confirm {
                if common::secondary_button(ui, "Seçimi Onayla").clicked() {
                    self.confirm = true;
                }
            } else {
                ui.label(
                    RichText::new(
                        "Onay: seçili dosyalar doğrulanıp Çöp Sepeti'ne taşınacak. Bu adım geri alınabilir değildir; dosyalar Çöp'te kalır.",
                    )
                    .size(12.0),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if common::primary_button(ui, "Çöp Sepeti'ne Taşı").clicked() {
                        start_move = true;
                    }
                    if common::secondary_button(ui, "Vazgeç").clicked() {
                        self.confirm = false;
                    }
                });
            }
        });
        if start_move {
            self.result = Some(result);
            if self.start_move().is_err() {
                self.move_error =
                    Some("Taşıma başlatılamadı; dosyalar yeniden doğrulanmalı.".to_string());
            }
        } else {
            self.result = Some(result);
        }
        None
    }

    fn draw_idle(&mut self, ui: &mut egui::Ui) -> Option<Destination> {
        let mut navigate_quick_clean = None;
        theme::card_show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Tarayıcıları Tara").strong().size(14.0));
                    ui.label(
                        RichText::new(
                            "Safari, Google Chrome ve Mozilla Firefox profilleri salt okunur olarak envantere çıkarılır.",
                        )
                        .size(12.0)
                        .color(theme::muted()),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if common::primary_button(ui, "Taramayı Başlat").clicked() {
                        self.start_scan();
                    }
                });
            });
        });
        ui.add_space(10.0);
        let title_resp = ui.label(RichText::new("Desteklenen Tarayıcılar").strong().size(16.0));
        title_resp.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Label,
                ui.is_enabled(),
                "Desteklenen Tarayıcılar".to_string(),
            )
        });
        ui.add_space(6.0);

        let browsers = [
            (
                Glyph::Compass,
                theme::mint(),
                "Safari",
                "Geçmiş · Çerezler · Önbellek · Otofill",
            ),
            (
                Glyph::Globe,
                theme::sunflower(),
                "Google Chrome",
                "Profil başına geçmiş, çerez, önbellek ve otofill",
            ),
            (
                Glyph::Flame,
                theme::coral(),
                "Mozilla Firefox",
                "Profil başına yer imleri geçmişi, çerez ve önbellek",
            ),
        ];
        let is_compact = ui.available_width() < 560.0;
        let cols = if is_compact { 1 } else { 3 };
        ui.columns(cols, |col_uis| {
            for (idx, (glyph, tint, name, detail)) in browsers.iter().enumerate() {
                let target_ui = if cols == 1 {
                    &mut col_uis[0]
                } else {
                    &mut col_uis[idx]
                };
                theme::card_show(target_ui, |ui| {
                    common::glyph_tile(ui, *glyph, *tint);
                    ui.add_space(4.0);
                    let name_resp = ui.label(RichText::new(*name).strong().size(15.0));
                    name_resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Label,
                            ui.is_enabled(),
                            (*name).to_string(),
                        )
                    });
                    ui.add_space(2.0);
                    let path_resp =
                        ui.label(RichText::new(*detail).size(11.0).color(theme::muted()));
                    path_resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Label,
                            ui.is_enabled(),
                            (*detail).to_string(),
                        )
                    });
                    ui.add_space(6.0);
                    common::status_pill(
                        ui,
                        "Çerezler Korunuyor",
                        egui::Color32::from_rgb(78, 205, 196),
                        egui::Color32::from_rgb(20, 50, 45),
                    );
                });
            }
        });
        ui.add_space(10.0);
        theme::card_show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Hızlı Temizlik Entegrasyonu").strong().size(14.0));
                    ui.label(
                        RichText::new(
                            "Tarayıcı verilerini sistem önbellekleriyle birlikte tek ekranda inceleyin.",
                        )
                        .size(12.0)
                        .color(theme::muted()),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if common::primary_button(
                        ui,
                        "Hızlı Temizlikte Tarayıcı Verilerini İncele",
                    )
                    .clicked()
                    {
                        navigate_quick_clean = Some(Destination::QuickClean);
                    }
                });
            });
        });
        navigate_quick_clean
    }

    fn draw_browser_card(
        ui: &mut egui::Ui,
        browser_kind: BrowserKind,
        indices: &[usize],
        result: &BrowserScanResult,
        selected: &mut [bool],
        confirm: &mut bool,
    ) {
        theme::card_show(ui, |ui| {
            ui.label(RichText::new(browser_kind.title()).strong().size(15.0));
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .id_salt(format!("browser-entries-{}", browser_kind.title()))
                .max_height(240.0)
                .show_rows(
                    ui,
                    26.0,
                    indices.len(),
                    |ui, visible| {
                        for row in visible {
                            let index = indices[row];
                            let entry = &result.entries[index];
                            let mut row_selected = selected[index];
                            let locked = entry.locked_hint;
                            let label = format!(
                                "{} · {} · {}{}",
                                entry.category.title(),
                                entry.profile,
                                charts::format_bytes(entry.size),
                                if locked { " · KİLİTLİ" } else { "" }
                            );
                            let response = ui.add(egui::Checkbox::new(&mut row_selected, label));
                            response.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::WidgetType::Checkbox,
                                    ui.is_enabled(),
                                    format!(
                                        "{} · {}",
                                        browser_kind.title(),
                                        entry.category.title()
                                    ),
                                )
                            });
                            if response.changed() {
                                selected[index] = row_selected;
                                *confirm = false;
                            }
                        }
                    },
                );
        });
    }

    fn start_scan(&mut self) {
        let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
            self.move_error = Some("Kullanıcı klasörü bulunamadı".to_string());
            return;
        };
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let _ = sender.send(browser::scan(&home, SystemTime::now()));
        });
        self.receiver = Some(receiver);
    }

    fn poll_scan(&mut self) {
        if let Some(receiver) = &self.receiver
            && let Ok(result) = receiver.try_recv()
        {
            self.selected = vec![false; result.entries.len()];
            // Önerilen ön seçim: yalnızca önbellekler.
            for (index, entry) in result.entries.iter().enumerate() {
                self.selected[index] =
                    preset_kind(entry.category) == PresetKind::CacheLike;
            }
            self.result = Some(result);
            self.receiver = None;
            self.confirm = false;
        }
    }

    fn start_move(&mut self) -> std::io::Result<()> {
        let Some(result) = self.result.clone() else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "tarama sonucu yok",
            ));
        };
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "HOME yok"))?;
        let selected_indices: Vec<usize> = self
            .selected
            .iter()
            .enumerate()
            .filter(|(_, flag)| **flag)
            .map(|(index, _)| index)
            .collect();
        let entries: Vec<BrowserEntry> = selected_indices
            .iter()
            .map(|index| result.entries[*index].clone())
            .collect();
        let statistics_store = self.statistics_store.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut outcomes = Vec::new();
            let mut moved_sizes = Vec::new();
            let mut trash = SystemTrash::default();
            let home_dir = match scanner::open_verified_home(&home) {
                Ok(dir) => dir,
                Err(error) => {
                    let _ = sender.send(vec![(home.display().to_string(), Err(error.to_string()))]);
                    return;
                }
            };
            for entry in &entries {
                let display = format!(
                    "{} · {}",
                    entry.browser.title(),
                    entry.relative_path.display()
                );
                match browser::revalidate(&home, entry) {
                    Ok(()) => {
                        let candidate = entry.to_candidate();
                        let size = candidate.identity.size;
                        match trash.move_to_trash_with_hook(&home_dir, &candidate, || {}) {
                            Ok(()) => {
                                outcomes.push((display, Ok(())));
                                moved_sizes.push(size);
                            }
                            Err(error) => outcomes.push((display, Err(error.to_string()))),
                        }
                    }
                    Err(error) => outcomes.push((display, Err(error.to_string()))),
                }
            }
            if let Some(store) = statistics_store {
                let _ = store.record_success_batch_with_category(
                    OperationKind::QuickClean,
                    StatsCategory::Browser,
                    &moved_sizes,
                );
            }
            let _ = sender.send(outcomes);
        });
        self.move_receiver = Some(receiver);
        self.confirm = false;
        Ok(())
    }

    fn poll_move(&mut self) {
        if let Some(receiver) = &self.move_receiver
            && let Ok(outcomes) = receiver.try_recv()
        {
            self.report = Some(outcomes);
            self.move_receiver = None;
            self.result = None;
            self.selected.clear();
        }
    }
}

fn preset_kind(category: BrowserCategory) -> PresetKind {
    match category {
        BrowserCategory::Cache => PresetKind::CacheLike,
        BrowserCategory::History | BrowserCategory::Cookies | BrowserCategory::Autofill => {
            PresetKind::DocumentLike
        }
    }
}

fn sorted_order(entries: &[BrowserEntry], sort: SortKey) -> Vec<usize> {
    let mut order: Vec<usize> = (0..entries.len()).collect();
    match sort {
        SortKey::Name => order.sort_by(|a, b| entries[*a].relative_path.cmp(&entries[*b].relative_path)),
        SortKey::Size => order.sort_by(|a, b| entries[*b].size.cmp(&entries[*a].size)),
        SortKey::Modified => order.sort_by(|a, b| entries[*b].modified.cmp(&entries[*a].modified)),
    }
    order
}
