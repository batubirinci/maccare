//! Silme biçimi tercihi: varsayılan Çöp Sepeti, eski dosyalar okunur, geçersiz
//! değer yalnız o alanda güvenli varsayılana döner. Yalnız tempdir.
#![allow(dead_code)]

#[path = "../src/model.rs"]
mod model;
#[path = "../src/motion.rs"]
mod motion;
#[path = "../src/persistence.rs"]
mod persistence;
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[path = "../src/theme.rs"]
mod theme;

use model::DisposalMode;
use persistence::{LocalStore, Preferences};

fn store_with(text: Option<&str>) -> (tempfile::TempDir, LocalStore) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    let store = LocalStore::for_home(&home).unwrap();
    if let Some(text) = text {
        std::fs::write(
            home.join("Library/Application Support/MacCare/preferences.toml"),
            text,
        )
        .unwrap();
    }
    (guard, store)
}

#[test]
fn default_disposal_is_trash() {
    assert_eq!(Preferences::default().default_disposal, DisposalMode::Trash);
}

#[test]
fn older_preferences_without_the_key_load_as_trash() {
    let (_guard, store) = store_with(Some("quick_clean_age_days = 14\n"));

    let loaded = store.load_preferences();

    assert!(loaded.issue.is_none(), "{:?}", loaded.issue);
    assert_eq!(loaded.value.quick_clean_age_days, 14);
    assert_eq!(loaded.value.default_disposal, DisposalMode::Trash);
}

#[test]
fn unknown_disposal_value_falls_back_to_trash_only() {
    let (_guard, store) = store_with(Some(
        "quick_clean_age_days = 14\ndefault_disposal = \"Shred\"\n",
    ));

    let loaded = store.load_preferences();

    assert!(loaded.issue.is_none(), "{:?}", loaded.issue);
    assert_eq!(
        loaded.value.quick_clean_age_days, 14,
        "öteki ayarlar korunmalı"
    );
    assert_eq!(loaded.value.default_disposal, DisposalMode::Trash);
}

#[test]
fn chosen_disposal_round_trips() {
    let (_guard, store) = store_with(None);
    let preferences = Preferences {
        default_disposal: DisposalMode::SecureDelete,
        ..Preferences::default()
    };

    store.save_preferences(&preferences).unwrap();

    assert_eq!(
        store.load_preferences().value.default_disposal,
        DisposalMode::SecureDelete
    );
}

#[test]
fn ipc_value_parses_leniently() {
    let parsed: Option<DisposalMode> = serde_json::from_str("\"Delete\"").unwrap();
    assert_eq!(parsed, Some(DisposalMode::Delete));
    let missing: Option<DisposalMode> = serde_json::from_str("null").unwrap();
    assert_eq!(missing, None);
    let bogus: DisposalMode = serde_json::from_str("\"rm -rf\"").unwrap();
    assert_eq!(bogus, DisposalMode::Trash);
    assert_eq!(
        serde_json::to_string(&DisposalMode::SecureDelete).unwrap(),
        "\"SecureDelete\""
    );
}
