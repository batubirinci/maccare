use std::{
    sync::mpsc::{self, Receiver},
    time::Duration,
};

use eframe::egui::{self, Color32, RichText};

use crate::icons::Glyph;
use crate::model::Destination;
use crate::system_metrics::{self, Metrics, MetricsProvider, SystemMetricsProvider};
use crate::views::common;
use crate::{charts, motion, theme};

#[derive(Default)]
pub struct SystemMonitorView {
    pub metrics: Option<Metrics>,
    receiver: Option<Receiver<Metrics>>,
    /// Static machine description and battery health, loaded once per session.
    pub system_info: system_metrics::SystemInfo,
    pub battery: Option<system_metrics::BatteryInfo>,
    static_receiver: Option<Receiver<(system_metrics::SystemInfo, Option<system_metrics::BatteryInfo>)>>,
    static_loaded: bool,
}

impl SystemMonitorView {
    /// Begin a deterministic injected refresh on a worker.
    pub fn refresh_with(&mut self, provider: impl MetricsProvider) {
        if self.receiver.is_none() {
            self.metrics = None;
            self.receiver = Some(system_metrics::spawn_refresh(provider));
        }
    }

    /// Load the static machine info and battery off the UI thread, once.
    fn start_static_load(&mut self) {
        if self.static_loaded && self.static_receiver.is_none() {
            return;
        }
        self.static_loaded = true;
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let _ = sender.send((system_metrics::read_system_info(), system_metrics::read_battery()));
        });
        self.static_receiver = Some(receiver);
    }

    fn poll_static(&mut self) {
        if let Some(receiver) = &self.static_receiver
            && let Ok((system_info, battery)) = receiver.try_recv()
        {
            self.system_info = system_info;
            self.battery = battery;
            self.static_receiver = None;
        }
    }

    pub fn poll(&mut self) {
        if let Some(receiver) = &self.receiver {
            match receiver.try_recv() {
                Ok(metrics) => {
                    self.metrics = Some(metrics);
                    self.receiver = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.receiver = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.poll();
        self.start_static_load();
        self.poll_static();

        let is_dark = ui.visuals().dark_mode;
        common::hero_header(
            ui,
            Destination::System,
            Destination::System.title(),
            Destination::System.introduction(),
            is_dark,
        );
        ui.add_space(14.0);

        theme::card_show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Donanım & Kaynak Durumu").strong().size(15.0));
                    ui.label(
                        RichText::new("Apple Silicon · macOS · Gerçek zamanlı sistem analizi")
                            .size(12.0)
                            .color(theme::muted()),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if common::primary_button(ui, "Sistem bilgilerini yenile").clicked() {
                        self.refresh_with(SystemMetricsProvider::default());
                    }
                    if self.receiver.is_some() {
                        ui.add_space(8.0);
                        motion::spinner(ui, 16.0, theme::accent());
                        ui.label("Örnek alınıyor...");
                        ui.ctx().request_repaint_after(Duration::from_millis(100));
                    }
                });
            });
        });

        if self.metrics.is_none() && self.receiver.is_none() {
            ui.add_space(14.0);
            common::info_box(
                ui,
                "Gerçek Zamanlı Sistem Kaynakları",
                "İşlemci yükü, bellek kullanımı ve disk kapasitenizi anlık olarak izlemek için 'Sistem bilgilerini yenile' butonuna tıklayın.",
                false,
            );
            ui.add_space(12.0);
            let is_compact = ui.available_width() < 560.0;
            let cols = if is_compact { 1 } else { 3 };
            ui.columns(cols, |col_uis| {
                theme::card_show(&mut col_uis[0], |ui| {
                    common::glyph_tile(ui, Glyph::Cpu, theme::coral());
                    ui.add_space(4.0);
                    ui.label(RichText::new("İŞLEMCİ (CPU)").strong().size(14.0));
                    ui.label(
                        RichText::new("Çekirdek yükü ve etkinlik")
                            .size(11.0)
                            .color(theme::muted()),
                    );
                    ui.add_space(6.0);
                    common::status_pill(ui, "HAZIR", theme::MINT, Color32::from_rgb(20, 50, 45));
                });
                let target_col2 = if cols > 1 {
                    &mut col_uis[1]
                } else {
                    &mut col_uis[0]
                };
                theme::card_show(target_col2, |ui| {
                    common::glyph_tile(ui, Glyph::Memory, theme::sunflower());
                    ui.add_space(4.0);
                    ui.label(RichText::new("BELLEK (RAM)").strong().size(14.0));
                    ui.label(
                        RichText::new("Birleşik bellek baskısı")
                            .size(11.0)
                            .color(theme::muted()),
                    );
                    ui.add_space(6.0);
                    common::status_pill(ui, "HAZIR", theme::MINT, Color32::from_rgb(20, 50, 45));
                });
                let target_col3 = if cols > 1 {
                    &mut col_uis[2]
                } else {
                    &mut col_uis[0]
                };
                theme::card_show(target_col3, |ui| {
                    common::glyph_tile(ui, Glyph::Disk, theme::mint());
                    ui.add_space(4.0);
                    ui.label(RichText::new("DİSK (SSD)").strong().size(14.0));
                    ui.label(
                        RichText::new("APFS depolama kapasitesi")
                            .size(11.0)
                            .color(theme::muted()),
                    );
                    ui.add_space(6.0);
                    common::status_pill(ui, "HAZIR", theme::MINT, Color32::from_rgb(20, 50, 45));
                });
            });
        }

        if let Some(metrics) = &self.metrics {
            ui.add_space(14.0);

            let memory_fraction = fraction(metrics.memory_available, metrics.memory_total);
            let disk_fraction = fraction(metrics.disk_available, metrics.disk_total);

            let cpu_val = metrics.cpu_percent.unwrap_or(f32::NAN);
            let memory_val = memory_fraction.map_or(f32::NAN, |f| f * 100.0);
            let disk_val = disk_fraction.map_or(f32::NAN, |f| f * 100.0);

            let cpu_text = metrics
                .cpu_percent
                .map_or("Desteklenmiyor".to_owned(), |value| format!("{value:.1}%"));
            let mem_text = format_space(metrics.memory_available, metrics.memory_total);
            let disk_text = format_space(metrics.disk_available, metrics.disk_total);

            let is_compact = ui.available_width() < 560.0;
            if is_compact {
                ui.vertical(|ui| {
                    render_gauge_card(
                        ui,
                        "CPU",
                        cpu_val,
                        &format!("CPU: {cpu_text}"),
                        theme::accent(),
                        0.0,
                    );
                    ui.add_space(8.0);
                    render_gauge_card(
                        ui,
                        "Bellek",
                        memory_val,
                        &format!("Bellek: {mem_text}"),
                        theme::MINT,
                        0.0,
                    );
                    ui.add_space(8.0);
                    render_gauge_card(
                        ui,
                        "Disk",
                        disk_val,
                        &format!("Disk: {disk_text}"),
                        theme::PEACH,
                        0.0,
                    );
                });
            } else {
                let card_w = (ui.available_width() - 24.0) / 3.0;
                ui.horizontal(|ui| {
                    render_gauge_card(
                        ui,
                        "CPU",
                        cpu_val,
                        &format!("CPU: {cpu_text}"),
                        theme::accent(),
                        card_w,
                    );
                    ui.add_space(8.0);
                    render_gauge_card(
                        ui,
                        "Bellek",
                        memory_val,
                        &format!("Bellek: {mem_text}"),
                        theme::MINT,
                        card_w,
                    );
                    ui.add_space(8.0);
                    render_gauge_card(
                        ui,
                        "Disk",
                        disk_val,
                        &format!("Disk: {disk_text}"),
                        theme::PEACH,
                        card_w,
                    );
                });
            }

            if let (Some(available), Some(total)) = (metrics.disk_available, metrics.disk_total)
                && total > 0
            {
                ui.add_space(14.0);
                theme::card_show(ui, |ui| {
                    ui.label(RichText::new("Disk Depolama Dağılımı").strong().size(15.0));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let used = total.saturating_sub(available);
                        let ring_size = if ui.available_width() < 560.0 {
                            110.0
                        } else {
                            140.0
                        };
                        let (ring_rect, ring_resp) = ui.allocate_exact_size(
                            egui::vec2(ring_size, ring_size),
                            egui::Sense::hover(),
                        );
                        ring_resp.on_hover_text(format!(
                            "Kullanılan disk alanı: {} / {}",
                            crate::charts::format_bytes(used),
                            crate::charts::format_bytes(total)
                        ));
                        charts::storage_ring(ui, ring_rect, used, total, 0);
                        ui.add_space(16.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Kullanılan: {}",
                                    crate::charts::format_bytes(used)
                                ))
                                .strong(),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!(
                                    "Boş Alan: {}",
                                    crate::charts::format_bytes(available)
                                ))
                                .color(theme::muted()),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!(
                                    "Toplam Kapasite: {}",
                                    crate::charts::format_bytes(total)
                                ))
                                .color(theme::muted()),
                            );
                        });
                    });
                });
            }
        }

        // Static machine info card (model, processor, RAM).
        ui.add_space(14.0);
        theme::card_show(ui, |ui| {
            ui.label(RichText::new("Sistem Bilgisi").strong().size(15.0));
            ui.add_space(6.0);
            let rows = [
                ("Model", self.system_info.model.clone()),
                ("İşlemci", self.system_info.processor.clone()),
                (
                    "Bellek",
                    self.system_info
                        .memory_bytes
                        .map(crate::charts::format_bytes),
                ),
            ];
            for (title, value) in rows {
                let text = value.unwrap_or_else(|| "Desteklenmiyor".to_string());
                let response = ui.label(format!("{title}: {text}"));
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Label,
                        ui.is_enabled(),
                        format!("Sistem bilgisi {title}: {text}"),
                    )
                });
            }
        });

        // Battery health card.
        ui.add_space(10.0);
        theme::card_show(ui, |ui| {
            ui.label(RichText::new("Pil").strong().size(15.0));
            ui.add_space(6.0);
            match &self.battery {
                Some(battery) => {
                    let rows = [
                        (
                            "Seviye",
                            battery.level_percent.map(|value| format!("%{value}")),
                        ),
                        (
                            "Döngü",
                            battery.cycle_count.map(|value| value.to_string()),
                        ),
                        (
                            "Sağlık",
                            battery.health_percent.map(|value| format!("%{value}")),
                        ),
                        (
                            "Sıcaklık",
                            battery
                                .temperature_c
                                .map(|value| format!("{value:.1} °C")),
                        ),
                    ];
                    for (title, value) in rows {
                        let text = value.unwrap_or_else(|| "Desteklenmiyor".to_string());
                        let response = ui.label(format!("{title}: {text}"));
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Label,
                                ui.is_enabled(),
                                format!("Pil {title}: {text}"),
                            )
                        });
                    }
                }
                None => {
                    ui.label(
                        RichText::new("Bu bilgisayarda pil bilgisi okunamıyor (Desteklenmiyor).")
                            .size(12.0)
                            .color(theme::muted()),
                    );
                }
            }
        });

        // Passive recommendations (CCleaner-style; never start a scan).
        if let Some(metrics) = &self.metrics
            && let Some(used_percent) =
                system_metrics::disk_used_percent(metrics.disk_total, metrics.disk_available)
            && let Some(recommendation) = system_metrics::recommendation_for_disk(used_percent)
        {
            ui.add_space(10.0);
            theme::card_show(ui, |ui| {
                ui.label(RichText::new("Öneriler").strong().size(15.0));
                ui.add_space(6.0);
                match recommendation {
                    system_metrics::Recommendation::CleanClutter => {
                        let response = ui.label(format!(
                            "Disk kullanımı %{used_percent}. Gereksiz dosyaları temizleyerek yer açabilirsiniz."
                        ));
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Label,
                                ui.is_enabled(),
                                "Öneri: Gereksiz dosyaları temizleyin".to_string(),
                            )
                        });
                    }
                }
            });
        }
    }
}

fn render_gauge_card(
    ui: &mut egui::Ui,
    gauge_label: &str,
    percent: f32,
    info_text: &str,
    color: egui::Color32,
    min_width: f32,
) {
    theme::card_show(ui, |ui| {
        if min_width > 0.0 {
            ui.set_min_width(min_width);
        }
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(100.0, 65.0), egui::Sense::hover());
            charts::metric_gauge(ui, rect, gauge_label, percent, color);
            ui.add_space(6.0);
            ui.label(RichText::new(info_text).strong());
        });
    });
}

/// Used fraction of a total, or `None` when the machine does not report values.
fn fraction(available: Option<u64>, total: Option<u64>) -> Option<f32> {
    match (available, total) {
        (Some(available), Some(total)) if total > 0 => {
            Some(1.0 - (available as f64 / total as f64) as f32)
        }
        _ => None,
    }
}

fn format_space(available: Option<u64>, total: Option<u64>) -> String {
    match (available, total) {
        (Some(available), Some(total)) => format!("{} / {} bayt kullanılabilir", available, total),
        _ => "Desteklenmiyor".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::SystemMonitorView;
    use crate::system_metrics::{Metrics, MetricsProvider};

    struct SlowFake;

    impl MetricsProvider for SlowFake {
        fn refresh(&mut self) -> Metrics {
            std::thread::sleep(std::time::Duration::from_millis(20));
            Metrics {
                cpu_percent: Some(21.5),
                ..Metrics::default()
            }
        }
    }

    #[test]
    fn metrics_result_reaches_the_view_without_user_input() {
        let mut view = SystemMonitorView::default();
        view.refresh_with(SlowFake);
        assert!(view.metrics.is_none());
        for _ in 0..400 {
            view.poll();
            if view.metrics.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(
            view.metrics
                .as_ref()
                .and_then(|metrics| metrics.cpu_percent),
            Some(21.5)
        );
    }
}
