#[allow(dead_code)]
#[path = "../src/app.rs"]
mod app;
#[path = "../src/cleanup.rs"]
mod cleanup;
#[allow(dead_code)]
#[path = "../src/model.rs"]
mod model;
#[path = "../src/scanner/mod.rs"]
mod scanner;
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

#[test]
fn quick_clean_starts_idle_and_warns_about_browser_data() {
    let mut harness = harness();
    harness
        .get_by_role_and_label(Role::Button, "Hızlı Temizlik")
        .click();
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Taramayı başlat");
    harness.get_by_label("Tarayıcı geçmişi ve çerezler taranmaz; oturumları etkileyebilir.");
}

#[test]
fn quick_clean_requires_review_before_trash() {
    use scanner::{ScanConfig, scan};
    use std::{
        fs,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let cache = home.path().join("Library/Caches");
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("old.tmp"), b"abc").unwrap();
    let config = ScanConfig::for_home(home.path().to_path_buf(), Duration::ZERO, SystemTime::now());
    let result = scan(&config, &std::sync::atomic::AtomicBool::new(false), |_| {});
    assert_eq!(result.candidates.len(), 1);
    assert!(!result.review.confirmed);
    assert_eq!(result.review.selected_count(), 1);
}

#[test]
fn scan_stays_in_explicit_roots_and_skips_symlinks_and_app_bundles() {
    use std::{
        fs,
        os::unix::fs::symlink,
        sync::atomic::AtomicBool,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let cache = home.path().join("Library/Caches");
    fs::create_dir_all(cache.join("Nested.app/Contents")).unwrap();
    fs::write(cache.join("safe.tmp"), b"safe").unwrap();
    fs::write(cache.join("Nested.app/Contents/private"), b"private").unwrap();
    fs::write(home.path().join("outside"), b"outside").unwrap();
    symlink(home.path().join("outside"), cache.join("link")).unwrap();
    let config =
        scanner::ScanConfig::for_home(home.path().to_path_buf(), Duration::ZERO, SystemTime::now());
    let result = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    assert_eq!(result.candidates.len(), 1);
    assert_eq!(result.candidates[0].path, cache.join("safe.tmp"));
}

#[test]
fn cancelled_scan_returns_no_review_candidates() {
    use std::{
        fs,
        sync::atomic::AtomicBool,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let cache = home.path().join("Library/Caches");
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("old.tmp"), b"old").unwrap();
    let cancelled = AtomicBool::new(true);
    let config =
        scanner::ScanConfig::for_home(home.path().to_path_buf(), Duration::ZERO, SystemTime::now());
    let result = scanner::scan(&config, &cancelled, |_| {});
    assert!(result.cancelled);
    assert!(result.candidates.is_empty());
}

#[test]
fn scan_excludes_files_younger_than_the_configured_age() {
    use std::{
        fs,
        sync::atomic::AtomicBool,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let cache = home.path().join("Library/Caches");
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("recent.tmp"), b"recent").unwrap();
    let config = scanner::ScanConfig::for_home(
        home.path().to_path_buf(),
        Duration::from_secs(100 * 365 * 24 * 60 * 60),
        SystemTime::now(),
    );
    let result = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    assert!(result.candidates.is_empty());
}

#[test]
fn selected_files_need_confirmation_and_are_revalidated_before_trash() {
    use std::{
        fs,
        sync::atomic::AtomicBool,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let cache = home.path().join("Library/Caches");
    fs::create_dir_all(&cache).unwrap();
    let file = cache.join("old.tmp");
    fs::write(&file, b"old").unwrap();
    let config =
        scanner::ScanConfig::for_home(home.path().to_path_buf(), Duration::ZERO, SystemTime::now());
    let result = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    let mut backend = FakeTrash::default();
    assert!(cleanup::move_selected(&result.review, &mut backend).is_err());
    assert!(backend.paths.is_empty());
    let mut review = result.review;
    review.confirmed = true;
    fs::write(&file, b"changed and longer").unwrap();
    let report = cleanup::move_selected(&review, &mut backend).unwrap();
    assert_eq!(report.failed, 1);
    assert!(backend.paths.is_empty());
}

#[test]
fn symlink_swap_after_scan_is_never_sent_to_trash() {
    use std::{
        fs,
        os::unix::fs::symlink,
        sync::atomic::AtomicBool,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let cache = home.path().join("Library/Caches");
    fs::create_dir_all(&cache).unwrap();
    let file = cache.join("old.tmp");
    fs::write(&file, b"old").unwrap();
    let config =
        scanner::ScanConfig::for_home(home.path().to_path_buf(), Duration::ZERO, SystemTime::now());
    let mut review = scanner::scan(&config, &AtomicBool::new(false), |_| {}).review;
    review.confirmed = true;
    fs::remove_file(&file).unwrap();
    symlink(outside.path(), &file).unwrap();
    let mut backend = FakeTrash::default();
    let report = cleanup::move_selected(&review, &mut backend).unwrap();
    assert_eq!(report.failed, 1);
    assert!(backend.paths.is_empty());
}

#[derive(Default)]
struct FakeTrash {
    paths: Vec<std::path::PathBuf>,
}

impl cleanup::TrashBackend for FakeTrash {
    fn move_to_trash(&mut self, path: &std::path::Path) -> std::io::Result<()> {
        self.paths.push(path.to_path_buf());
        Ok(())
    }
}
