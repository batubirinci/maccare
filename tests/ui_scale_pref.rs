//! Yazı boyutu tercihi (`ui_scale_percent`): varsayılan %100, eski dosyalar okunur,
//! geçersiz değer reddedilir, arayüz DTO'su camelCase taşır. Yalnız tempdir.
#![allow(dead_code)]

#[path = "../src/cleanup.rs"]
mod cleanup;
#[allow(dead_code)]
#[path = "../src/eraser.rs"]
mod eraser;
#[allow(dead_code)]
#[path = "../src/helper_protocol.rs"]
mod helper_protocol;
#[path = "../src/model.rs"]
mod model;
#[path = "../src/motion.rs"]
mod motion;
#[path = "../src/persistence.rs"]
mod persistence;
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[path = "../src/startup.rs"]
mod startup;
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[path = "../src/tauri_commands/mod.rs"]
mod tauri_commands;
#[path = "../src/theme.rs"]
mod theme;

use persistence::{LocalStore, Preferences};
use tauri_commands::prefs;

#[test]
fn the_default_scale_is_one_hundred_percent_and_valid() {
    let preferences = Preferences::default();
    assert_eq!(preferences.ui_scale_percent, 100);
    assert!(preferences.validate().is_ok());
}

#[test]
fn out_of_range_scales_are_rejected() {
    for percent in [0, 50, 99, 151, 400] {
        let preferences = Preferences {
            ui_scale_percent: percent,
            ..Preferences::default()
        };
        assert!(
            preferences.validate().is_err(),
            "%{percent} geçersiz olmalı"
        );
    }
    for percent in [100, 115, 130, 150] {
        let preferences = Preferences {
            ui_scale_percent: percent,
            ..Preferences::default()
        };
        assert!(preferences.validate().is_ok(), "%{percent} geçerli olmalı");
    }
}

#[test]
fn an_old_preferences_file_without_the_scale_reads_as_one_hundred() {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    let store = LocalStore::for_home(&home).unwrap();
    store.save_preferences(&Preferences::default()).unwrap();
    let path = home.join("Library/Application Support/MacCare/preferences.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    let old: String = text
        .lines()
        .filter(|line| !line.starts_with("ui_scale_percent"))
        .map(|line| format!("{line}\n"))
        .collect();
    std::fs::write(&path, old).unwrap();
    let loaded = LocalStore::for_home(&home).unwrap().load_preferences();
    assert!(loaded.issue.is_none(), "{:?}", loaded.issue);
    assert_eq!(loaded.value.ui_scale_percent, 100);
}

#[test]
fn the_scale_round_trips_through_the_dto_and_the_store() {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    let mut dto = prefs::get_preferences_at(&home).unwrap();
    assert_eq!(dto.ui_scale_percent, 100);
    dto.ui_scale_percent = 130;
    prefs::save_preferences_at(&home, &dto).unwrap();
    let again = prefs::get_preferences_at(&home).unwrap();
    assert_eq!(again.ui_scale_percent, 130);
    let json = serde_json::to_string(&again).unwrap();
    assert!(json.contains("\"uiScalePercent\":130"), "{json}");
}
