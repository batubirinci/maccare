#[allow(dead_code)]
#[path = "../src/app.rs"]
mod app;
#[allow(dead_code)]
#[path = "../src/charts.rs"]
mod charts;
#[path = "../src/cleanup.rs"]
mod cleanup;
#[allow(dead_code)]
#[path = "../src/icons.rs"]
mod icons;
#[allow(dead_code)]
#[path = "../src/illustration/mod.rs"]
mod illustration;
#[allow(dead_code)]
#[path = "../src/model.rs"]
mod model;
#[path = "../src/motion.rs"]
mod motion;
#[allow(dead_code)]
#[path = "../src/persistence.rs"]
mod persistence;
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[allow(dead_code)]
#[path = "../src/startup.rs"]
mod startup;
#[allow(dead_code)]
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[allow(dead_code)]
#[path = "../src/theme.rs"]
mod theme;
#[path = "../src/vector.rs"]
mod vector;
#[path = "../src/views/mod.rs"]
mod views;

use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{self, Color32};
use egui::accesskit::Role;
use egui_kittest::{Harness, kittest::Queryable};
use model::Destination;
use views::common;

#[test]
fn hero_header_renders_in_light_and_dark_modes() {
    for is_dark in [false, true] {
        let mut harness = Harness::builder().build_ui(move |ui| {
            if is_dark {
                theme::set_palette(theme::DARK_PALETTE);
            } else {
                theme::set_palette(theme::LIGHT_PALETTE);
            }
            common::hero_header(
                ui,
                Destination::Browser,
                "Tarayıcı Temizliği",
                "Önbellek ve geçmiş verilerini yönetin",
                is_dark,
            );
        });
        harness.run();

        // Verify title and subtitle accessibility nodes
        let title_node = harness.get_by_label("Tarayıcı Temizliği");
        assert!(title_node.rect().is_positive());
        let subtitle_node = harness.get_by_label("Önbellek ve geçmiş verilerini yönetin");
        assert!(subtitle_node.rect().is_positive());
    }
}

#[test]
fn kpi_card_renders_metric_values_and_labels() {
    let mut harness = Harness::builder().build_ui(|ui| {
        theme::set_palette(theme::LIGHT_PALETTE);
        common::kpi_card(
            ui,
            240.0,
            "Kazanılan Alan",
            "1.2 GB",
            "Bu hafta temizlendi",
            theme::MINT,
        );
    });
    harness.run();

    let title_node = harness.get_by_label("Kazanılan Alan");
    assert!(title_node.rect().is_positive());
    let value_node = harness.get_by_label("1.2 GB");
    assert!(value_node.rect().is_positive());
    let sub_node = harness.get_by_label("Bu hafta temizlendi");
    assert!(sub_node.rect().is_positive());
}

#[test]
fn quick_chip_responds_to_click_and_exposes_accessibility() {
    static CLICKED: AtomicBool = AtomicBool::new(false);
    CLICKED.store(false, Ordering::SeqCst);

    let mut harness = Harness::builder().build_ui(|ui| {
        theme::set_palette(theme::LIGHT_PALETTE);
        let response = common::quick_chip(ui, "📂", "İndirilenler");
        if response.clicked() {
            CLICKED.store(true, Ordering::SeqCst);
        }
    });
    harness.run();

    let button_node = harness.get_by_role_and_label(Role::Button, "İndirilenler");
    assert!(button_node.rect().is_positive());
    button_node.click();
    harness.run();

    assert!(CLICKED.load(Ordering::SeqCst));
}

#[test]
fn info_box_renders_warning_and_info_variants() {
    let mut harness = Harness::builder().build_ui(|ui| {
        theme::set_palette(theme::LIGHT_PALETTE);
        common::info_box(
            ui,
            "Güvenli Koruma",
            "Her kopya grubunda en az 1 orijinal dosya tutulur.",
            false,
        );
        common::info_box(
            ui,
            "Dikkat",
            "Oturum çerezleri silinirse web sitelerinden çıkış yapılır.",
            true,
        );
    });
    harness.run();

    let safe_title = harness.get_by_label("Güvenli Koruma");
    assert!(safe_title.rect().is_positive());
    let safe_msg = harness.get_by_label("Her kopya grubunda en az 1 orijinal dosya tutulur.");
    assert!(safe_msg.rect().is_positive());

    let warn_title = harness.get_by_label("Dikkat");
    assert!(warn_title.rect().is_positive());
    let warn_msg =
        harness.get_by_label("Oturum çerezleri silinirse web sitelerinden çıkış yapılır.");
    assert!(warn_msg.rect().is_positive());
}

#[test]
fn status_pill_renders_custom_colors_and_label() {
    let mut harness = Harness::builder().build_ui(|ui| {
        theme::set_palette(theme::LIGHT_PALETTE);
        ui.horizontal(|ui| {
            common::status_pill(ui, "RunAtLoad", theme::MINT, Color32::from_rgb(20, 40, 30));
            common::status_pill(ui, "KeepAlive", theme::PEACH, Color32::from_rgb(40, 20, 10));
        });
    });
    harness.run();

    let pill1 = harness.get_by_label("RunAtLoad");
    assert!(pill1.rect().is_positive());
    let pill2 = harness.get_by_label("KeepAlive");
    assert!(pill2.rect().is_positive());
}
