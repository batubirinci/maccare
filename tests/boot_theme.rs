//! Açılış teması: kayıtlı görünüm seçimi pencere kurulurken okunur ve sayfaya, ilk boyamadan önce,
//! yalnız bilinen üç değerden biri olarak verilir; pencere zemini sayfanın zemin rengiyle aynıdır.
//! Yalnız tempdir kullanır.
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

use std::{fs, path::PathBuf};

use persistence::{LocalStore, Preferences};
use tauri_commands::boot;
use theme::Appearance;

const INDEX_HTML: &str = include_str!("../ui/index.html");

fn home() -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    (guard, home)
}

fn save(home: &std::path::Path, appearance: Appearance) {
    LocalStore::for_home(home)
        .unwrap()
        .save_preferences(&Preferences {
            appearance,
            ..Preferences::default()
        })
        .unwrap();
}

#[test]
fn the_saved_appearance_is_read_before_the_window_exists() {
    for appearance in [Appearance::Dark, Appearance::System, Appearance::Light] {
        let (_guard, home) = home();
        save(&home, appearance);
        assert_eq!(boot::appearance_for(&home), appearance);
    }
}

#[test]
fn missing_or_corrupt_preferences_fall_back_to_the_light_default() {
    let (_guard, home) = home();
    assert_eq!(boot::appearance_for(&home), Appearance::Light, "kayıt yok");
    let dir = home.join("Library/Application Support/MacCare");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("preferences.toml"), "appearance = [[[ bozuk").unwrap();
    assert_eq!(
        boot::appearance_for(&home),
        Appearance::Light,
        "bozuk dosya"
    );
}

#[test]
fn the_boot_script_carries_only_the_title_of_a_known_choice() {
    assert_eq!(
        boot::data_script(Appearance::Dark),
        r#"window.__MACCARE_BOOT__ = {"appearance":"Koyu"};"#
    );
    assert_eq!(
        boot::data_script(Appearance::System),
        r#"window.__MACCARE_BOOT__ = {"appearance":"Sistem"};"#
    );
    assert_eq!(
        boot::data_script(Appearance::Light),
        r#"window.__MACCARE_BOOT__ = {"appearance":"Açık"};"#
    );
}

#[test]
fn only_dark_and_a_dark_system_choose_the_dark_page() {
    assert!(boot::is_dark(Appearance::Dark, false));
    assert!(boot::is_dark(Appearance::System, true));
    assert!(!boot::is_dark(Appearance::System, false));
    assert!(!boot::is_dark(Appearance::Light, true));
}

#[test]
fn the_window_colour_is_the_page_colour_of_each_theme() {
    // Karanlık: `html.dark { --c-canvas: 27 33 44 }` (#1B212C); açık: `:root { --c-canvas: 255 248 236 }` (#FFF8EC).
    assert_eq!(boot::window_color(true), (0x1B, 0x21, 0x2C, 0xFF));
    assert_eq!(boot::window_color(false), (0xFF, 0xF8, 0xEC, 0xFF));
    assert!(
        INDEX_HTML.contains("--c-canvas: 27 33 44;"),
        "koyu sayfa zemini değişti: pencere zemini de değişmeli"
    );
    assert!(
        INDEX_HTML.contains("--c-canvas: 255 248 236;") && INDEX_HTML.contains("class=\"bg-canvas"),
        "açık sayfa zemini belirteci"
    );
}
