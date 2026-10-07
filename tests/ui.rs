#[allow(dead_code)]
#[path = "../src/app.rs"]
mod app;
#[allow(dead_code)]
#[path = "../src/model.rs"]
mod model;
#[allow(dead_code)]
#[path = "../src/theme.rs"]
mod theme;
#[path = "../src/views/mod.rs"]
mod views;

use eframe::egui;
use egui::accesskit::Role;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};

use app::MacCareApp;

fn harness() -> Harness<'static> {
    let mut app = MacCareApp::default();
    Harness::new_ui(move |ui| app.render(ui))
}

#[test]
fn starts_on_overview_with_brand_and_safe_operation_notice() {
    let harness = harness();
    harness.get_by_label("MacCare");
    harness.get_by_role_and_label(Role::Button, "Genel Bakış");
    harness.get_by_label("Dosyalar yalnızca seçiminiz ve onayınızla Çöp Sepeti'ne taşınır.");
}

#[test]
fn every_navigation_destination_opens_with_its_heading() {
    let destinations = [
        "Genel Bakış",
        "Hızlı Temizlik",
        "Gereksiz Dosyaları Temizleyin",
        "Tarayıcıyı Temizleyin",
        "Yinelenen Dosyaları Bulun",
        "Fotoğrafları Analiz Edin",
        "Uygulamaları Kaldırın",
        "Başlangıç Uygulamalarını Yönetin",
        "Sistem İzleme",
        "İstatistikler",
        "Ayarlar",
    ];

    for destination in destinations {
        let mut harness = harness();
        harness
            .get_by_role_and_label(Role::Button, destination)
            .click();
        harness.run();
        assert!(
            harness.get_all_by_label(destination).count() >= 2,
            "missing destination heading: {destination}"
        );
    }
}

#[test]
fn keyboard_shortcuts_select_navigation_destinations() {
    let mut harness = harness();
    harness.ctx.input_mut(|input| {
        input.events.push(egui::Event::Key {
            key: egui::Key::Num2,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        });
    });
    harness.run();
    assert!(harness.get_all_by_label("Hızlı Temizlik").count() >= 2);
    harness.get_by_label("⌘2");
}

#[test]
fn narrow_window_exposes_labeled_navigation_menu() {
    let mut harness = harness();
    harness.set_size(egui::vec2(360.0, 720.0));
    harness.run();
    harness.get_by_label("Araçlar");
    harness.get_by_label("Genel Bakış");

    harness.get_by_label("Araçlar").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Hızlı Temizlik")
        .click();
    harness.run();

    let introduction = harness.get_by_label("Önbellek ve günlükleri inceleyerek başlayın.");
    assert!(introduction.rect().max.x <= 360.0);
    let safety = harness.get_by_label(
        "Taramalar sizin başlatmanızla çalışır. Sonuçları inceleyip seçmeden hiçbir dosya taşınmaz.",
    );
    assert!(safety.rect().max.x <= 360.0);

    harness.get_by_label("Araçlar").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Başlangıç Uygulamalarını Yönetin")
        .click();
    harness.run();
    assert!(harness.get_by_label("Araçlar").rect().max.x <= 360.0);
    assert!(
        harness
            .get_by_label("Başlangıç öğelerini macOS ayarlarında yönetin.")
            .rect()
            .max
            .x
            <= 360.0
    );
}

#[test]
fn active_sidebar_item_has_accessible_and_visible_selected_state() {
    let mut harness = harness();
    let overview = harness.get_by_role_and_label(Role::Button, "Genel Bakış");
    assert_eq!(overview.accesskit_node().is_selected(), Some(true));
    harness.get_by_label("✓");

    harness
        .get_by_role_and_label(Role::Button, "Ayarlar")
        .click();
    harness.run();
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Button, "Genel Bakış")
            .accesskit_node()
            .is_selected(),
        Some(false)
    );
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Button, "Ayarlar")
            .accesskit_node()
            .is_selected(),
        Some(true)
    );
}

#[test]
fn overview_cards_have_distinct_accessible_actions() {
    let harness = harness();
    for label in [
        "Hızlı Temizlik aracını aç",
        "Yinelenen Dosyaları Bulun aracını aç",
        "Fotoğrafları Analiz Edin aracını aç",
        "Uygulamaları Kaldırın aracını aç",
        "Başlangıç Uygulamalarını Yönetin aracını aç",
    ] {
        harness.get_by_role_and_label(Role::Button, label);
    }
}
