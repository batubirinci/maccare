#[allow(dead_code)]
#[path = "../src/charts.rs"]
mod charts;
#[allow(dead_code)]
#[path = "../src/cleanup.rs"]
mod cleanup;
#[allow(dead_code)]
#[path = "../src/eraser.rs"]
mod eraser;
#[allow(dead_code)]
#[path = "../src/icons.rs"]
mod icons;
#[allow(dead_code)]
#[path = "../src/illustration/mod.rs"]
mod illustration;
#[allow(dead_code)]
#[path = "../src/model.rs"]
mod model;
#[allow(dead_code)]
#[path = "../src/motion.rs"]
mod motion;
#[allow(dead_code)]
#[path = "../src/persistence.rs"]
mod persistence;
#[allow(dead_code)]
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
#[allow(dead_code)]
#[path = "../src/vector.rs"]
mod vector;
#[allow(dead_code)]
#[path = "../src/views/mod.rs"]
mod views;

use std::sync::atomic::AtomicBool;

use egui_kittest::{Harness, kittest::Queryable};

use eframe::egui::accesskit::Role;
use views::common::{
    PresetKind, SelectionPreset, SortKey, preset_applies, reveal_in_finder,
    selection_preset_buttons, sort_selector,
};

#[test]
fn selection_preset_buttons_switch_and_expose_accessible_names() {
    let mut preset = SelectionPreset::Recommended;
    let mut harness = Harness::builder().build_ui(move |ui| {
        selection_preset_buttons(ui, &mut preset);
    });
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Ön seçim: Tümü")
        .click();
    harness.run();
    // All three chips exist with accessible names.
    harness.get_by_label("Ön seçim: Önerilen");
    harness.get_by_label("Ön seçim: Hiçbiri");
}

#[test]
fn sort_selector_exposes_accessible_options() {
    let mut sort = SortKey::Name;
    let mut harness = Harness::builder().build_ui(move |ui| {
        sort_selector(ui, &mut sort);
    });
    harness.run();
    harness.get_by_label("Sıralama: Ad");
    harness.get_by_label("Sıralama: Boyut");
    harness.get_by_label("Sıralama: Tarih");
}

#[test]
fn preset_applies_recommended_selects_cache_like_only() {
    let mut cache_like = vec![false, false];
    preset_applies(
        SelectionPreset::Recommended,
        PresetKind::CacheLike,
        &mut cache_like,
    );
    assert_eq!(cache_like, vec![true, true]);

    let mut document_like = vec![true, true];
    preset_applies(
        SelectionPreset::Recommended,
        PresetKind::DocumentLike,
        &mut document_like,
    );
    assert_eq!(document_like, vec![false, false]);
}

#[test]
fn preset_applies_all_and_none() {
    let mut selected = vec![false, false, false];
    preset_applies(
        SelectionPreset::All,
        PresetKind::DocumentLike,
        &mut selected,
    );
    assert_eq!(selected, vec![true, true, true]);
    preset_applies(SelectionPreset::None, PresetKind::CacheLike, &mut selected);
    assert_eq!(selected, vec![false, false, false]);
}

#[test]
fn reveal_in_finder_fails_safely_for_missing_paths() {
    let missing = std::env::temp_dir().join("maccare-böyle-bir-dosya-yok-42.bin");
    assert!(!reveal_in_finder(&missing));
}

fn fake_browser_result() -> views::browser::BrowserView {
    use scanner::browser::{BrowserCategory, BrowserEntry, BrowserKind, BrowserScanResult};
    use scanner::roots::RootKind;
    use std::time::SystemTime;

    let entry = |category: BrowserCategory, root: RootKind, size: u64| BrowserEntry {
        browser: BrowserKind::Chrome,
        profile: "Default".to_string(),
        category,
        root,
        root_device: 1,
        root_inode: 1,
        relative_path: "Default/dosya".into(),
        size,
        modified: SystemTime::UNIX_EPOCH,
        device: 1,
        inode: 1,
        locked_hint: false,
    };
    let result = BrowserScanResult {
        entries: vec![
            entry(BrowserCategory::Cache, RootKind::ChromeProfiles, 4096),
            entry(BrowserCategory::Cookies, RootKind::ChromeProfiles, 512),
        ],
        issues: Vec::new(),
        inspected: 2,
        cancelled: false,
    };
    views::browser::BrowserView {
        selected: vec![true, true],
        result: Some(result),
        ..Default::default()
    }
}

#[test]
fn browser_review_lists_entries_and_requires_separate_confirmation() {
    let mut view = fake_browser_result();
    let mut harness = Harness::builder().build_ui(move |ui| {
        view.show(ui);
    });
    harness.run();
    harness.get_by_label("Google Chrome · Önbellek");
    harness.get_by_label("Google Chrome · Çerezler");
    harness
        .get_by_role_and_label(Role::Button, "Seçimi Onayla")
        .click();
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Çöp Sepeti'ne Taşı");
    harness.get_by_role_and_label(Role::Button, "Vazgeç");
}

#[test]
fn browser_cookie_selection_shows_whole_file_warning() {
    let mut view = fake_browser_result();
    let mut harness = Harness::builder().build_ui(move |ui| {
        view.show(ui);
    });
    harness.run();
    harness.get_by_label("Uyarı: Çerez temizliği seçilen tarayıcının TÜM çerez dosyasını kapsar.");
}

#[test]
fn presets_have_turkish_titles() {
    assert_eq!(SelectionPreset::Recommended.title(), "Önerilen");
    assert_eq!(SelectionPreset::All.title(), "Tümü");
    assert_eq!(SelectionPreset::None.title(), "Hiçbiri");
    assert_eq!(SortKey::Name.title(), "Ad");
    assert_eq!(SortKey::Size.title(), "Boyut");
    assert_eq!(SortKey::Modified.title(), "Tarih");
}

#[test]
fn app_order_filters_large_apps_and_sorts() {
    use scanner::apps::AppBundle;
    use views::apps::{AppFilter, app_order};

    let bundle = |name: &str, bytes: u64| AppBundle {
        relative_path: name.into(),
        device: 1,
        inode: 1,
        modified: std::time::UNIX_EPOCH,
        logical_bytes: bytes,
        complete: true,
    };
    let bundles = vec![
        bundle("Kucuk.app", 1024),
        bundle("Dev.app", 3 * 1024 * 1024 * 1024),
        bundle("Orta.app", 2 * 1024 * 1024 * 1024),
    ];

    let all = app_order(&bundles, AppFilter::All, 1024 * 1024 * 1024, SortKey::Name);
    assert_eq!(all.len(), 3);
    // Name sort is ascending.
    assert!(
        bundles[all[0]]
            .relative_path
            .to_string_lossy()
            .contains("Dev")
    );

    let large = app_order(
        &bundles,
        AppFilter::Large,
        1024 * 1024 * 1024,
        SortKey::Size,
    );
    assert_eq!(large.len(), 2);
    // Size sort is descending: Dev first.
    assert_eq!(bundles[large[0]].logical_bytes, 3 * 1024 * 1024 * 1024);

    assert_eq!(AppFilter::All.title(), "Tümü");
    assert_eq!(AppFilter::Large.title(), "Büyük uygulamalar");
}

// Keep the AtomicBool import meaningful for future cancel-aware controls.
#[allow(dead_code)]
const _: fn() = || {
    let _ = AtomicBool::new(false);
};
