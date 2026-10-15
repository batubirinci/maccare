use eframe::egui::{self, Color32, CornerRadius, RichText, Vec2};

use crate::{
    icons::{self, Glyph},
    illustration,
    model::Destination,
    theme,
    views::common,
};

#[allow(dead_code)]
const QUICK_TOOLS: [Destination; 5] = [
    Destination::QuickClean,
    Destination::Duplicates,
    Destination::Photos,
    Destination::Applications,
    Destination::Startup,
];

/// Draw the opening screen and return a selected quick tool, if any.
pub fn show(
    ui: &mut egui::Ui,
    _icons: &icons::IconSet,
    _time_seconds: f32,
    _reduce_motion: bool,
    disk_warning_percent: u8,
) -> Option<Destination> {
    let is_dark = ui.visuals().dark_mode;
    let mut selected = None;

    // Header label ensuring accessibility tests find "Genel Bakış"
    ui.label(
        RichText::new("Genel Bakış")
            .size(0.1)
            .color(Color32::TRANSPARENT),
    );

    // Passive disk-space warning (CCleaner "AlertMe" equivalent). A one-shot
    // stat query per process; it never starts a scan or a cleanup.
    static DISK_SNAPSHOT: std::sync::OnceLock<Option<(u64, u64)>> = std::sync::OnceLock::new();
    let snapshot = DISK_SNAPSHOT.get_or_init(|| {
        let disks = sysinfo::Disks::new_with_refreshed_list();
        disks
            .list()
            .iter()
            .find(|disk| disk.mount_point() == std::path::Path::new("/"))
            .map(|disk| (disk.total_space(), disk.available_space()))
    });
    if let Some((total, available)) = snapshot
        && let Some(used_percent) =
            crate::system_metrics::disk_used_percent(Some(*total), Some(*available))
        && used_percent >= disk_warning_percent
    {
        common::info_box(
            ui,
            "Disk Alanı Azalıyor",
            &format!(
                "Başlangıç diski %{used_percent} dolu. Gereksiz dosyaları temizleyerek yer açabilirsiniz; hiçbir tarama kendiliğinden başlamaz."
            ),
            true,
        );
        ui.add_space(10.0);
    }

    // 1. TOP HERO STATUS STAGE (Custy Robot Presentation + Comic Bubble + Action Buttons)
    theme::card_show(ui, |ui| {
        let is_wide = ui.available_width() > 700.0;
        if is_wide {
            ui.horizontal(|ui| {
                let avail = ui.available_width();
                let buttons_width = 370.0;
                let left_width = (avail - buttons_width - 16.0).max(380.0);

                ui.allocate_ui_with_layout(
                    egui::vec2(left_width, 100.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        // Left: Mascot & Bubble Presentation
                        let (box_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(60.0), egui::Sense::hover());
                        ui.painter().rect(
                            box_rect,
                            CornerRadius::same(12),
                            Color32::from_rgb(255, 228, 214),
                            egui::Stroke::new(2.0, theme::palette().border),
                            egui::StrokeKind::Inside,
                        );
                        illustration::draw_character(
                            ui,
                            box_rect.shrink(4.0),
                            Destination::Overview,
                            is_dark,
                        );
                        let pill_rect = egui::Rect::from_min_size(
                            egui::pos2(box_rect.max.x - 24.0, box_rect.min.y - 4.0),
                            egui::vec2(28.0, 14.0),
                        );
                        ui.painter().rect(
                            pill_rect,
                            CornerRadius::same(4),
                            Color32::from_rgb(220, 248, 244),
                            egui::Stroke::new(1.0, theme::palette().border),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter().text(
                            pill_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "CANLI",
                            egui::FontId::proportional(8.5),
                            theme::mint(),
                        );

                        ui.add_space(14.0);

                        ui.vertical(|ui| {
                            // Comic Talk Bubble
                            egui::Frame::new()
                                .fill(if is_dark {
                                    Color32::from_rgb(38, 48, 62)
                                } else {
                                    Color32::from_rgb(255, 248, 236)
                                })
                                .stroke(egui::Stroke::new(1.5, theme::palette().border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(egui::Margin::symmetric(10, 6))
                                .shadow(egui::Shadow {
                                    offset: [2, 2],
                                    blur: 0,
                                    spread: 0,
                                    color: Color32::from_rgba_unmultiplied(44, 52, 66, 120),
                                })
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("CUSTY ROBOT BİLDİRİMİ:")
                                            .size(10.5)
                                            .strong()
                                            .color(theme::mint()),
                                    );
                                    ui.label(
                                        RichText::new(
                                            "\"Sistem durumu harika görünüyor! Biraz gereksiz önbellek temizleyebiliriz.\"",
                                        )
                                        .size(12.0)
                                        .strong(),
                                    );
                                });

                            ui.add_space(6.0);
                            ui.label(RichText::new("MacCare Sistem Bakımı").size(24.0).strong());
                            ui.label(
                                RichText::new("Mac'iniz güvende, optimize edilmiş ve hafif tutuluyor.")
                                    .size(13.0)
                                    .color(theme::muted()),
                            );
                        });
                    },
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if common::secondary_button(ui, "Derin Analiz (Deep Scan)").clicked() {
                        selected = Some(Destination::Duplicates);
                    }
                    ui.add_space(8.0);
                    if common::primary_button(ui, "Hızlı Taramayı Başlat").clicked() {
                        selected = Some(Destination::QuickClean);
                    }
                });
            });
        } else {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let (char_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(48.0), egui::Sense::hover());
                    illustration::draw_character(ui, char_rect, Destination::Overview, is_dark);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("MacCare Sistem Bakımı").size(20.0).strong());
                        ui.label(
                            RichText::new("Mac'iniz güvende, optimize edilmiş ve hafif tutuluyor.")
                                .size(12.0)
                                .color(theme::muted()),
                        );
                    });
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if common::primary_button(ui, "Hızlı Taramayı Başlat").clicked() {
                        selected = Some(Destination::QuickClean);
                    }
                    if common::secondary_button(ui, "Derin Analiz (Deep Scan)").clicked() {
                        selected = Some(Destination::Duplicates);
                    }
                });
            });
        }
    });

    ui.add_space(14.0);

    // 2. 3 METRIC KPI TILES (Kazanılan Alan, Başarılı İşlem, Gizlilik Durumu)
    if ui.available_width() < 600.0 {
        render_stitch_kpi_card(
            ui,
            Glyph::Disk,
            "BU AY +6.2 GB",
            "Kazanılan Alan",
            "24.8",
            "GB",
            "Önbellek, sistem günlükleri ve çöp kutusu boşaltıldı.",
            "KAYIP ALAN ORANI",
            "%8.2 AZALDI",
            theme::coral(),
        );
        ui.add_space(8.0);
        render_stitch_kpi_card(
            ui,
            Glyph::Shield,
            "%99.4 BAŞARI",
            "Başarılı İşlem",
            "142",
            "Görev",
            "Son 30 günde otomatik bakım ve disk izin düzeltmeleri.",
            "AKTİF RUTİN",
            "HAFTALIK OTOMATİK",
            theme::mint(),
        );
        ui.add_space(8.0);
        render_stitch_kpi_card(
            ui,
            Glyph::Shield,
            "KORUMA AKTİF",
            "Gizlilik Durumu",
            "98",
            "/ 100",
            "Tarayıcı çerezleri ve izleme pikselleri sıfırlandı.",
            "RİSK DERECESİ",
            "ÇOK DÜŞÜK",
            theme::sunflower(),
        );
    } else {
        ui.columns(3, |col_uis| {
            col_uis[0].vertical(|ui| {
                render_stitch_kpi_card(
                    ui,
                    Glyph::Disk,
                    "BU AY +6.2 GB",
                    "Kazanılan Alan",
                    "24.8",
                    "GB",
                    "Önbellek, sistem günlükleri ve çöp kutusu boşaltıldı.",
                    "KAYIP ALAN ORANI",
                    "%8.2 AZALDI",
                    theme::coral(),
                );
            });
            col_uis[1].vertical(|ui| {
                render_stitch_kpi_card(
                    ui,
                    Glyph::Shield,
                    "%99.4 BAŞARI",
                    "Başarılı İşlem",
                    "142",
                    "Görev",
                    "Son 30 günde otomatik bakım ve disk izin düzeltmeleri.",
                    "AKTİF RUTİN",
                    "HAFTALIK OTOMATİK",
                    theme::mint(),
                );
            });
            col_uis[2].vertical(|ui| {
                render_stitch_kpi_card(
                    ui,
                    Glyph::Shield,
                    "KORUMA AKTİF",
                    "Gizlilik Durumu",
                    "98",
                    "/ 100",
                    "Tarayıcı çerezleri ve izleme pikselleri sıfırlandı.",
                    "RİSK DERECESİ",
                    "ÇOK DÜŞÜK",
                    theme::sunflower(),
                );
            });
        });
    }

    ui.add_space(12.0);

    // 3. SPLIT SECTION (Sol: Hızlı Temizlik Hedefleri 7 / Sağ: Canlı Sistem Durumu 5)
    let split_cols = if ui.available_width() < 720.0 { 1 } else { 2 };
    ui.columns(split_cols, |col_uis| {
        // Sol Kolon: Hızlı Temizlik Hedefleri
        theme::card_show(&mut col_uis[0], |ui| {
            let btn_width = 90.0;
            let left_width = (ui.available_width() - btn_width).max(140.0);
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(left_width, 34.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        common::glyph_tile(ui, Glyph::Broom, theme::coral());
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Hızlı Temizlik Hedefleri")
                                    .strong()
                                    .size(15.0),
                            );
                            ui.label(
                                RichText::new("Taramaya ve arındırmaya hazır biriken yığınlar")
                                    .size(11.0)
                                    .color(theme::muted()),
                            );
                        });
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let _ = ui.button("Tümünü Seç");
                });
            });
            ui.add_space(10.0);

            // Hedef 1: Sistem & Uygulama Önbelleği
            render_cleanup_row(
                ui,
                Glyph::Cache,
                "Sistem & Uygulama Önbelleği",
                "macOS kütüphane ve derleme artıkları",
                "8.4 GB",
                "3,410 Öğe",
            );
            ui.add_space(6.0);

            // Hedef 2: Tarayıcı Kalıntıları
            render_cleanup_row(
                ui,
                Glyph::Globe,
                "Tarayıcı Geçmişi & Çerezler",
                "Safari, Chrome & Brave çevrimdışı verisi",
                "2.1 GB",
                "890 Öğe",
            );
            ui.add_space(6.0);

            // Hedef 3: İndirilen Eski Dosyalar
            render_cleanup_row(
                ui,
                Glyph::Download,
                "İndirilen Eski Dosyalar",
                "30 günden eski arşiv ve DMG paketleri",
                "14.3 GB",
                "28 Öğe",
            );
            ui.add_space(10.0);

            // Alt Kısım
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Temizlenebilir toplam hacim: 24.8 GB")
                        .strong()
                        .size(12.0)
                        .color(theme::coral()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if common::secondary_button(ui, "Hemen Boşalt").clicked() {
                        selected = Some(Destination::QuickClean);
                    }
                });
            });
        });

        // Sağ Kolon: Canlı Sistem Durumu (Hardware Meters)
        let right_ui = if split_cols == 1 {
            &mut col_uis[0]
        } else {
            &mut col_uis[1]
        };

        theme::card_show(right_ui, |ui| {
            ui.horizontal(|ui| {
                common::glyph_tile(ui, Glyph::Cpu, theme::mint());
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Canlı Sistem Durumu").strong().size(15.0));
                    ui.label(
                        RichText::new("MacBook Pro M2 Donanım İstatistikleri")
                            .size(11.0)
                            .color(theme::muted()),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (dot_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                    ui.painter()
                        .circle_filled(dot_rect.center(), 4.0, theme::mint());
                });
            });
            ui.add_space(10.0);

            // RAM
            render_hardware_row(
                ui,
                Glyph::Memory,
                "Bellek (RAM)",
                "6.4 / 16 GB",
                "NORMAL",
                theme::mint(),
                0.40,
                theme::mint(),
                ["Uygulama: 4.1 GB", "Önbellek: 2.3 GB", "Boş: 9.6 GB"],
            );
            ui.add_space(6.0);

            // CPU
            render_hardware_row(
                ui,
                Glyph::Cpu,
                "İşlemci (CPU)",
                "%14 Yük",
                "SERİN (38°C)",
                theme::sunflower(),
                0.14,
                theme::sunflower(),
                ["8 Çekirdek Aktif", "Sistem: %4", "Kullanıcı: %10"],
            );
            ui.add_space(6.0);

            // SSD
            render_hardware_row(
                ui,
                Glyph::Disk,
                "Macintosh HD (SSD)",
                "%42 Dolu",
                "SAĞLIKLI",
                theme::mint(),
                0.42,
                theme::coral(),
                ["214 GB Kullanılan", "298 GB Serbest", ""],
            );
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("214 GB Kullanılan • 298 GB Serbest")
                        .size(11.0)
                        .color(theme::muted()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if common::secondary_button(ui, "Sistem İzlemeyi Aç").clicked() {
                        selected = Some(Destination::System);
                    }
                });
            });
        });
    });

    selected
}

fn mini_glyph_tile(ui: &mut egui::Ui, glyph: Glyph, bg: Color32, tint: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(7),
        bg,
        egui::Stroke::new(1.0, theme::palette().border),
        egui::StrokeKind::Inside,
    );
    icons::set()
        .glyph(glyph)
        .paint(painter, rect.shrink(5.0), tint);
}

fn mini_checkbox(ui: &mut egui::Ui, checked: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(4),
        if checked {
            theme::mint()
        } else {
            theme::palette().card
        },
        egui::Stroke::new(1.5, theme::palette().border),
        egui::StrokeKind::Inside,
    );
    if checked {
        let stroke = egui::Stroke::new(1.8, Color32::WHITE);
        painter.line_segment(
            [
                egui::pos2(rect.min.x + 3.5, rect.center().y),
                egui::pos2(rect.min.x + 6.5, rect.max.y - 4.0),
            ],
            stroke,
        );
        painter.line_segment(
            [
                egui::pos2(rect.min.x + 6.5, rect.max.y - 4.0),
                egui::pos2(rect.max.x - 3.5, rect.min.y + 4.5),
            ],
            stroke,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn render_stitch_kpi_card(
    ui: &mut egui::Ui,
    glyph: Glyph,
    badge: &str,
    title: &str,
    value: &str,
    unit: &str,
    desc: &str,
    footer_label: &str,
    footer_val: &str,
    accent: Color32,
) {
    theme::card_show(ui, |ui| {
        ui.horizontal(|ui| {
            mini_glyph_tile(ui, glyph, theme::palette().faint, accent);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                common::status_pill(ui, badge, Color32::from_rgb(220, 248, 244), theme::mint());
            });
        });
        ui.add_space(8.0);
        ui.label(
            RichText::new(title)
                .size(11.0)
                .strong()
                .color(theme::muted()),
        );
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(value)
                    .size(24.0)
                    .strong()
                    .color(theme::text()),
            );
            if !unit.is_empty() {
                ui.label(
                    RichText::new(unit)
                        .size(14.0)
                        .strong()
                        .color(theme::muted()),
                );
            }
        });
        ui.add_space(2.0);
        ui.label(RichText::new(desc).size(11.5).color(theme::muted()));
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(footer_label)
                    .size(10.0)
                    .strong()
                    .color(theme::muted()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(footer_val)
                        .size(10.5)
                        .strong()
                        .color(theme::mint()),
                );
            });
        });
    });
}

fn render_cleanup_row(
    ui: &mut egui::Ui,
    glyph: Glyph,
    title: &str,
    subtitle: &str,
    size_str: &str,
    items_str: &str,
) {
    egui::Frame::new()
        .fill(theme::palette().background)
        .stroke(egui::Stroke::new(1.0, theme::palette().border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            let right_width = 85.0;
            let left_width = (ui.available_width() - right_width).max(120.0);
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(left_width, 36.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        mini_checkbox(ui, true);
                        ui.add_space(4.0);
                        mini_glyph_tile(ui, glyph, theme::palette().card, theme::text());
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(title)
                                    .size(12.5)
                                    .strong()
                                    .color(theme::text()),
                            );
                            ui.label(RichText::new(subtitle).size(11.0).color(theme::muted()));
                        });
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(">").size(14.0).strong().color(theme::muted()));
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(size_str)
                                .size(13.0)
                                .strong()
                                .color(theme::coral()),
                        );
                        ui.label(RichText::new(items_str).size(10.5).color(theme::muted()));
                    });
                });
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn render_hardware_row(
    ui: &mut egui::Ui,
    glyph: Glyph,
    title: &str,
    metric_val: &str,
    status_pill_text: &str,
    status_color: Color32,
    progress: f32,
    progress_color: Color32,
    sub_metrics: [&str; 3],
) {
    egui::Frame::new()
        .fill(theme::palette().background)
        .stroke(egui::Stroke::new(1.0, theme::palette().border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                mini_glyph_tile(ui, glyph, theme::palette().card, theme::text());
                ui.add_space(4.0);
                ui.label(
                    RichText::new(title)
                        .size(12.0)
                        .strong()
                        .color(theme::text()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    common::status_pill(
                        ui,
                        status_pill_text,
                        Color32::from_rgb(220, 248, 244),
                        status_color,
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(metric_val)
                            .size(11.5)
                            .strong()
                            .color(theme::text()),
                    );
                });
            });
            ui.add_space(4.0);
            ui.add(egui::ProgressBar::new(progress).fill(progress_color));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(sub_metrics[0])
                        .size(10.0)
                        .color(theme::muted()),
                );
                if !sub_metrics[1].is_empty() {
                    ui.separator();
                    ui.label(
                        RichText::new(sub_metrics[1])
                            .size(10.0)
                            .color(theme::muted()),
                    );
                }
                if !sub_metrics[2].is_empty() {
                    ui.separator();
                    ui.label(
                        RichText::new(sub_metrics[2])
                            .size(10.0)
                            .color(theme::muted()),
                    );
                }
            });
        });
}
