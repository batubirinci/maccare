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

#[test]
fn browser_view_renders_guidance_and_navigates_to_quick_clean() {
    let app = std::rc::Rc::new(std::cell::RefCell::new(app::MacCareApp::default()));
    let app_clone = app.clone();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 768.0))
        .with_max_steps(600)
        .build_ui(move |ui| {
            app_clone.borrow_mut().render(ui);
        });

    // Navigate to Browser screen
    harness
        .get_by_role_and_label(Role::Button, Destination::Browser.title())
        .click();
    harness.run();

    assert_eq!(app.borrow().selected(), Destination::Browser);

    // Verify hero header card and icon
    let hero_card = harness.get_by_label("Tarayıcıyı Temizleyin başlık kartı");
    assert!(hero_card.rect().is_positive());

    let hero_icon = harness.get_by_label("Tarayıcıyı Temizleyin ikonu");
    assert!(hero_icon.rect().is_positive());

    // Verify privacy & session safety info box
    let privacy_title = harness.get_by_label("Gizlilik ve Oturum Güvenliği");
    assert!(privacy_title.rect().is_positive());

    let privacy_msg = harness.get_by_label(
        "Tarayıcı çerezleri silindiğinde web sitelerindeki aktif oturumlarınız kapanabilir. Bu nedenle çerez ve geçmiş temizliği MacCare'de her zaman isteğe bağlıdır ve varsayılan olarak seçilmez.",
    );
    assert!(privacy_msg.rect().is_positive());

    // Verify browser support card
    let browsers_title = harness.get_by_label("Desteklenen Tarayıcılar");
    assert!(browsers_title.rect().is_positive());

    let safari_label = harness.get_by_label("Safari");
    assert!(safari_label.rect().is_positive());

    let chrome_label = harness.get_by_label("Google Chrome");
    assert!(chrome_label.rect().is_positive());

    let firefox_label = harness.get_by_label("Mozilla Firefox");
    assert!(firefox_label.rect().is_positive());

    // Action button to navigate to Quick Clean
    let action_button =
        harness.get_by_role_and_label(Role::Button, "Hızlı Temizlikte Tarayıcı Verilerini İncele");
    assert!(action_button.rect().is_positive());
    action_button.click();
    harness.run();

    assert_eq!(app.borrow().selected(), Destination::QuickClean);
}

#[test]
fn folder_views_render_hero_header_preset_chips_and_guidance() {
    // 1. Duplicates mode
    {
        let view =
            views::selected_folder::FolderView::new(views::selected_folder::FolderMode::Duplicates);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1024.0, 768.0))
            .build_ui_state(
                |ui, view| {
                    theme::set_palette(theme::LIGHT_PALETTE);
                    view.show(ui);
                },
                view,
            );
        harness.run();

        // Hero header
        let hero_card = harness.get_by_label("Yinelenen Dosyaları Bulun başlık kartı");
        assert!(hero_card.rect().is_positive());
        let hero_title = harness.get_by_label("Yinelenen Dosyaları Bulun");
        assert!(hero_title.rect().is_positive());
        let hero_sub = harness.get_by_label("Bir klasör seçerek yinelenen dosyaları bulun.");
        assert!(hero_sub.rect().is_positive());

        // Preset card & chips
        let card_title = harness.get_by_label("Taranacak Klasörü Seçin");
        assert!(card_title.rect().is_positive());
        let chip_dl = harness.get_by_role_and_label(Role::Button, "İndirilenler");
        assert!(chip_dl.rect().is_positive());
        let chip_doc = harness.get_by_role_and_label(Role::Button, "Belgeler");
        assert!(chip_doc.rect().is_positive());
        let chip_desk = harness.get_by_role_and_label(Role::Button, "Masaüstü");
        assert!(chip_desk.rect().is_positive());
        let picker_btn = harness.get_by_role_and_label(Role::Button, "Klasör seç");
        assert!(picker_btn.rect().is_positive());

        // Guidance info box
        let info_title = harness.get_by_label("Akıllı Kopya Koruması");
        assert!(info_title.rect().is_positive());
        let info_msg = harness.get_by_label(
            "Her kopya grubunda en az bir orijinal dosya korunur. Yalnızca seçtiğiniz kopyalar güvenli şekilde Çöp Sepeti'ne taşınır.",
        );
        assert!(info_msg.rect().is_positive());
    }

    // 2. Photos mode
    {
        let view =
            views::selected_folder::FolderView::new(views::selected_folder::FolderMode::Photos);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1024.0, 768.0))
            .build_ui_state(
                |ui, view| {
                    theme::set_palette(theme::LIGHT_PALETTE);
                    view.show(ui);
                },
                view,
            );
        harness.run();

        // Hero header
        let hero_card = harness.get_by_label("Fotoğrafları Analiz Edin başlık kartı");
        assert!(hero_card.rect().is_positive());
        let hero_title = harness.get_by_label("Fotoğrafları Analiz Edin");
        assert!(hero_title.rect().is_positive());
        let hero_sub = harness.get_by_label("Bir klasör seçerek fotoğraflarınızı analiz edin.");
        assert!(hero_sub.rect().is_positive());

        // Preset card & chips
        let card_title = harness.get_by_label("Taranacak Klasörü Seçin");
        assert!(card_title.rect().is_positive());
        let chip_pics = harness.get_by_role_and_label(Role::Button, "Resimler");
        assert!(chip_pics.rect().is_positive());
        let chip_dl = harness.get_by_role_and_label(Role::Button, "İndirilenler");
        assert!(chip_dl.rect().is_positive());
        let picker_btn = harness.get_by_role_and_label(Role::Button, "Klasör seç");
        assert!(picker_btn.rect().is_positive());

        // Guidance info box
        let info_title = harness.get_by_label("Fotoğraf Kütüphanesi Analizi");
        assert!(info_title.rect().is_positive());
        let info_msg = harness.get_by_label(
            "Aynı çözünürlük ve boyuttaki görsel kopyaları incelenir. Orijinal fotoğraflarınız güvenle korunur.",
        );
        assert!(info_msg.rect().is_positive());
    }

    // 3. Clutter (JunkFiles) mode
    {
        let view =
            views::selected_folder::FolderView::new(views::selected_folder::FolderMode::Clutter);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1024.0, 768.0))
            .build_ui_state(
                |ui, view| {
                    theme::set_palette(theme::LIGHT_PALETTE);
                    view.show(ui);
                },
                view,
            );
        harness.run();

        // Hero header
        let hero_card = harness.get_by_label("Gereksiz Dosyaları Temizleyin başlık kartı");
        assert!(hero_card.rect().is_positive());
        let hero_title = harness.get_by_label("Gereksiz Dosyaları Temizleyin");
        assert!(hero_title.rect().is_positive());
        let hero_sub = harness.get_by_label("Gereksiz dosyaları kategori kategori inceleyin.");
        assert!(hero_sub.rect().is_positive());

        // Preset card & chips
        let card_title = harness.get_by_label("Taranacak Klasörü Seçin");
        assert!(card_title.rect().is_positive());
        let chip_dl = harness.get_by_role_and_label(Role::Button, "İndirilenler");
        assert!(chip_dl.rect().is_positive());
        let chip_doc = harness.get_by_role_and_label(Role::Button, "Belgeler");
        assert!(chip_doc.rect().is_positive());
        let picker_btn = harness.get_by_role_and_label(Role::Button, "Klasör seç");
        assert!(picker_btn.rect().is_positive());

        // Guidance info box
        let info_title = harness.get_by_label("Güvenli Temizlik & Bulut Senkronizasyonu");
        assert!(info_title.rect().is_positive());
        let info_msg = harness.get_by_label(
            "Yalnızca yerel olarak eşitlenen dosyalar incelenir. Google Drive ve OneDrive gibi çevrimiçi hesaplara bağlanılmaz.",
        );
        assert!(info_msg.rect().is_positive());
    }
}
