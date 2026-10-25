#[allow(dead_code)]
#[path = "../src/app.rs"]
mod app;
#[allow(dead_code)]
#[path = "../src/charts.rs"]
mod charts;
#[path = "../src/cleanup.rs"]
#[allow(dead_code)]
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

use eframe::egui;
use egui::accesskit::Role;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};

use app::MacCareApp;

fn harness() -> Harness<'static> {
    let mut app = MacCareApp::default();
    Harness::builder()
        .with_max_steps(600)
        .build_ui(move |ui| app.render(ui))
}

#[test]
fn task4_screens_expose_explicit_controls_in_compact_layout() {
    let mut harness = harness();
    harness.set_size(egui::vec2(390.0, 650.0));
    harness.run();
    for (destination, control) in [
        (
            model::Destination::Applications,
            "Uygulamalar klasörünü seç",
        ),
        (model::Destination::Startup, "Başlangıç öğelerini tara"),
        (model::Destination::System, "Sistem bilgilerini yenile"),
        (
            model::Destination::Statistics,
            "Yerel istatistikleri yenile",
        ),
    ] {
        harness.get_by_label("Araçlar").click();
        harness.run();
        harness
            .get_by_role_and_label(Role::Button, destination.title())
            .click();
        harness.run();
        harness.get_by_role_and_label(Role::Button, control);
    }
    let temp = tempfile::tempdir().unwrap();
    let store = persistence::LocalStore::new(temp.path().canonicalize().unwrap()).unwrap();
    let mut settings = views::settings::SettingsView::default();
    let mut settings_harness = Harness::builder().with_max_steps(600).build_ui(move |ui| {
        let _keep_temp_alive = &temp;
        settings.show(ui, Some(&store), icons::set());
    });
    settings_harness.set_size(egui::vec2(390.0, 650.0));
    settings_harness.run();
    settings_harness.get_by_role_and_label(Role::Button, "Ayarları kaydet");
}

#[test]
fn selected_folder_destinations_offer_a_folder_picker() {
    let mut app = MacCareApp::default();
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui(move |ui| app.render(ui));
    for destination in [
        "Gereksiz Dosyaları Temizleyin",
        "Yinelenen Dosyaları Bulun",
        "Fotoğrafları Analiz Edin",
    ] {
        harness
            .get_by_role_and_label(Role::Button, destination)
            .click();
        harness.run();
        harness.get_by_role_and_label(Role::Button, "Klasör seç");
    }
}

#[test]
fn duplicate_review_shows_visible_group_heading_and_keeper_control() {
    use std::{fs, sync::atomic::AtomicBool};
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("a"), b"same").unwrap();
    fs::write(folder.path().join("b"), b"same").unwrap();
    let root =
        scanner::selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    let result = scanner::duplicates::scan(
        root,
        &scanner::duplicates::DuplicateOptions::default(),
        &AtomicBool::new(false),
        |_| {},
    );
    let mut view =
        views::selected_folder::FolderView::new(views::selected_folder::FolderMode::Duplicates);
    view.result = Some(views::selected_folder::FolderResult::Duplicates(result));
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, view| view.show(ui), view);
    harness.set_size(egui::vec2(390.0, 600.0));
    harness.run();
    harness.get_by_label("Grup 1 · 2 kopya");
    assert!(harness.get_all_by_role(Role::RadioButton).count() >= 2);
}

#[test]
fn photo_review_shows_size_dimensions_and_status_as_visible_labels() {
    use std::{fs, sync::atomic::AtomicBool};
    let folder = tempfile::tempdir().unwrap();
    fs::write(
        folder.path().join("good.png"),
        include_bytes!("fixtures/one-pixel.png"),
    )
    .unwrap();
    let root =
        scanner::selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    let result = scanner::photos::scan(root, &AtomicBool::new(false), |_| {});
    let mut view =
        views::selected_folder::FolderView::new(views::selected_folder::FolderMode::Photos);
    view.result = Some(views::selected_folder::FolderResult::Photos(result));
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, view| view.show(ui), view);
    harness.set_size(egui::vec2(390.0, 600.0));
    harness.run();
    harness.get_by_label("69 bayt");
    harness.get_by_label("1 × 1 · okunabilir");
}

#[test]
fn large_duplicate_review_keeps_fixed_rows_and_reaches_final_group() {
    use std::{fs, sync::atomic::AtomicBool};
    let folder = tempfile::tempdir().unwrap();
    for index in 0..24 {
        let payload = format!("pair-{index:02}");
        fs::write(folder.path().join(format!("a-{index:02}")), &payload).unwrap();
        fs::write(folder.path().join(format!("b-{index:02}")), &payload).unwrap();
    }
    let root_path = folder.path().canonicalize().unwrap();
    let root = scanner::selected::SelectedRoot::open(&root_path).unwrap();
    let result = scanner::duplicates::scan(
        root,
        &scanner::duplicates::DuplicateOptions::default(),
        &AtomicBool::new(false),
        |_| {},
    );
    assert_eq!(result.groups.len(), 24);
    let mut view =
        views::selected_folder::FolderView::new(views::selected_folder::FolderMode::Duplicates);
    view.result = Some(views::selected_folder::FolderResult::Duplicates(result));
    let mut harness = Harness::builder().with_max_steps(600).build_ui_state(
        |ui, view| {
            ui.spacing_mut().item_spacing.y = 0.0;
            view.show(ui);
        },
        view,
    );
    harness.set_size(egui::vec2(360.0, 600.0));
    harness.run();
    let first = harness.get_by_label("Grup 1 · 2 kopya").rect();
    let second = harness.get_by_label("Grup 2 · 2 kopya").rect();
    assert!(
        (second.min.y - first.min.y - 162.0).abs() <= 3.0,
        "row span: {}",
        second.min.y - first.min.y
    );
    assert!(harness.get_all_by_role(Role::RadioButton).count() < 20);
    let keep_label = format!("Tut: {} · 7 bayt", root_path.join("a-00").display());
    harness
        .get_by_role_and_label(Role::RadioButton, &keep_label)
        .click();
    harness.run();
    let remove_label = format!("{} · 7 bayt", root_path.join("b-00").display());
    harness
        .get_by_role_and_label(Role::CheckBox, &remove_label)
        .click();
    harness.run();
    let Some(views::selected_folder::FolderResult::Duplicates(result)) = &harness.state().result
    else {
        panic!("duplicate review was lost");
    };
    assert_eq!(result.groups[0].keep, Some(0));
    assert_eq!(result.groups[0].selected, vec![false, true]);
    for _ in 0..100 {
        if harness
            .query_all_by_label("Grup 24 · 2 kopya")
            .next()
            .is_some()
        {
            break;
        }
        let visible = (1..=24)
            .find(|index| {
                harness
                    .query_all_by_label(&format!("Grup {index} · 2 kopya"))
                    .next()
                    .is_some()
            })
            .expect("some group remains visible while scrolling");
        harness
            .get_by_label(&format!("Grup {visible} · 2 kopya"))
            .scroll_down();
        harness.run();
    }
    harness.get_by_label("Grup 24 · 2 kopya");
    assert!(harness.get_all_by_role(Role::RadioButton).count() < 20);
}

#[test]
fn large_photo_review_keeps_fixed_rows_and_reaches_final_metadata() {
    use std::{fs, sync::atomic::AtomicBool};
    let folder = tempfile::tempdir().unwrap();
    for index in 0..32 {
        fs::write(
            folder.path().join(format!("photo-{index:02}.png")),
            include_bytes!("fixtures/one-pixel.png"),
        )
        .unwrap();
    }
    let root_path = folder.path().canonicalize().unwrap();
    let root = scanner::selected::SelectedRoot::open(&root_path).unwrap();
    let mut result = scanner::photos::scan(root, &AtomicBool::new(false), |_| {});
    assert_eq!(result.images.len(), 32);
    result
        .images
        .sort_by(|left, right| left.file.relative_path.cmp(&right.file.relative_path));
    let final_path = result
        .root
        .path
        .join(&result.images.last().unwrap().file.relative_path)
        .display()
        .to_string();
    let mut view =
        views::selected_folder::FolderView::new(views::selected_folder::FolderMode::Photos);
    view.result = Some(views::selected_folder::FolderResult::Photos(result));
    let mut harness = Harness::builder().with_max_steps(600).build_ui_state(
        |ui, view| {
            ui.spacing_mut().item_spacing.y = 0.0;
            view.show(ui);
        },
        view,
    );
    harness.set_size(egui::vec2(360.0, 600.0));
    harness.run();
    let sizes = harness
        .get_all_by_label("69 bayt")
        .map(|node| node.rect())
        .collect::<Vec<_>>();
    assert!(sizes.len() >= 2);
    assert!(
        (sizes[1].min.y - sizes[0].min.y - 68.0).abs() <= 3.0,
        "row span: {}",
        sizes[1].min.y - sizes[0].min.y
    );
    assert!(harness.get_all_by_role(Role::CheckBox).count() < 20);
    for _ in 0..100 {
        if harness
            .query_all_by_role_and_label(Role::CheckBox, &final_path)
            .next()
            .is_some()
        {
            break;
        }
        let visible = (0..32)
            .find(|index| {
                let path = root_path.join(format!("photo-{index:02}.png"));
                harness
                    .query_all_by_role_and_label(Role::CheckBox, &path.display().to_string())
                    .next()
                    .is_some()
            })
            .expect("some photo remains visible while scrolling");
        let path = root_path.join(format!("photo-{visible:02}.png"));
        harness
            .get_by_role_and_label(Role::CheckBox, &path.display().to_string())
            .scroll_down();
        harness.run();
    }
    let final_y = harness
        .get_by_role_and_label(Role::CheckBox, &final_path)
        .rect()
        .min
        .y;
    for label in ["69 bayt", "1 × 1 · okunabilir"] {
        let in_final_row = harness
            .get_all_by_label(label)
            .filter(|node| {
                let y = node.rect().min.y;
                final_y <= y && y < final_y + 68.0
            })
            .count();
        assert_eq!(
            in_final_row,
            1,
            "expected exactly one `{label}` label in final photo row [{final_y}, {})",
            final_y + 68.0
        );
    }
    assert!(harness.get_all_by_role(Role::CheckBox).count() < 20);
}

#[test]
fn selected_scan_rejects_replacement_until_cancelled_worker_finishes() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let mut view =
        views::selected_folder::FolderView::new(views::selected_folder::FolderMode::Clutter);
    view.start_scan_path(&first.path().canonicalize().unwrap())
        .unwrap();
    assert!(
        view.start_scan_path(&second.path().canonicalize().unwrap())
            .is_err()
    );
    view.cancel_scan();
    for _ in 0..200 {
        view.poll_workers();
        if !view.scan_active() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(!view.scan_active());
    assert!(
        view.start_scan_path(&second.path().canonicalize().unwrap())
            .is_ok()
    );
}

#[test]
fn selected_cleanup_runs_off_ui_thread_and_invalidates_review_after_cancel() {
    use std::{
        fs,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
            mpsc,
        },
    };
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join("first"), b"first").unwrap();
    fs::write(home.path().join("second"), b"second").unwrap();
    let root = scanner::selected::SelectedRoot::open(&home.path().canonicalize().unwrap()).unwrap();
    let mut result = scanner::selected::scan_clutter(
        root,
        0,
        std::time::Duration::ZERO,
        std::time::SystemTime::now(),
        &std::sync::atomic::AtomicBool::new(false),
        |_| {},
    );
    result.selected.fill(true);
    let mut view =
        views::selected_folder::FolderView::new(views::selected_folder::FolderMode::Clutter);
    view.result = Some(views::selected_folder::FolderResult::Clutter(result));
    view.prepare_confirmation().unwrap();
    let home_capability =
        scanner::open_verified_home(&home.path().canonicalize().unwrap()).unwrap();
    let (entered_sender, entered_receiver) = mpsc::channel();
    let (release_sender, release_receiver) = mpsc::channel();
    let calls = Arc::new(AtomicUsize::new(0));
    view.start_cleanup_with(
        home_capability,
        BlockingSelectedTrash {
            entered_sender,
            release_receiver,
            calls: Arc::clone(&calls),
        },
    )
    .unwrap();
    entered_receiver
        .recv_timeout(std::time::Duration::from_secs(2))
        .unwrap();
    assert!(view.cleanup_active());
    assert!(view.result.is_none());
    assert!(
        view.start_scan_path(&home.path().canonicalize().unwrap())
            .is_err()
    );
    view.cancel_cleanup();
    release_sender.send(()).unwrap();
    for _ in 0..10_000 {
        view.poll_workers();
        if !view.cleanup_active() {
            break;
        }
        std::thread::yield_now();
    }
    assert!(!view.cleanup_active());
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    let report = view.report.as_ref().unwrap();
    assert_eq!((report.moved, report.cancelled), (1, 1));
    assert!(view.result.is_none());
    assert!(view.prepare_confirmation().is_err());
}

#[test]
fn cancelling_selected_confirmation_starts_no_worker_or_backend_call() {
    use std::{
        fs,
        sync::{
            Arc,
            atomic::{AtomicBool, AtomicUsize, Ordering},
        },
    };
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join("candidate"), b"candidate").unwrap();
    let root = scanner::selected::SelectedRoot::open(&home.path().canonicalize().unwrap()).unwrap();
    let mut result = scanner::selected::scan_clutter(
        root,
        0,
        std::time::Duration::ZERO,
        std::time::SystemTime::now(),
        &AtomicBool::new(false),
        |_| {},
    );
    result.selected.fill(true);
    let mut view =
        views::selected_folder::FolderView::new(views::selected_folder::FolderMode::Clutter);
    view.result = Some(views::selected_folder::FolderResult::Clutter(result));
    view.prepare_confirmation().unwrap();
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, view| view.show(ui), view);
    harness.set_size(egui::vec2(500.0, 600.0));
    harness.run();
    harness.get_by_role_and_label(Role::Button, "İptal").click();
    harness.run();
    let calls = Arc::new(AtomicUsize::new(0));
    let home_capability =
        scanner::open_verified_home(&home.path().canonicalize().unwrap()).unwrap();
    assert!(
        harness
            .state_mut()
            .start_cleanup_with(home_capability, CountingSelectedTrash(Arc::clone(&calls)),)
            .is_err()
    );
    assert!(!harness.state().cleanup_active());
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    assert!(home.path().join("candidate").exists());
}

struct CountingSelectedTrash(std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl cleanup::SelectedTrashBackend for CountingSelectedTrash {
    fn move_selected(
        &mut self,
        _home: &cap_std::fs::Dir,
        _root: &scanner::selected::SelectedRoot,
        _file: &scanner::selected::SelectedFile,
    ) -> std::io::Result<()> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    }
}

#[test]
fn selected_folder_issues_render_only_visible_rows() {
    let folder = tempfile::tempdir().unwrap();
    let root =
        scanner::selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    let mut result = scanner::selected::scan_clutter(
        root,
        u64::MAX,
        std::time::Duration::MAX,
        std::time::SystemTime::now(),
        &std::sync::atomic::AtomicBool::new(false),
        |_| {},
    );
    result.issues = (0..1_000)
        .map(|index| format!("denied-{index:04}"))
        .collect();
    let mut view =
        views::selected_folder::FolderView::new(views::selected_folder::FolderMode::Clutter);
    view.result = Some(views::selected_folder::FolderResult::Clutter(result));
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, view| view.show(ui), view);
    harness.set_size(egui::vec2(360.0, 600.0));
    harness.run();
    assert!(harness.get_all_by_label_contains("Atlandı:").count() < 30);
    harness.get_by_label("Atlanan öğeler (1000)");
}

struct BlockingSelectedTrash {
    entered_sender: std::sync::mpsc::Sender<()>,
    release_receiver: std::sync::mpsc::Receiver<()>,
    calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

impl cleanup::SelectedTrashBackend for BlockingSelectedTrash {
    fn move_selected(
        &mut self,
        _home: &cap_std::fs::Dir,
        _root: &scanner::selected::SelectedRoot,
        _file: &scanner::selected::SelectedFile,
    ) -> std::io::Result<()> {
        self.calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.entered_sender.send(()).unwrap();
        self.release_receiver.recv().unwrap();
        Ok(())
    }
}

#[test]
fn starts_on_overview_with_brand_and_safe_operation_notice() {
    let harness = harness();
    harness.get_by_label("MacCare");
    harness.get_by_role_and_label(Role::Button, "Genel Bakış");
    harness.get_by_label("MacCare Sistem Bakımı");
    harness.get_by_label("Hızlı Temizlik Hedefleri");
    harness.get_by_label("Canlı Sistem Durumu");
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
    harness.event(egui::Event::Key {
        key: egui::Key::Num2,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    });
    harness.run();
    // Cmd+2 must switch to Quick Clean, not only add a matching label.
    harness.get_by_role_and_label(Role::Button, "Taramayı başlat");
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
            .get_all_by_label("Başlangıç öğelerini macOS ayarlarında yönetin.")
            .next()
            .unwrap()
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
    harness.get_by_label("⏺");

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
        "Hızlı Taramayı Başlat",
        "Derin Analiz (Deep Scan)",
        "Tümünü Seç",
        "Hemen Boşalt",
        "Sistem İzlemeyi Aç",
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
    let config = ScanConfig::for_home(
        home.path().canonicalize().unwrap(),
        Duration::ZERO,
        SystemTime::now(),
    );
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
    let config = scanner::ScanConfig::for_home(
        home.path().canonicalize().unwrap(),
        Duration::ZERO,
        SystemTime::now(),
    );
    let result = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    assert_eq!(result.candidates.len(), 1);
    assert_eq!(
        result.candidates[0].relative_path,
        std::path::PathBuf::from("safe.tmp")
    );
}

#[test]
fn scan_rejects_a_symlinked_library_ancestor() {
    use std::{
        fs,
        os::unix::fs::symlink,
        sync::atomic::AtomicBool,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::create_dir_all(outside.path().join("Caches")).unwrap();
    fs::write(outside.path().join("Caches/private"), b"private").unwrap();
    symlink(outside.path(), home.path().join("Library")).unwrap();
    let config = scanner::ScanConfig::for_home(
        home.path().canonicalize().unwrap(),
        Duration::ZERO,
        SystemTime::now(),
    );
    let result = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    assert!(
        result.candidates.is_empty(),
        "scanner escaped a symlinked Library ancestor"
    );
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
    let config = scanner::ScanConfig::for_home(
        home.path().canonicalize().unwrap(),
        Duration::ZERO,
        SystemTime::now(),
    );
    let result = scanner::scan(&config, &cancelled, |_| {});
    assert!(result.cancelled);
    assert!(result.candidates.is_empty());
}

#[test]
fn cancellation_during_progress_returns_empty_then_a_fresh_scan_can_restart() {
    use std::{
        fs,
        sync::atomic::AtomicBool,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let cache = home.path().join("Library/Caches");
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("one"), b"1").unwrap();
    fs::write(cache.join("two"), b"2").unwrap();
    let config = scanner::ScanConfig::for_home(
        home.path().canonicalize().unwrap(),
        Duration::ZERO,
        SystemTime::now(),
    );
    let cancelled = AtomicBool::new(false);
    let first = scanner::scan(&config, &cancelled, |event| {
        if matches!(event, scanner::ScanEvent::Progress { .. }) {
            cancelled.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    });
    assert!(first.cancelled);
    assert!(first.candidates.is_empty());
    let restarted = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    assert!(!restarted.cancelled);
    assert_eq!(restarted.candidates.len(), 2);
}

#[test]
fn category_selection_updates_all_local_candidates_and_browser_categories_stay_off() {
    use std::{
        fs,
        sync::atomic::AtomicBool,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let cache = home.path().join("Library/Caches");
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("one"), b"1").unwrap();
    fs::write(cache.join("two"), b"2").unwrap();
    let config = scanner::ScanConfig::for_home(
        home.path().canonicalize().unwrap(),
        Duration::ZERO,
        SystemTime::now(),
    );
    let mut review = scanner::scan(&config, &AtomicBool::new(false), |_| {}).review;
    assert!(review.category_selected(model::CleanCategory::Caches));
    review.set_category_selected(model::CleanCategory::Caches, false);
    assert_eq!(review.selected_count(), 0);
    assert!(!review.category_selected(model::CleanCategory::BrowserCookies));
    assert!(!review.category_selected(model::CleanCategory::BrowserHistory));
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
        home.path().canonicalize().unwrap(),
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
    let config = scanner::ScanConfig::for_home(
        home.path().canonicalize().unwrap(),
        Duration::ZERO,
        SystemTime::now(),
    );
    let result = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    let mut backend = FakeTrash::default();
    let capability_home = result.home.as_deref().unwrap();
    assert!(cleanup::move_selected(capability_home, &result.review, &mut backend).is_err());
    assert!(backend.paths.is_empty());
    let mut review = result.review;
    review.confirmed = true;
    fs::write(&file, b"changed and longer").unwrap();
    let report = cleanup::move_selected(capability_home, &review, &mut backend).unwrap();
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
    let config = scanner::ScanConfig::for_home(
        home.path().canonicalize().unwrap(),
        Duration::ZERO,
        SystemTime::now(),
    );
    let result = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    let capability_home = result.home.as_deref().unwrap();
    let mut review = result.review;
    review.confirmed = true;
    fs::remove_file(&file).unwrap();
    symlink(outside.path(), &file).unwrap();
    let mut backend = FakeTrash::default();
    let report = cleanup::move_selected(capability_home, &review, &mut backend).unwrap();
    assert_eq!(report.failed, 1);
    assert!(backend.paths.is_empty());
}

#[test]
fn confirmed_selected_file_reaches_fake_trash_backend() {
    use std::{
        fs,
        sync::atomic::AtomicBool,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let cache = home.path().join("Library/Caches");
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("old"), b"safe").unwrap();
    let config = scanner::ScanConfig::for_home(
        home.path().canonicalize().unwrap(),
        Duration::ZERO,
        SystemTime::now(),
    );
    let mut result = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    result.review.confirmed = true;
    let mut backend = FakeTrash::default();
    let report = cleanup::move_selected(
        result.home.as_deref().unwrap(),
        &result.review,
        &mut backend,
    )
    .unwrap();
    assert_eq!(report.moved, 1);
    assert_eq!(backend.paths, vec![std::path::PathBuf::from("old")]);
}

#[test]
fn replaced_descendant_directory_is_rejected_before_trash() {
    use std::{
        fs,
        os::unix::fs::symlink,
        sync::atomic::AtomicBool,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let nested = home.path().join("Library/Caches/Nested");
    fs::create_dir_all(&nested).unwrap();
    fs::write(nested.join("old"), b"safe").unwrap();
    fs::write(outside.path().join("old"), b"outside").unwrap();
    let config = scanner::ScanConfig::for_home(
        home.path().canonicalize().unwrap(),
        Duration::ZERO,
        SystemTime::now(),
    );
    let result = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    let mut review = result.review;
    review.confirmed = true;
    fs::remove_dir_all(&nested).unwrap();
    symlink(outside.path(), &nested).unwrap();
    let mut backend = FakeTrash::default();
    let report =
        cleanup::move_selected(result.home.as_deref().unwrap(), &review, &mut backend).unwrap();
    assert_eq!(report.failed, 1);
    assert!(backend.paths.is_empty());
}

#[test]
fn scan_issues_are_not_duplicated_as_progress_events() {
    use std::{
        os::unix::fs::symlink,
        sync::atomic::AtomicBool,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    symlink(outside.path(), home.path().join("Library")).unwrap();
    let config = scanner::ScanConfig::for_home(
        home.path().canonicalize().unwrap(),
        Duration::ZERO,
        SystemTime::now(),
    );
    let mut progress_count = 0;
    let result = scanner::scan(&config, &AtomicBool::new(false), |event| {
        if matches!(event, scanner::ScanEvent::Progress { .. }) {
            progress_count += 1;
        }
    });
    assert_eq!(result.issues.len(), scanner::roots::user_roots().len());
    assert_eq!(progress_count, 0);
}

#[test]
fn denied_root_open_is_recorded_while_other_allowed_root_still_scans() {
    use std::{
        fs,
        sync::atomic::AtomicBool,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let library = home.path().join("Library");
    fs::create_dir_all(library.join("Caches")).unwrap();
    fs::create_dir_all(library.join("Logs")).unwrap();
    fs::write(library.join("Caches/cache-file"), b"cache").unwrap();
    fs::write(library.join("Logs/log-file"), b"log").unwrap();
    let config = scanner::ScanConfig::for_home(
        home.path().canonicalize().unwrap(),
        Duration::ZERO,
        SystemTime::now(),
    );
    let result = scanner::scan_with_root_opener(
        &config,
        &AtomicBool::new(false),
        |home_dir, kind| {
            if kind == scanner::roots::RootKind::Caches {
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "fixture permission denial",
                ))
            } else {
                scanner::open_root(home_dir, kind)
            }
        },
        |_| {},
    );
    assert_eq!(result.candidates.len(), 1);
    assert_eq!(result.candidates[0].category, model::CleanCategory::Logs);
    assert_eq!(result.issues.len(), 1);
    assert!(result.issues[0].contains("fixture permission denial"));
}

#[test]
fn mismatched_candidate_device_is_rejected_before_trash_backend() {
    use std::{
        fs,
        sync::atomic::AtomicBool,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let cache = home.path().join("Library/Caches");
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("candidate"), b"data").unwrap();
    let config = scanner::ScanConfig::for_home(
        home.path().canonicalize().unwrap(),
        Duration::ZERO,
        SystemTime::now(),
    );
    let mut result = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    result.review.confirmed = true;
    result.review.candidates[0].identity.device = u64::MAX;
    let mut backend = FakeTrash::default();
    let report = cleanup::move_selected(
        result.home.as_deref().unwrap(),
        &result.review,
        &mut backend,
    )
    .unwrap();
    assert_eq!(report.failed, 1);
    assert!(backend.paths.is_empty());
    assert!(scanner::ensure_same_device(1, 2).is_err());
}

#[test]
fn production_trash_move_preserves_collision_and_uses_another_destination_name() {
    use std::{
        fs,
        sync::atomic::AtomicBool,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let cache = home.path().join("Library/Caches");
    let trash_dir = home.path().join(".Trash");
    fs::create_dir_all(&cache).unwrap();
    fs::create_dir_all(&trash_dir).unwrap();
    fs::write(cache.join("old"), b"selected bytes").unwrap();
    let config = scanner::ScanConfig::for_home(
        home.path().canonicalize().unwrap(),
        Duration::ZERO,
        SystemTime::now(),
    );
    let mut result = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    result.review.confirmed = true;
    let collision = trash_dir.join(format!("maccare-{}-0-old", std::process::id()));
    fs::write(&collision, b"pre-existing bytes").unwrap();
    let mut backend = cleanup::SystemTrash::default();
    let report = cleanup::move_selected(
        result.home.as_deref().unwrap(),
        &result.review,
        &mut backend,
    )
    .unwrap();
    assert_eq!(report.moved, 1);
    assert_eq!(fs::read(&collision).unwrap(), b"pre-existing bytes");
    let moved = fs::read_dir(&trash_dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| *path != collision)
        .unwrap();
    assert_eq!(fs::read(moved).unwrap(), b"selected bytes");
}

#[test]
fn production_trash_move_rejects_a_source_swapped_after_revalidation() {
    use std::{
        fs,
        sync::atomic::AtomicBool,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let cache = home.path().join("Library/Caches");
    let trash_dir = home.path().join(".Trash");
    fs::create_dir_all(&cache).unwrap();
    fs::create_dir_all(&trash_dir).unwrap();
    let source = cache.join("old");
    let preserved = cache.join("reviewed-original");
    fs::write(&source, b"reviewed bytes").unwrap();
    let config = scanner::ScanConfig::for_home(
        home.path().canonicalize().unwrap(),
        Duration::ZERO,
        SystemTime::now(),
    );
    let result = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    let candidate = &result.candidates[0];
    let home_capability = result.home.as_deref().unwrap();
    let mut backend = cleanup::SystemTrash::default();
    let error = backend
        .move_to_trash_with_hook(home_capability, candidate, || {
            fs::rename(&source, &preserved).unwrap();
            fs::write(&source, b"replacement bytes").unwrap();
        })
        .unwrap_err();
    assert!(error.to_string().contains("changed"));
    assert_eq!(fs::read(&preserved).unwrap(), b"reviewed bytes");
    assert_eq!(fs::read(&source).unwrap(), b"replacement bytes");
    assert_eq!(fs::read_dir(trash_dir).unwrap().count(), 0);
}

#[test]
fn final_rename_race_is_detected_and_replacement_is_exclusively_restored() {
    use std::{
        fs,
        sync::atomic::AtomicBool,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let cache = home.path().join("Library/Caches");
    let trash_dir = home.path().join(".Trash");
    fs::create_dir_all(&cache).unwrap();
    fs::create_dir_all(&trash_dir).unwrap();
    let source = cache.join("old");
    let reviewed = cache.join("reviewed-original");
    fs::write(&source, b"reviewed bytes").unwrap();
    let config = scanner::ScanConfig::for_home(
        home.path().canonicalize().unwrap(),
        Duration::ZERO,
        SystemTime::now(),
    );
    let result = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    let mut backend = cleanup::SystemTrash::default();
    let error = backend
        .move_to_trash_with_hooks(
            result.home.as_deref().unwrap(),
            &result.candidates[0],
            || {},
            || {
                fs::rename(&source, &reviewed).unwrap();
                fs::write(&source, b"replacement bytes").unwrap();
            },
        )
        .unwrap_err();
    assert!(error.to_string().contains("identity mismatch"));
    assert_eq!(fs::read(&reviewed).unwrap(), b"reviewed bytes");
    assert_eq!(fs::read(&source).unwrap(), b"replacement bytes");
    assert_eq!(fs::read_dir(trash_dir).unwrap().count(), 0);
}

#[test]
fn quick_clean_outcome_label_includes_path_error_and_trash_recovery_location() {
    let label = views::quick_clean::QuickCleanView::format_outcome(
        std::path::Path::new("Caches/old.log"),
        &Err(
            "moved item identity mismatch; restore failed; item remains at .Trash/item-123"
                .to_owned(),
        ),
    );
    assert!(label.contains("Caches/old.log"));
    assert!(label.contains(".Trash/item-123"));
    assert!(label.contains("restore failed"));
}

#[test]
fn scan_progress_is_coalesced_to_the_latest_inspected_count() {
    let progress = views::quick_clean::ScanProgress::default();
    for inspected in 1..=999 {
        progress.publish(inspected);
    }
    assert_eq!(progress.current(), 960);
}

#[test]
fn quick_clean_polls_at_most_one_result_and_rescan_resets_old_state() {
    let first = scanner::ScanResult {
        candidates: vec![],
        review: model::ReviewState::new(vec![]),
        issues: vec![],
        cancelled: false,
        inspected: 2,
        home: None,
    };
    let second = scanner::ScanResult {
        inspected: 99,
        ..first.clone()
    };
    let (sender, receiver) = std::sync::mpsc::sync_channel(2);
    sender.send(scanner::ScanEvent::Finished(first)).unwrap();
    sender.send(scanner::ScanEvent::Finished(second)).unwrap();
    let mut view = views::quick_clean::QuickCleanView {
        receiver: Some(receiver),
        report: Some(cleanup::CleanupReport::default()),
        confirm: true,
        inspected: 900,
        ..Default::default()
    };
    view.poll_scan_result();
    assert_eq!(view.result.as_ref().unwrap().inspected, 2);
    assert_eq!(
        view.last_poll_count, 1,
        "one frame may process at most one channel result"
    );
    view.reset_for_new_scan();
    assert!(view.result.is_none());
    assert!(view.report.is_none());
    assert!(!view.confirm);
    assert_eq!(view.inspected, 0);
}

#[test]
fn large_quick_clean_lists_virtualize_rows_but_keep_a_candidate_accessible() {
    use std::{path::PathBuf, time::SystemTime};
    let candidates = (0..1_000)
        .map(|index| scanner::FileCandidate {
            relative_path: PathBuf::from(format!("item-{index:04}.log")),
            root: scanner::roots::RootKind::Caches,
            root_device: 1,
            root_inode: 2,
            category: model::CleanCategory::Caches,
            identity: scanner::FileIdentity {
                size: index as u64 + 1,
                modified: SystemTime::now(),
                device: 1,
                inode: index as u64 + 3,
            },
        })
        .collect::<Vec<_>>();
    let report = cleanup::CleanupReport {
        failed: candidates.len(),
        outcomes: candidates
            .iter()
            .map(|candidate| {
                (
                    PathBuf::from("~/Library/Caches").join(&candidate.relative_path),
                    Err("test failure".to_owned()),
                )
            })
            .collect(),
        ..Default::default()
    };
    let result = scanner::ScanResult {
        review: model::ReviewState::new(candidates.clone()),
        candidates,
        issues: vec![],
        cancelled: false,
        inspected: 1_000,
        home: None,
    };
    let view = views::quick_clean::QuickCleanView {
        result: Some(result),
        report: Some(report),
        ..Default::default()
    };
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, view| view.show(ui, 0.0, true), view);
    harness.set_size(egui::vec2(360.0, 600.0));
    harness.run();

    let candidate_rows = harness.get_all_by_role(Role::CheckBox).count();
    let outcome_rows = harness.get_all_by_label_contains("Taşınamadı:").count();
    assert!(
        candidate_rows < 40,
        "candidate rows were not viewport bounded: {candidate_rows}"
    );
    assert!(
        outcome_rows < 40,
        "outcome rows were not viewport bounded: {outcome_rows}"
    );

    let first_outcome = "Taşınamadı: ~/Library/Caches/item-0000.log · test failure";
    harness.get_by_label(first_outcome);
    let first_row = "~/Library/Caches/item-0000.log · 1 bayt";
    harness
        .get_by_role_and_label(Role::CheckBox, first_row)
        .click();
    harness.run();
    assert!(!harness.state().result.as_ref().unwrap().review.selected[0]);
    let first_row_node = harness.get_by_role_and_label(Role::CheckBox, first_row);
    for _ in 0..20 {
        first_row_node.scroll_down();
    }
    harness.run();
    assert_eq!(
        harness.query_all_by_label(first_row).count(),
        0,
        "the candidate list should scroll independently"
    );
    let visible_after_scroll = (0..1_000)
        .filter(|index| {
            let label = format!("~/Library/Caches/item-{index:04}.log · {} bayt", index + 1);
            harness
                .query_all_by_role_and_label(Role::CheckBox, &label)
                .next()
                .is_some()
        })
        .collect::<Vec<_>>();
    assert!(visible_after_scroll.iter().any(|index| *index > 0));
    assert!(harness.get_all_by_role(Role::CheckBox).count() < 40);

    let first_outcome_node = harness.get_by_label(first_outcome);
    for _ in 0..20 {
        first_outcome_node.scroll_down();
    }
    harness.run();
    assert_eq!(harness.query_all_by_label(first_outcome).count(), 0);
    let visible_outcomes_after_scroll = (0..1_000)
        .filter(|index| {
            let label = format!("Taşınamadı: ~/Library/Caches/item-{index:04}.log · test failure");
            harness.query_all_by_label(&label).next().is_some()
        })
        .collect::<Vec<_>>();
    assert!(visible_outcomes_after_scroll.iter().any(|index| *index > 0));
    let final_outcome = "Taşınamadı: ~/Library/Caches/item-0999.log · test failure";
    for _ in 0..400 {
        if harness.query_all_by_label(final_outcome).next().is_some() {
            break;
        }
        let visible_index = (0..1_000)
            .find(|index| {
                let label =
                    format!("Taşınamadı: ~/Library/Caches/item-{index:04}.log · test failure");
                harness.query_all_by_label(&label).next().is_some()
            })
            .expect("at least one outcome row remains visible");
        let visible_label =
            format!("Taşınamadı: ~/Library/Caches/item-{visible_index:04}.log · test failure");
        harness.get_by_label(&visible_label).scroll_down();
        harness.run();
    }
    harness.get_by_label(final_outcome);
}

#[test]
fn cleanup_report_keeps_each_full_path_independent_of_later_selection_changes() {
    use std::{
        fs,
        sync::atomic::AtomicBool,
        time::{Duration, SystemTime},
    };
    let home = tempfile::tempdir().unwrap();
    let caches = home.path().join("Library/Caches");
    let logs = home.path().join("Library/Logs");
    fs::create_dir_all(&caches).unwrap();
    fs::create_dir_all(&logs).unwrap();
    fs::write(caches.join("cache.log"), b"cache").unwrap();
    fs::write(logs.join("app.log"), b"log").unwrap();
    let config = scanner::ScanConfig::for_home(
        home.path().canonicalize().unwrap(),
        Duration::ZERO,
        SystemTime::now(),
    );
    let mut scan = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    scan.review.confirmed = true;
    let mut backend = FakeTrash {
        fail_path: Some(std::path::PathBuf::from("app.log")),
        ..Default::default()
    };
    let report =
        cleanup::move_selected(scan.home.as_deref().unwrap(), &scan.review, &mut backend).unwrap();
    assert_eq!(
        report.outcomes[0].0,
        std::path::PathBuf::from("~/Library/Caches/cache.log")
    );
    assert_eq!(
        report.outcomes[1].0,
        std::path::PathBuf::from("~/Library/Logs/app.log")
    );
    assert!(report.outcomes[0].1.is_ok());
    assert!(
        report.outcomes[1]
            .1
            .as_ref()
            .unwrap_err()
            .contains("fixture failure")
    );
    scan.review
        .set_category_selected(model::CleanCategory::Caches, false);
    scan.review
        .set_category_selected(model::CleanCategory::Logs, false);
    assert_eq!(
        report.outcomes[0].0,
        std::path::PathBuf::from("~/Library/Caches/cache.log")
    );
    assert_eq!(
        report.outcomes[1].0,
        std::path::PathBuf::from("~/Library/Logs/app.log")
    );
}

#[test]
fn long_virtualized_rows_keep_full_accessible_text_without_growing_row_height() {
    use std::{path::PathBuf, time::SystemTime};
    let long_name = format!("{}.log", "nested-component-".repeat(12));
    let relative_path = PathBuf::from(&long_name);
    let candidate = scanner::FileCandidate {
        relative_path: relative_path.clone(),
        root: scanner::roots::RootKind::Caches,
        root_device: 1,
        root_inode: 2,
        category: model::CleanCategory::Caches,
        identity: scanner::FileIdentity {
            size: 42,
            modified: SystemTime::now(),
            device: 1,
            inode: 3,
        },
    };
    let full_path = format!("~/Library/Caches/{long_name}");
    let long_error = format!(
        "restore failed; item remains at .Trash/{}",
        "unique-destination-".repeat(12)
    );
    let result = scanner::ScanResult {
        candidates: vec![candidate.clone()],
        review: model::ReviewState::new(vec![candidate]),
        issues: vec![],
        cancelled: false,
        inspected: 1,
        home: None,
    };
    let report = cleanup::CleanupReport {
        failed: 1,
        outcomes: vec![(PathBuf::from(full_path.clone()), Err(long_error.clone()))],
        ..Default::default()
    };
    let view = views::quick_clean::QuickCleanView {
        result: Some(result),
        report: Some(report),
        ..Default::default()
    };
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, view| view.show(ui, 0.0, true), view);
    harness.set_size(egui::vec2(360.0, 600.0));
    harness.run();

    let candidate_label = format!("{full_path} · 42 bayt");
    let candidate_preview =
        views::quick_clean::QuickCleanView::single_line_preview(&candidate_label, 38);
    assert!(!candidate_preview.contains('\n') && !candidate_preview.contains('\r'));
    let candidate_node = harness.get_by_role_and_label(Role::CheckBox, &candidate_label);
    assert!(candidate_node.rect().height() <= 30.0);
    let outcome_label = format!("Taşınamadı: {full_path} · {long_error}");
    let outcome_node = harness.get_by_label(&outcome_label);
    assert!(outcome_node.rect().height() <= 36.0);
}

#[test]
fn virtual_rows_clip_newlines_and_wide_unicode_without_losing_accessibility() {
    use std::{path::PathBuf, time::SystemTime};
    let long_name = format!("folder\n界🔥{}", "wide 界".repeat(18));
    let relative_path = PathBuf::from(&long_name);
    let full_path = format!("~/Library/Caches/{long_name}");
    let candidate = scanner::FileCandidate {
        relative_path: relative_path.clone(),
        root: scanner::roots::RootKind::Caches,
        root_device: 1,
        root_inode: 2,
        category: model::CleanCategory::Caches,
        identity: scanner::FileIdentity {
            size: 42,
            modified: SystemTime::now(),
            device: 1,
            inode: 3,
        },
    };
    let full_error = format!("restore failed\n{} .Trash/recovery", "失敗界🔥".repeat(18));
    let outcomes = (0..24)
        .map(|index| {
            (
                PathBuf::from(format!("~/Library/Caches/ordinary-{index:02}.log")),
                Err("test failure".to_owned()),
            )
        })
        .chain(std::iter::once((
            PathBuf::from(full_path.clone()),
            Err(full_error.clone()),
        )))
        .collect::<Vec<_>>();
    let result = scanner::ScanResult {
        candidates: vec![candidate.clone()],
        review: model::ReviewState::new(vec![candidate]),
        issues: vec![],
        cancelled: false,
        inspected: 1,
        home: None,
    };
    let report = cleanup::CleanupReport {
        failed: outcomes.len(),
        outcomes,
        ..Default::default()
    };
    let view = views::quick_clean::QuickCleanView {
        result: Some(result),
        report: Some(report),
        ..Default::default()
    };
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, view| view.show(ui, 0.0, true), view);
    harness.set_size(egui::vec2(360.0, 600.0));
    harness.run();

    let candidate_label = format!("{full_path} · 42 bayt");
    let candidate_node = harness.get_by_role_and_label(Role::CheckBox, &candidate_label);
    assert!(candidate_node.rect().height() <= 30.0);
    assert!(candidate_node.rect().max.x <= 360.0);
    let final_outcome = format!("Taşınamadı: {full_path} · {full_error}");
    let outcome_preview =
        views::quick_clean::QuickCleanView::single_line_preview(&final_outcome, 42);
    assert!(!outcome_preview.contains('\n') && !outcome_preview.contains('\r'));
    for _ in 0..100 {
        if harness.query_all_by_label(&final_outcome).next().is_some() {
            break;
        }
        let visible_index = (0..24)
            .find(|index| {
                let label =
                    format!("Taşınamadı: ~/Library/Caches/ordinary-{index:02}.log · test failure");
                harness.query_all_by_label(&label).next().is_some()
            })
            .expect("an outcome row should remain visible while scrolling");
        let visible_label =
            format!("Taşınamadı: ~/Library/Caches/ordinary-{visible_index:02}.log · test failure");
        harness.get_by_label(&visible_label).scroll_down();
        harness.run();
    }
    let final_row = harness.get_by_label(&final_outcome);
    assert!(final_row.rect().height() <= 36.0);
    assert!(final_row.rect().max.x <= 360.0);
}

#[derive(Default)]
struct FakeTrash {
    paths: Vec<std::path::PathBuf>,
    fail_path: Option<std::path::PathBuf>,
}

impl cleanup::TrashBackend for FakeTrash {
    fn move_to_trash(
        &mut self,
        _home: &cap_std::fs::Dir,
        candidate: &scanner::FileCandidate,
    ) -> std::io::Result<()> {
        self.paths.push(candidate.relative_path.clone());
        if self.fail_path.as_ref() == Some(&candidate.relative_path) {
            Err(std::io::Error::other("fixture failure"))
        } else {
            Ok(())
        }
    }
}

#[test]
fn settings_numeric_controls_expose_names_and_ranges() {
    let temp = tempfile::tempdir().unwrap();
    let store = persistence::LocalStore::new(temp.path().canonicalize().unwrap()).unwrap();
    let mut settings = views::settings::SettingsView::default();
    let mut harness = Harness::builder().with_max_steps(600).build_ui(move |ui| {
        let _keep_temp_alive = &temp;
        settings.show(ui, Some(&store), icons::set());
    });
    harness.run();
    for (name, minimum, maximum) in [
        ("Hızlı Temizlik yaşı (gün)", 1.0, 3650.0),
        (
            "Büyük dosya eşiği (bayt)",
            1.0,
            10.0 * 1024.0 * 1024.0 * 1024.0,
        ),
        ("Eski dosya eşiği (gün)", 1.0, 3650.0),
    ] {
        let node = harness.get_by_role_and_label(Role::SpinButton, name);
        assert_eq!(node.accesskit_node().min_numeric_value(), Some(minimum));
        assert_eq!(node.accesskit_node().max_numeric_value(), Some(maximum));
    }
}

#[test]
fn statistics_history_uses_turkish_names_and_readable_time() {
    let view = views::statistics::StatisticsView {
        statistics: persistence::Statistics {
            operations: 1,
            logical_bytes: 5,
            history: vec![persistence::HistoryEntry {
                kind: persistence::OperationKind::QuickClean,
                logical_bytes: 5,
                at_unix_seconds: 0,
                category: persistence::StatsCategory::Cache,
                disposal: model::DisposalMode::Trash,
                operation_id: 0,
            }],
        },
        ..Default::default()
    };
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, view| view.show(ui, None), view);
    harness.run();
    let entry = harness.get_by_label_contains("Hızlı Temizlik · 5 bayt ·");
    let text = entry.accesskit_node().value().unwrap_or_default();
    let timestamp = text.rsplit(" · ").next().unwrap_or_default();
    assert_eq!(timestamp.chars().count(), 16, "rendered: {text}");
    assert!(harness.query_by_label_contains("QuickClean").is_none());
}

#[test]
fn system_monitor_reports_unavailable_metrics_as_unsupported() {
    let mut view = views::system_monitor::SystemMonitorView::default();
    view.metrics = Some(system_metrics::Metrics::default());
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, view| view.show(ui), view);
    harness.run();
    harness.get_by_label_contains("CPU: Desteklenmiyor");
    harness.get_by_label_contains("Bellek: Desteklenmiyor");
    harness.get_by_label_contains("Disk: Desteklenmiyor");
}

#[test]
fn app_cleanup_outcomes_keep_full_text_and_recovery_location() {
    let outcome = Err(
        "moved item identity mismatch; restore failed; item remains at .Trash/maccare-1-0-Broken.app"
            .to_owned(),
    );
    let full = views::apps::AppsView::format_outcome(
        std::path::Path::new("/Applications/Broken.app"),
        &outcome,
    );
    let mut view = views::apps::AppsView::default();
    view.report = Some(cleanup::CleanupReport {
        moved: 0,
        failed: 1,
        cancelled: 0,
        outcomes: vec![(
            std::path::PathBuf::from("/Applications/Broken.app"),
            outcome,
        )],
    });
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, view| view.show(ui), view);
    harness.run();
    harness.get_by_label(&full);
    harness.get_by_label_contains(".Trash/maccare-1-0-Broken.app");
}

#[test]
fn apps_analysis_only_root_disables_selection_in_the_ui() {
    let folder = tempfile::tempdir().unwrap();
    let root =
        scanner::selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    let mut view = views::apps::AppsView::default();
    view.cleanup_available = false;
    view.error = Some(
        "Bu klasör yalnız analiz edilebilir; doğrulanmış aynı disk Çöp Sepeti yok.".to_owned(),
    );
    view.result = Some(scanner::apps::AppScanResult {
        root,
        bundles: vec![scanner::apps::AppBundle {
            relative_path: std::path::PathBuf::from("Gamma.app"),
            device: 0,
            inode: 0,
            modified: std::time::SystemTime::UNIX_EPOCH,
            logical_bytes: 10,
            complete: true,
        }],
        selected: vec![false],
        issues: Vec::new(),
        inspected: 1,
        cancelled: false,
    });
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, view| view.show(ui), view);
    harness.set_size(egui::vec2(390.0, 650.0));
    harness.run();
    harness.get_by_label_contains("Bu klasör yalnız analiz edilebilir");
    harness.get_by_label_contains(
        "Yalnız analiz: bu diskte güvenli Çöp Sepeti taşıması kullanılamıyor",
    );
    let checkbox = harness
        .get_all_by_role(Role::CheckBox)
        .next()
        .expect("bundle checkbox");
    assert!(checkbox.accesskit_node().is_disabled());
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Seçili uygulamaları incele")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn the_content_surface_is_actually_painted_light() {
    let mut harness = harness();
    harness.set_size(egui::vec2(1280.0, 800.0));
    harness.run();
    let (mut background_area, mut sidebar_area, mut dark_area) = (0.0_f32, 0.0_f32, 0.0_f32);
    for clipped in &harness.output().shapes {
        if let egui::epaint::Shape::Rect(rect) = &clipped.shape {
            let area = rect.rect.width() * rect.rect.height();
            if rect.fill == theme::background() {
                background_area += area;
            } else if rect.fill == theme::sidebar() {
                sidebar_area += area;
            } else if rect.fill.a() > 128
                && rect.fill.r() < 80
                && rect.fill.g() < 80
                && rect.fill.b() < 80
            {
                dark_area += area;
            }
        }
    }
    assert!(
        background_area > 500_000.0,
        "light content surface was not painted: {background_area}"
    );
    assert!(
        sidebar_area > 20_000.0,
        "sidebar surface was not painted: {sidebar_area}"
    );
    assert!(
        dark_area < 20_000.0,
        "a dark surface covers the window: {dark_area}"
    );
}

#[test]
fn every_icon_source_parses_into_stroke_geometry() {
    let mut sources: Vec<(String, &str)> = model::Destination::ALL
        .iter()
        .map(|destination| {
            (
                destination.title().to_owned(),
                icons::asset_source(*destination),
            )
        })
        .collect();
    sources.push(("MacCare brand".to_owned(), icons::brand_source()));
    for (name, source) in icons::accent_sources().iter().enumerate() {
        sources.push((format!("accent {name}"), source));
    }
    for (name, source) in sources {
        // The sources must stay inside the closed subset the parser supports.
        assert!(
            !source.contains("<g") && !source.contains("transform") && !source.contains("style="),
            "{name} uses a construct outside the vector subset"
        );
        for segment in source.split("fill=\"").skip(1) {
            assert!(
                segment.starts_with("none\""),
                "{name} uses a fill outside the vector subset"
            );
        }
        let icon = vector::VectorIcon::parse(source)
            .unwrap_or_else(|error| panic!("{name} does not parse: {error}"));
        assert!(icon.subpath_count() >= 1, "{name} has no geometry");
        let bounds = icon.bounds();
        assert!(
            bounds.min.x >= 0.0 && bounds.min.y >= 0.0,
            "{name} escapes the viewBox: {bounds:?}"
        );
        assert!(
            bounds.max.x <= 24.0 && bounds.max.y <= 24.0,
            "{name} escapes the viewBox: {bounds:?}"
        );
        assert!(
            bounds.width() > 2.0 && bounds.height() > 2.0,
            "{name} is too small to render: {bounds:?}"
        );
    }
}

#[test]
fn icon_set_draws_distinct_vector_shapes_for_every_destination() {
    let icons = icons::set();
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(18.0, 18.0));
    let mut signatures = Vec::new();
    for destination in model::Destination::ALL {
        let shapes = icons.vector(destination).shapes(rect, egui::Color32::WHITE);
        assert!(
            shapes.len() >= 2,
            "{} produced {} shapes",
            destination.title(),
            shapes.len()
        );
        // Vector geometry: nothing is a texture or a bitmap.
        assert!(
            shapes
                .iter()
                .all(|shape| !matches!(shape, egui::Shape::Mesh(_) | egui::Shape::Rect(_))),
            "{} contains raster or surface shapes",
            destination.title()
        );
        let mut signature: Vec<u32> = Vec::new();
        for shape in &shapes {
            if let egui::Shape::Path(path) = shape {
                signature.push(path.points.len() as u32);
                for point in &path.points {
                    signature.push(point.x.to_bits());
                }
            }
        }
        signatures.push(signature);
    }
    let distinct = signatures
        .iter()
        .enumerate()
        .filter(|(index, signature)| {
            signatures
                .iter()
                .skip(index + 1)
                .all(|other| other != *signature)
        })
        .count();
    assert!(
        distinct >= 10,
        "only {distinct} icons are visually distinct"
    );

    // The appearance options resolve to their own vector icons.
    let sun = icons.appearance_icon(theme::Appearance::Light);
    let moon = icons.appearance_icon(theme::Appearance::Dark);
    assert_ne!(sun.bounds(), moon.bounds());
    assert_eq!(
        icons.appearance_icon(theme::Appearance::System).bounds(),
        icons.vector(model::Destination::System).bounds()
    );
}

#[test]
fn strong_text_stays_readable_in_both_palettes() {
    for palette in [theme::LIGHT_PALETTE, theme::DARK_PALETTE] {
        let ctx = egui::Context::default();
        theme::set_palette(palette);
        theme::configure(&ctx, palette);
        // `strong()` headings use the active widget text color; it must match the
        // palette ink instead of egui's default white.
        assert_eq!(ctx.global_style().visuals.strong_text_color(), palette.text);
        assert_eq!(ctx.global_style().visuals.panel_fill, palette.background);
        assert_eq!(
            ctx.global_style().visuals.override_text_color,
            Some(palette.text)
        );
    }
    theme::set_palette(theme::LIGHT_PALETTE);
}

#[test]
fn theme_text_contrast_meets_wcag_aa() {
    for (name, palette) in [
        ("light", theme::LIGHT_PALETTE),
        ("dark", theme::DARK_PALETTE),
    ] {
        assert!(
            contrast_ratio(palette.text, palette.background) >= 4.5,
            "{name}: body text contrast"
        );
        assert!(
            contrast_ratio(palette.text, palette.card) >= 4.5,
            "{name}: card text contrast"
        );
        assert!(
            contrast_ratio(palette.muted, palette.card) >= 4.5,
            "{name}: muted text contrast"
        );
        assert!(
            contrast_ratio(palette.on_accent, palette.accent) >= 4.5,
            "{name}: selected rail icon contrast"
        );
        assert!(
            contrast_ratio(palette.warn, palette.card) >= 4.5,
            "{name}: warning text contrast"
        );
    }
}

fn contrast_ratio(a: egui::Color32, b: egui::Color32) -> f32 {
    let luminance = |color: egui::Color32| {
        let channel = |value: u8| {
            let value = f32::from(value) / 255.0;
            if value <= 0.03928 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    };
    let (lighter, darker) = if luminance(a) > luminance(b) {
        (a, b)
    } else {
        (b, a)
    };
    (luminance(lighter) + 0.05) / (luminance(darker) + 0.05)
}

#[test]
fn a_palette_is_written_into_both_theme_slots() {
    for palette in [theme::LIGHT_PALETTE, theme::DARK_PALETTE] {
        let ctx = egui::Context::default();
        // A macOS theme flip must not be able to swap in egui's default style.
        ctx.set_theme(egui::Theme::Dark);
        theme::set_palette(palette);
        theme::configure(&ctx, palette);
        let expected_theme = if palette.is_dark() {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        assert_eq!(ctx.theme(), expected_theme);
        assert_eq!(ctx.global_style().visuals.panel_fill, palette.background);
        ctx.set_theme(egui::Theme::Dark);
        assert_eq!(ctx.global_style().visuals.panel_fill, palette.background);
        let dark_slot = ctx.style_of(egui::Theme::Dark);
        assert_eq!(dark_slot.visuals.panel_fill, palette.background);
        assert_eq!(dark_slot.visuals.override_text_color, Some(palette.text));
        let light_slot = ctx.style_of(egui::Theme::Light);
        assert_eq!(light_slot.visuals.panel_fill, palette.background);
    }
    theme::set_palette(theme::LIGHT_PALETTE);
}

#[test]
fn window_backdrop_matches_the_active_palette() {
    use eframe::App as _;
    let app = MacCareApp::default();
    for palette in [theme::LIGHT_PALETTE, theme::DARK_PALETTE] {
        theme::set_palette(palette);
        assert_eq!(
            app.clear_color(&egui::Visuals::dark()),
            palette.background.to_normalized_gamma_f32()
        );
    }
    theme::set_palette(theme::LIGHT_PALETTE);
}

#[test]
fn dark_appearance_paints_the_dark_surface_and_stays_readable() {
    let mut app = MacCareApp::default();
    app.preferences_mut().appearance = theme::Appearance::Dark;
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui(move |ui| app.render(ui));
    harness.set_size(egui::vec2(1280.0, 800.0));
    // The palette cross-fades, so let the animation settle first.
    harness.run_steps(30);

    let dark = theme::DARK_PALETTE;
    let (mut background_area, mut light_area) = (0.0_f32, 0.0_f32);
    for clipped in &harness.output().shapes {
        if let egui::epaint::Shape::Rect(rect) = &clipped.shape {
            let area = rect.rect.width() * rect.rect.height();
            if rect.fill == dark.background {
                background_area += area;
            }
            if rect.fill == theme::LIGHT_PALETTE.background {
                light_area += area;
            }
        }
    }
    assert!(
        background_area > 500_000.0,
        "dark content surface was not painted: {background_area}"
    );
    assert!(
        light_area < 20_000.0,
        "the light surface is still visible in dark appearance: {light_area}"
    );
}

#[test]
fn appearance_selector_exposes_accessible_options_and_switches() {
    let temporary = tempfile::tempdir().unwrap();
    let store = persistence::LocalStore::new(temporary.path().canonicalize().unwrap()).unwrap();
    let mut app = MacCareApp::default();
    app.attach_store(store);
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, app: &mut MacCareApp| app.render(ui), app);
    harness.set_size(egui::vec2(900.0, 700.0));
    harness.run();

    harness.get_by_label("Ayarlar").click();
    harness.run();

    for option in theme::Appearance::ALL {
        harness.get_by_label(&format!("Görünüm: {}", option.title()));
    }
    harness.get_by_label("Görünüm: Koyu").click();
    harness.run_steps(30);
    assert_eq!(
        harness.state().preferences().appearance,
        theme::Appearance::Dark,
        "the settings screen must switch the appearance"
    );
    assert_eq!(
        harness.state().current_palette(),
        theme::DARK_PALETTE,
        "the palette must follow the saved appearance"
    );
}

#[test]
fn the_selected_chip_animates_towards_its_target() {
    let app = MacCareApp::default();
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, app: &mut MacCareApp| app.render(ui), app);
    harness.set_size(egui::vec2(1280.0, 800.0));
    harness.run_steps(60);
    let chip = |destination| harness.state().chip_progress(destination);
    assert_eq!(
        chip(model::Destination::Overview),
        1.0,
        "the selected chip must fade all the way in"
    );
    assert_eq!(
        chip(model::Destination::Settings),
        0.0,
        "unselected chips must stay invisible"
    );
}

#[test]
fn sidebar_rail_stays_narrow_while_content_uses_the_width() {
    let mut harness = harness();
    harness.set_size(egui::vec2(1280.0, 800.0));
    harness.run();
    let overview = harness.get_by_role_and_label(Role::Button, "Genel Bakış");
    assert!(
        overview.rect().max.x <= 230.0,
        "sidebar rail too wide: {:?}",
        overview.rect()
    );
    let heading = harness.get_by_label("MacCare Sistem Bakımı");
    assert!(
        heading.rect().min.x > 180.0,
        "content starts inside the rail: {:?}",
        heading.rect()
    );
    assert!(heading.rect().max.x <= 1280.0);
}

#[test]
fn key_screens_fit_320_390_and_1280_widths() {
    for width in [320.0, 390.0, 1280.0] {
        let mut harness = harness();
        harness.set_size(egui::vec2(width, 800.0));
        harness.run();
        if width >= 650.0 {
            harness
                .get_by_role_and_label(Role::Button, "Başlangıç Uygulamalarını Yönetin")
                .click();
        } else {
            harness.get_by_label("Araçlar").click();
            harness.run();
            harness
                .get_by_role_and_label(Role::Button, "Başlangıç Uygulamalarını Yönetin")
                .click();
        }
        harness.run();
        let introduction = harness
            .get_all_by_label("Başlangıç öğelerini macOS ayarlarında yönetin.")
            .next()
            .unwrap();
        assert!(
            introduction.rect().max.x <= width,
            "{width}px intro overflow: {:?}",
            introduction.rect()
        );
        let safety = harness.get_by_label(
            "Taramalar sizin başlatmanızla çalışır. Sonuçları inceleyip seçmeden hiçbir dosya taşınmaz.",
        );
        assert!(
            safety.rect().max.x <= width,
            "{width}px safety notice overflow: {:?}",
            safety.rect()
        );
    }
}

#[test]
fn quick_clean_confirmation_dialog_cancels_on_escape() {
    use std::time::SystemTime;
    let candidate = scanner::FileCandidate {
        relative_path: std::path::PathBuf::from("old.tmp"),
        root: scanner::roots::RootKind::Caches,
        root_device: 1,
        root_inode: 2,
        category: model::CleanCategory::Caches,
        identity: scanner::FileIdentity {
            size: 3,
            modified: SystemTime::now(),
            device: 1,
            inode: 4,
        },
    };
    let result = scanner::ScanResult {
        review: model::ReviewState::new(vec![candidate.clone()]),
        candidates: vec![candidate],
        issues: Vec::new(),
        cancelled: false,
        inspected: 1,
        home: None,
    };
    let view = views::quick_clean::QuickCleanView {
        result: Some(result),
        ..Default::default()
    };
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, view| view.show(ui, 0.0, true), view);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Seçilenleri temizle")
        .click();
    harness.run();
    harness.get_by_label("Temizlemeyi onayla");
    harness.event(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    assert!(harness.query_by_label("Temizlemeyi onayla").is_none());
    assert!(!harness.state().confirm);
}

#[test]
fn app_confirmation_dialog_cancels_on_escape() {
    let folder = tempfile::tempdir().unwrap();
    let root =
        scanner::selected::SelectedRoot::open(&folder.path().canonicalize().unwrap()).unwrap();
    let mut view = views::apps::AppsView::default();
    view.cleanup_available = true;
    view.result = Some(scanner::apps::AppScanResult {
        root,
        bundles: vec![scanner::apps::AppBundle {
            relative_path: std::path::PathBuf::from("Gamma.app"),
            device: 0,
            inode: 0,
            modified: std::time::SystemTime::UNIX_EPOCH,
            logical_bytes: 10,
            complete: true,
        }],
        selected: vec![true],
        issues: Vec::new(),
        inspected: 1,
        cancelled: false,
    });
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, view| view.show(ui), view);
    harness.set_size(egui::vec2(800.0, 700.0));
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Seçili uygulamaları incele")
        .click();
    harness.run();
    harness.get_by_label("Uygulamaları taşımayı onayla");
    harness.event(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    assert!(
        harness
            .query_by_label("Uygulamaları taşımayı onayla")
            .is_none()
    );
    assert!(!harness.state().confirm);
}

#[test]
fn interactive_controls_expose_accessible_names_on_every_screen() {
    let mut harness = harness();
    harness.set_size(egui::vec2(1024.0, 800.0));
    harness.run();
    assert_interactive_controls_are_named(&harness);
    for destination in [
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
    ] {
        harness
            .get_by_role_and_label(Role::Button, destination)
            .click();
        harness.run();
        assert_interactive_controls_are_named(&harness);
    }
}

fn assert_interactive_controls_are_named(harness: &Harness<'static>) {
    let interactive_roles = [
        Role::Button,
        Role::CheckBox,
        Role::ComboBox,
        Role::RadioButton,
        Role::Slider,
        Role::SpinButton,
        Role::TextInput,
    ];
    for node in harness.query_all(egui_kittest::kittest::By::new()) {
        let accesskit = node.accesskit_node();
        if interactive_roles.contains(&accesskit.role()) {
            assert!(
                accesskit.label().is_some() || accesskit.value().is_some(),
                "unlabeled {:?} control",
                accesskit.role()
            );
        }
    }
}

#[test]
fn preferences_support_reduce_motion_toggle() {
    let prefs = persistence::Preferences::default();
    assert!(!prefs.reduce_motion, "reduce_motion defaults to false");
    let serialized = toml::to_string(&prefs).unwrap();
    assert!(serialized.contains("reduce_motion = false"));

    let custom: persistence::Preferences = toml::from_str("reduce_motion = true\n").unwrap();
    assert!(custom.reduce_motion);
}

#[test]
fn warm_flat_palettes_meet_wcag_aa_and_contain_accent_colors() {
    assert_eq!(
        theme::LIGHT_PALETTE.background,
        eframe::egui::Color32::from_rgb(255, 248, 236)
    );
    assert_eq!(
        theme::LIGHT_PALETTE.border,
        eframe::egui::Color32::from_rgb(44, 52, 66)
    );
    assert_eq!(
        theme::LIGHT_PALETTE.accent,
        eframe::egui::Color32::from_rgb(255, 107, 107)
    );
    assert_eq!(
        theme::DARK_PALETTE.background,
        eframe::egui::Color32::from_rgb(30, 34, 48)
    );
    assert_eq!(theme::mint(), eframe::egui::Color32::from_rgb(78, 205, 196));
    assert_eq!(
        theme::sunflower(),
        eframe::egui::Color32::from_rgb(255, 195, 56)
    );
    assert_eq!(
        theme::peach(),
        eframe::egui::Color32::from_rgb(255, 167, 112)
    );
}

#[test]
fn settings_toggles_reduce_motion_preference() {
    let temp = tempfile::tempdir().unwrap();
    let store = persistence::LocalStore::new(temp.path().canonicalize().unwrap()).unwrap();
    let mut app = MacCareApp::default();
    app.attach_store(store);
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, app: &mut MacCareApp| app.render(ui), app);
    harness.set_size(egui::vec2(900.0, 700.0));
    harness.run();

    harness.get_by_label("Ayarlar").click();
    harness.run();

    let motion_checkbox = harness.get_by_label("Hareketi azalt");
    assert!(!harness.state().preferences().reduce_motion);
    motion_checkbox.click();
    harness.run();
    assert!(harness.state().preferences().reduce_motion);
}

#[test]
fn overview_renders_hero_scene_and_character_cards() {
    let mut harness = harness();
    harness.run();
    harness.get_by_label("MacCare");
    harness.get_by_role_and_label(Role::Button, "Genel Bakış");
    harness.get_by_label("Kazanılan Alan");
    harness.get_by_label("Başarılı İşlem");
    harness.get_by_label("Gizlilik Durumu");
    harness.get_by_label("Canlı Sistem Durumu");
}

#[test]
fn system_monitor_renders_metric_gauges() {
    let mut view = views::system_monitor::SystemMonitorView::default();
    view.metrics = Some(system_metrics::Metrics {
        cpu_percent: Some(42.0),
        memory_available: Some(4 * 1024 * 1024 * 1024),
        memory_total: Some(16 * 1024 * 1024 * 1024),
        disk_available: Some(100 * 1024 * 1024 * 1024),
        disk_total: Some(500 * 1024 * 1024 * 1024),
    });
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, view| view.show(ui), view);
    harness.set_size(egui::vec2(600.0, 600.0));
    harness.run();
    harness.get_by_label_contains("CPU: 42.0%");
    harness.get_by_label_contains("Bellek:");
    harness.get_by_label_contains("Disk:");
}

#[test]
fn quick_clean_renders_cleanable_bar_and_illustrations() {
    use std::path::PathBuf;
    let candidates = vec![
        scanner::FileCandidate {
            category: model::CleanCategory::Caches,
            root: scanner::roots::RootKind::Caches,
            root_device: 1,
            root_inode: 2,
            relative_path: PathBuf::from("cache1"),
            identity: scanner::FileIdentity {
                size: 1024 * 1024,
                modified: std::time::SystemTime::UNIX_EPOCH,
                device: 1,
                inode: 10,
            },
        },
        scanner::FileCandidate {
            category: model::CleanCategory::Logs,
            root: scanner::roots::RootKind::Logs,
            root_device: 1,
            root_inode: 2,
            relative_path: PathBuf::from("log1"),
            identity: scanner::FileIdentity {
                size: 512 * 1024,
                modified: std::time::SystemTime::UNIX_EPOCH,
                device: 1,
                inode: 11,
            },
        },
    ];
    let review = model::ReviewState::new(candidates.clone());
    let result = scanner::ScanResult {
        candidates,
        review,
        issues: vec![],
        cancelled: false,
        inspected: 10,
        home: None,
    };
    let view = views::quick_clean::QuickCleanView {
        result: Some(result),
        ..Default::default()
    };
    let mut harness = Harness::builder()
        .with_max_steps(600)
        .build_ui_state(|ui, view| view.show(ui, 0.0, true), view);
    harness.set_size(egui::vec2(600.0, 600.0));
    harness.run();
    harness.get_by_label_contains("Seçilenleri temizle");
    harness.get_by_label_contains("10 öğe incelendi");
}
