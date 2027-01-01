#[cfg(feature = "legacy-egui")]
#[allow(dead_code)]
mod app;
#[cfg(feature = "legacy-egui")]
#[allow(dead_code)]
mod charts;
#[cfg_attr(not(feature = "legacy-egui"), allow(dead_code))]
mod cleanup;
mod eraser;
// Sunucu tarafı (SystemRoots, serve_connection) yalnız yardımcı ikilisinde
// kullanılır; uygulama istemci tiplerini ve sabitleri kullanır.
#[allow(dead_code)]
mod helper_protocol;
#[cfg(feature = "legacy-egui")]
#[allow(dead_code)]
mod icons;
#[cfg(feature = "legacy-egui")]
#[allow(dead_code)]
mod illustration;
#[cfg_attr(not(feature = "legacy-egui"), allow(dead_code))]
mod model;
#[cfg(feature = "legacy-egui")]
#[allow(dead_code)]
mod motion;
mod open_files;
mod persistence;
#[cfg_attr(not(feature = "legacy-egui"), allow(dead_code))]
mod scanner;
#[cfg_attr(not(feature = "legacy-egui"), allow(dead_code))]
mod startup;
#[cfg_attr(not(feature = "legacy-egui"), allow(dead_code))]
mod system_metrics;
mod tauri_commands;
#[allow(dead_code)]
mod theme;
#[cfg(feature = "legacy-egui")]
#[allow(dead_code)]
mod vector;
#[cfg(feature = "legacy-egui")]
#[allow(dead_code)]
mod views;

fn main() {
    if tauri_commands::security::signature_worker() {
        return;
    }
    // Yükseltilemezse uygulama 256 ile açılır; sınıra takılan tarama bunu sonucunda bildirir.
    let _ = open_files::raise_limit();
    tauri::Builder::default()
        // Pencere `tauri.conf.json`'da `create: false` ile tanımlıdır ve burada kurulur: kayıtlı görünüm
        // seçimi web görünümü ilk boyanmadan önce sayfaya veri olarak verilir ve pencere zemini sayfa
        // renginde boyanır; pencere gizli kurulur, zemin boyandıktan sonra gösterilir (P15-E5: koyu
        // kullanıcı açılışta krem kareler görüyordu).
        .setup(|app| {
            let appearance = tauri_commands::get_verified_home()
                .map(|home| tauri_commands::boot::appearance_for(&home))
                .unwrap_or_default();
            let config = app
                .config()
                .app
                .windows
                .first()
                .cloned()
                .ok_or("tauri.conf.json'da pencere tanımı yok")?;
            let window = tauri::WebviewWindowBuilder::from_config(app.handle(), &config)?
                .initialization_script(tauri_commands::boot::data_script(appearance))
                .visible(false)
                .build()?;
            let system_is_dark = window
                .theme()
                .is_ok_and(|theme| theme == tauri::Theme::Dark);
            let (red, green, blue, alpha) = tauri_commands::boot::window_color(
                tauri_commands::boot::is_dark(appearance, system_is_dark),
            );
            window.set_background_color(Some(tauri::window::Color(red, green, blue, alpha)))?;
            window.show()?;
            // A damaged tray preference must not prevent the main window from opening.
            let _ = tauri_commands::tray_summary::apply_tray_preference(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            tauri_commands::quick::get_system_metrics,
            tauri_commands::quick::start_quick_scan,
            tauri_commands::quick::quick_files_page,
            tauri_commands::quick::start_deep_scan,
            tauri_commands::quick::perform_quick_clean,
            tauri_commands::quick::get_statistics,
            tauri_commands::quick::reset_statistics,
            tauri_commands::scan_control::begin_guided_scan,
            tauri_commands::scan_control::stop_guided_scan,
            tauri_commands::scan_control::cancel_scan,
            tauri_commands::scan_control::scan_progress,
            tauri_commands::browser::scan_browser,
            tauri_commands::browser::clean_browser,
            tauri_commands::folders::scan_duplicates,
            tauri_commands::folders::clean_duplicates,
            tauri_commands::folders::scan_photos,
            tauri_commands::folders::clean_photos,
            tauri_commands::folders::pick_folder,
            tauri_commands::apps::scan_apps,
            tauri_commands::lifecycle::scan_orphan_leftovers,
            tauri_commands::lifecycle::preview_app_reset,
            tauri_commands::lifecycle::trash_lifecycle_selection,
            tauri_commands::apps::uninstall_apps,
            tauri_commands::apps::scan_app_leftovers,
            tauri_commands::apps::clean_app_leftovers,
            tauri_commands::system::scan_startup,
            tauri_commands::system::set_startup_item_enabled,
            tauri_commands::system::get_trash_size,
            tauri_commands::system::empty_trash,
            tauri_commands::system::check_full_disk_access,
            tauri_commands::system::open_in_finder,
            tauri_commands::system::open_system_settings,
            tauri_commands::system::get_battery,
            tauri_commands::system::get_system_info,
            tauri_commands::security::inspect_security,
            tauri_commands::security::cancel_security,
            tauri_commands::maintenance::request_fixed_maintenance,
            tauri_commands::tray_summary::apply_tray_preference,
            tauri_commands::prefs::get_preferences,
            tauri_commands::prefs::save_preferences,
            tauri_commands::prefs::add_excluded_path,
            tauri_commands::prefs::remove_excluded_path,
            tauri_commands::growth::measure_folder_growth,
            tauri_commands::growth::growth_baseline_status,
            tauri_commands::growth::forget_growth_baseline,
            tauri_commands::disk_map::start_disk_map_scan,
            tauri_commands::disk_map::cancel_disk_map_scan,
            tauri_commands::volumes::list_disk_volumes,
            tauri_commands::volumes::get_disk_volume_space,
            tauri_commands::disk_map::get_disk_map_children,
            tauri_commands::disk_map::trash_disk_map_items,
            tauri_commands::helper::helper_status,
            tauri_commands::helper::register_helper,
            tauri_commands::helper::repair_helper,
            tauri_commands::helper::unregister_helper,
            tauri_commands::helper::scan_system_roots,
            tauri_commands::helper::clean_system_root,
            tauri_commands::dev::scan_dev_projects,
            tauri_commands::dev::clean_dev_projects,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
