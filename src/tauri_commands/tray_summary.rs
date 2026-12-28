//! The optional menu bar item is off by default. Starting the app or showing
//! the item does not collect metrics. A menu click samples once, off the UI
//! thread, and the last sample is explicitly labelled as such.
use crate::persistence::LocalStore;
use crate::system_metrics::{MetricsProvider, SystemMetricsProvider};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager};

const TRAY_ID: &str = "maccare-summary";
static MEASURING: AtomicBool = AtomicBool::new(false);

fn used_percent(total: Option<u64>, free: Option<u64>) -> String {
    match (total, free) {
        (Some(t), Some(f)) if t != 0 && f <= t => {
            format!("%{:.0}", 100.0 * ((t - f) as f64 / t as f64))
        }
        _ => "ölçülmedi".into(),
    }
}

#[tauri::command]
pub(crate) fn apply_tray_preference(app: AppHandle) -> Result<(), String> {
    let home = crate::tauri_commands::get_verified_home()?;
    let enabled = LocalStore::read_preferences(&home).value.tray_enabled;
    apply(&app, enabled).map_err(|_| "Menü çubuğu tercihi uygulanamadı.".into())
}

fn apply(app: &AppHandle, enabled: bool) -> tauri::Result<()> {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        return tray.set_visible(enabled);
    }
    if !enabled {
        return Ok(());
    }
    let summary = MenuItem::with_id(
        app,
        "maccare-snapshot",
        "Henüz ölçülmedi",
        false,
        None::<&str>,
    )?;
    let refresh = MenuItem::with_id(app, "maccare-measure", "Özeti yenile", true, None::<&str>)?;
    let open = MenuItem::with_id(app, "maccare-open", "MacCare'i Aç", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&summary, &refresh, &open])?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("MacCare")
        .menu(&menu)
        .show_menu_on_left_click(true);
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    } else {
        builder = builder.title("MacCare");
    }
    builder
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "maccare-open" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
            }
            "maccare-measure" if !MEASURING.swap(true, Ordering::Relaxed) => {
                let label = summary.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let m = SystemMetricsProvider::default().refresh();
                    let cpu = m
                        .cpu_percent
                        .filter(|n| n.is_finite())
                        .map_or_else(|| "ölçülmedi".to_string(), |n| format!("%{n:.0}"));
                    let _ = label.set_text(format!(
                        "Son ölçüm: CPU {cpu} · RAM {} · Disk {}",
                        used_percent(m.memory_total, m.memory_available),
                        used_percent(m.disk_total, m.disk_available)
                    ));
                    MEASURING.store(false, Ordering::Relaxed);
                });
            }
            _ => {}
        })
        .build(app)?;
    Ok(())
}
