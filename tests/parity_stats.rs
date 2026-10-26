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

use persistence::{HistoryEntry, OperationKind, Preferences, StatsCategory};

fn entry_from_toml(value: toml::Value) -> HistoryEntry {
    value.try_into().expect("history entry decodes")
}

#[test]
fn old_statistics_entries_decode_with_default_category() {
    // Eski dosyalarda `category` anahtarı yoktur; serde default'u Other verir.
    let value: toml::Value =
        toml::from_str("kind = \"QuickClean\"\nlogical_bytes = 10\nat_unix_seconds = 5\n").unwrap();
    let entry = entry_from_toml(value);
    assert_eq!(entry.category, StatsCategory::Other);
    assert_eq!(entry.kind, OperationKind::QuickClean);
    assert_eq!(entry.logical_bytes, 10);
}

#[test]
fn stats_categories_have_turkish_titles() {
    assert_eq!(StatsCategory::Cache.title(), "Önbellek");
    assert_eq!(StatsCategory::Log.title(), "Günlük");
    assert_eq!(StatsCategory::Browser.title(), "Tarayıcı");
    assert_eq!(StatsCategory::Duplicate.title(), "Çift dosya");
    assert_eq!(StatsCategory::Photo.title(), "Fotoğraf");
    assert_eq!(StatsCategory::Application.title(), "Uygulama");
    assert_eq!(StatsCategory::Development.title(), "Geliştirme");
    assert_eq!(StatsCategory::Other.title(), "Diğer");
}

#[test]
fn new_preferences_have_safe_defaults_and_validate() {
    let prefs = Preferences::default();
    assert!(!prefs.ignore_hidden_files);
    assert_eq!(prefs.duplicate_minimum_bytes, 1024 * 1024);
    // Ayarlar'daki MB/GB Finder birimidir (P14-E8): varsayılanlar tam 500 MB ve 1 GB.
    assert_eq!(prefs.clutter_minimum_bytes, 500_000_000);
    assert_eq!(prefs.large_app_bytes, 1_000_000_000);
    assert_eq!(prefs.disk_warning_percent, 85);
    assert!(prefs.protected_cookie_domains.is_empty());
    assert!(prefs.validate().is_ok());
}

#[test]
fn out_of_range_new_preferences_are_rejected() {
    let prefs = Preferences {
        disk_warning_percent: 10,
        ..Default::default()
    };
    assert!(prefs.validate().is_err());

    let prefs = Preferences {
        large_app_bytes: 1024 * 1024 * 1024 * 1024,
        ..Default::default()
    };
    assert!(prefs.validate().is_err());

    let prefs = Preferences {
        duplicate_minimum_bytes: 2 * 1024 * 1024 * 1024,
        ..Default::default()
    };
    assert!(prefs.validate().is_err());
}

#[test]
fn new_preferences_survive_toml_round_trip() {
    let prefs = Preferences {
        ignore_hidden_files: true,
        duplicate_minimum_bytes: 5 * 1024 * 1024,
        large_app_bytes: 2 * 1024 * 1024 * 1024,
        disk_warning_percent: 90,
        protected_cookie_domains: vec!["ornek.com".to_string()],
        ..Preferences::default()
    };
    let text = toml::to_string(&prefs).unwrap();
    let reloaded: Preferences = toml::from_str(&text).unwrap();
    assert_eq!(reloaded, prefs);
}

#[test]
fn equivalence_converts_bytes_to_photos_and_video_minutes() {
    let (photos, minutes) = views::statistics::equivalence(350_000_000);
    assert_eq!(photos, 100);
    assert_eq!(minutes, 3);
    assert_eq!(views::statistics::equivalence(0), (0, 0));
}

#[test]
fn category_breakdown_aggregates_and_sorts() {
    use persistence::{HistoryEntry, OperationKind, StatsCategory};
    let entry = |category: StatsCategory, bytes: u64, at: u64| HistoryEntry {
        kind: OperationKind::QuickClean,
        logical_bytes: bytes,
        at_unix_seconds: at,
        category,
        disposal: model::DisposalMode::Trash,
        operation_id: 0,
    };
    let history = vec![
        entry(StatsCategory::Cache, 100, 10),
        entry(StatsCategory::Browser, 700, 20),
        entry(StatsCategory::Cache, 300, 30),
    ];
    let breakdown = views::statistics::category_breakdown(&history);
    assert_eq!(breakdown.len(), 2);
    assert_eq!(breakdown[0], (StatsCategory::Browser, 700, 1));
    assert_eq!(breakdown[1], (StatsCategory::Cache, 400, 2));
}

#[test]
fn thirty_day_filter_keeps_only_recent_entries() {
    let day = 86_400_u64;
    assert!(views::statistics::within_last_days(100 * day, 30, 80 * day));
    assert!(!views::statistics::within_last_days(
        100 * day,
        30,
        40 * day
    ));
    assert!(!views::statistics::within_last_days(
        100 * day,
        30,
        120 * day
    ));
}
