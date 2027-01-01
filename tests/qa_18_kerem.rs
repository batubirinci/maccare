//! QA-18 (Kerem): kalıcılık, ayarlar ve istatistik. Yalnız tempdir ve sahte ev;
//! gerçek `~/Library/Application Support/MacCare` açılmaz. `LAST_SCAN` küreseli
//! için hızlı tarama kullanan testler `quick_serial()` kilidine girer. Hata
//! gösteren testler `bug_p18_b<k>_…` adıyla `#[ignore = "BUG …"]` taşır.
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
#[allow(dead_code)]
#[path = "support/mod.rs"]
mod support;
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[path = "../src/tauri_commands/mod.rs"]
mod tauri_commands;
#[path = "../src/theme.rs"]
mod theme;

use std::{
    fs, io,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

use model::DisposalMode;
use persistence::{
    HistoryEntry, LocalStore, OperationKind, Preferences, Statistics, StatsCategory,
};
use tauri_commands::{
    apps as apps_cmd, folders,
    prefs::{self, PreferencesDto},
    quick,
};

const MIB: u64 = 1024 * 1024;
const GIB: u64 = 1024 * MIB;

// ---------------------------------------------------------------- yardımcılar

fn fake_home() -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    (guard, home)
}

fn store_dir(home: &Path) -> PathBuf {
    home.join("Library/Application Support/MacCare")
}

/// `LAST_SCAN` ve `LocalStore` küreselleri tek süreçte paylaşılır: hızlı tarama
/// kullanan testler sıraya girer.
fn quick_serial() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn age_days(path: &Path, days: u64) {
    let modified = SystemTime::now() - Duration::from_secs(days * 86_400);
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
}

/// Salt okunur yapılan dizini test bitince (çökse bile) yeniden yazılabilir kılar.
struct Restore(PathBuf, u32);
impl Restore {
    fn lock(path: &Path, mode: u32) -> Self {
        let old = fs::metadata(path).unwrap().permissions().mode();
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
        Self(path.to_path_buf(), old)
    }
}
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(self.1));
    }
}

fn is_root() -> bool {
    // SAFETY: argümansız, yan etkisiz sorgu.
    unsafe { libc::geteuid() == 0 }
}

fn default_dto(home: &Path) -> PreferencesDto {
    prefs::get_preferences_at(home).unwrap()
}

fn custom_dto() -> PreferencesDto {
    PreferencesDto {
        tray_enabled: true,
        quick_clean_age_days: 12,
        clutter_minimum_bytes: 2048 * MIB,
        clutter_minimum_age_days: 45,
        keep_local_statistics: false,
        reduce_motion: true,
        duplicate_minimum_bytes: 5 * MIB,
        large_app_bytes: 3 * GIB,
        disk_warning_percent: 91,
        ui_scale_percent: 115,
        ignore_hidden_files: true,
        protected_cookie_domains: vec!["ornek.com".into(), "mail.ornek.org".into()],
        excluded_paths: Vec::new(),
        appearance: "Koyu".into(),
        default_disposal: DisposalMode::SecureDelete,
        issue: None,
    }
}

/// `custom_dto` ama istatistik kaydı AÇIK: kayıt yazımı beklenen testlerde.
fn recording_dto() -> PreferencesDto {
    PreferencesDto {
        keep_local_statistics: true,
        ..custom_dto()
    }
}

fn as_json(dto: &PreferencesDto) -> serde_json::Value {
    serde_json::to_value(dto).unwrap()
}

fn write_state(home: &Path, name: &str, bytes: &[u8]) {
    LocalStore::for_home(home).unwrap();
    fs::write(store_dir(home).join(name), bytes).unwrap();
}

fn state_names(home: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(store_dir(home))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn entry(kind: OperationKind, category: StatsCategory, bytes: u64, at: u64) -> HistoryEntry {
    HistoryEntry {
        operation_id: 0,
        kind,
        logical_bytes: bytes,
        at_unix_seconds: at,
        category,
        disposal: DisposalMode::Trash,
    }
}

/// Tüm kayıtlı anahtarları yerinde tutup yalnız `statistics.toml` yazar.
fn write_ledger(home: &Path, history: Vec<HistoryEntry>) {
    let statistics = Statistics {
        operations: history.len() as u64,
        logical_bytes: history.iter().map(|h| h.logical_bytes).sum(),
        history,
    };
    write_state(
        home,
        "statistics.toml",
        toml::to_string(&statistics).unwrap().as_bytes(),
    );
}

// ------------------------------------------------- S01 · gidiş-dönüş, varsayılan

#[test]
fn s01_fresh_home_returns_the_documented_defaults() {
    let (_guard, home) = fake_home();

    let dto = default_dto(&home);

    assert_eq!(dto.quick_clean_age_days, 7);
    // Ayarlar'daki MB/GB Finder birimidir (P14-E8): tam 500 MB ve 1 GB.
    assert_eq!(dto.clutter_minimum_bytes, 500_000_000);
    assert_eq!(
        dto.clutter_minimum_age_days, 30,
        "Derin Analiz'in bilinen 30 günü"
    );
    assert!(dto.keep_local_statistics);
    assert!(!dto.reduce_motion);
    assert_eq!(dto.duplicate_minimum_bytes, MIB);
    assert_eq!(dto.large_app_bytes, 1_000_000_000);
    assert_eq!(dto.disk_warning_percent, 85);
    assert!(!dto.ignore_hidden_files);
    assert!(!dto.tray_enabled);
    assert!(dto.protected_cookie_domains.is_empty());
    assert_eq!(dto.appearance, "Açık");
    assert_eq!(dto.default_disposal, DisposalMode::Trash);
    // Okuma da depo klasörünü oluşturur (mod.rs'de belgelenmiş davranış).
    assert!(store_dir(&home).is_dir());
    assert!(!store_dir(&home).join("preferences.toml").exists());
}

#[test]
fn s01_every_field_round_trips_through_save_get_and_a_reopened_store() {
    let (_guard, home) = fake_home();
    let wanted = custom_dto();

    prefs::save_preferences_at(&home, &wanted).unwrap();

    // "Yeniden aç": yeni tutamaç, yeni DTO.
    assert_eq!(as_json(&default_dto(&home)), as_json(&wanted));
    let stored = LocalStore::for_home(&home).unwrap().load_preferences();
    assert!(stored.issue.is_none(), "{:?}", stored.issue);
    assert_eq!(stored.value.appearance, theme::Appearance::Dark);
    assert_eq!(stored.value.default_disposal, DisposalMode::SecureDelete);
    let raw = fs::read_to_string(store_dir(&home).join("preferences.toml")).unwrap();
    assert!(raw.contains("appearance = \"dark\""), "{raw}");
    assert!(raw.contains("default_disposal = \"SecureDelete\""), "{raw}");
    assert!(raw.contains("keep_local_statistics = false"), "{raw}");
}

#[test]
fn s01_appearance_titles_round_trip_and_unknown_text_becomes_light() {
    let (_guard, home) = fake_home();
    for (sent, back) in [
        ("Açık", "Açık"),
        ("Koyu", "Koyu"),
        ("Sistem", "Sistem"),
        ("Dark", "Koyu"),
        ("System", "Sistem"),
        // Bilinmeyen metin sessizce Açık olur: hata dönmez.
        ("Karanlık", "Açık"),
        ("", "Açık"),
    ] {
        let mut dto = custom_dto();
        dto.appearance = sent.into();
        prefs::save_preferences_at(&home, &dto).unwrap();
        assert_eq!(default_dto(&home).appearance, back, "gönderilen: {sent:?}");
    }
}

#[test]
fn s01_cookie_domains_are_trimmed_and_blanks_dropped_but_not_deduplicated() {
    let (_guard, home) = fake_home();
    let mut dto = custom_dto();
    dto.protected_cookie_domains = vec![
        " ornek.com ".into(),
        "".into(),
        "   ".into(),
        "ORNEK.com".into(),
        "ornek.com".into(),
    ];
    prefs::save_preferences_at(&home, &dto).unwrap();
    assert_eq!(
        default_dto(&home).protected_cookie_domains,
        vec!["ornek.com", "ORNEK.com", "ornek.com"],
        "kırpılır, boşlar düşer; aynı etki alanı büyük/küçük harfle ve tekrar olarak kalır"
    );
}

// ------------------------------------------------------- S02 · sınır doğrulama

#[test]
fn s02_backend_rejects_every_out_of_range_threshold_and_writes_nothing() {
    type Mutate = fn(&mut PreferencesDto);
    let rejected: &[(&str, Mutate)] = &[
        ("hızlı yaş 0", |d| d.quick_clean_age_days = 0),
        ("hızlı yaş 3651", |d| d.quick_clean_age_days = 3651),
        ("büyük dosya 0", |d| d.clutter_minimum_bytes = 0),
        ("büyük dosya 10 GiB + 1", |d| {
            d.clutter_minimum_bytes = 10 * GIB + 1
        }),
        ("kalıntı yaşı 0", |d| d.clutter_minimum_age_days = 0),
        ("kalıntı yaşı 3651", |d| {
            d.clutter_minimum_age_days = 3651
        }),
        ("çift dosya 1 GiB + 1", |d| {
            d.duplicate_minimum_bytes = GIB + 1
        }),
        ("büyük uygulama 512 GiB + 1", |d| {
            d.large_app_bytes = 512 * GIB + 1
        }),
        ("disk uyarısı 0", |d| d.disk_warning_percent = 0),
        ("disk uyarısı 10", |d| d.disk_warning_percent = 10),
        ("disk uyarısı 49", |d| d.disk_warning_percent = 49),
        ("disk uyarısı 100", |d| d.disk_warning_percent = 100),
        ("disk uyarısı 255", |d| d.disk_warning_percent = 255),
    ];
    for (name, mutate) in rejected {
        let (_guard, home) = fake_home();
        let mut dto = custom_dto();
        mutate(&mut dto);
        let error = prefs::save_preferences_at(&home, &dto).expect_err(name);
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{name}");
        assert!(
            !home.join("Library").exists(),
            "{name}: reddedilen kayıt depo klasörünü bile oluşturmamalı"
        );
    }

    let accepted: &[(&str, Mutate)] = &[
        ("hızlı yaş 1", |d| d.quick_clean_age_days = 1),
        ("hızlı yaş 3650", |d| d.quick_clean_age_days = 3650),
        ("büyük dosya 1 bayt", |d| d.clutter_minimum_bytes = 1),
        ("büyük dosya tam 10 GiB", |d| {
            d.clutter_minimum_bytes = 10 * GIB
        }),
        ("çift dosya 0", |d| d.duplicate_minimum_bytes = 0),
        ("çift dosya tam 1 GiB", |d| d.duplicate_minimum_bytes = GIB),
        ("büyük uygulama 0", |d| d.large_app_bytes = 0),
        ("büyük uygulama tam 512 GiB", |d| {
            d.large_app_bytes = 512 * GIB
        }),
        ("disk uyarısı 50", |d| d.disk_warning_percent = 50),
        ("disk uyarısı 99", |d| d.disk_warning_percent = 99),
    ];
    for (name, mutate) in accepted {
        let (_guard, home) = fake_home();
        let mut dto = custom_dto();
        mutate(&mut dto);
        prefs::save_preferences_at(&home, &dto).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

#[test]
fn s02_a_rejected_save_leaves_the_previous_file_byte_identical() {
    let (_guard, home) = fake_home();
    prefs::save_preferences_at(&home, &custom_dto()).unwrap();
    let path = store_dir(&home).join("preferences.toml");
    let before = fs::read(&path).unwrap();

    let mut bad = custom_dto();
    bad.disk_warning_percent = 10;
    assert!(prefs::save_preferences_at(&home, &bad).is_err());

    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(
        state_names(&home)
            .iter()
            .all(|n| !n.starts_with('.') || n == ".state.lock"),
        "{:?}",
        state_names(&home)
    );
}

#[test]
fn s02_nan_null_fractional_negative_overflow_and_string_payloads_fail_to_decode() {
    let base = serde_json::to_value(custom_dto()).unwrap();
    // JS `JSON.stringify(NaN)` null üretir; JSON'da NaN/Infinity sözdizimi yoktur.
    let cases: &[(&str, &str)] = &[
        ("diskWarningPercent", "null"),
        ("diskWarningPercent", "\"NaN\""),
        ("diskWarningPercent", "85.5"),
        ("diskWarningPercent", "-1"),
        ("diskWarningPercent", "256"),
        ("diskWarningPercent", "\"85\""),
        ("quickCleanAgeDays", "null"),
        ("quickCleanAgeDays", "7.5"),
        ("quickCleanAgeDays", "-1"),
        ("quickCleanAgeDays", "4294967296"),
        ("quickCleanAgeDays", "\"7\""),
        ("clutterMinimumBytes", "1e10"),
        ("clutterMinimumBytes", "-5"),
        ("clutterMinimumBytes", "18446744073709551616"),
        ("keepLocalStatistics", "\"false\""),
        ("keepLocalStatistics", "null"),
        ("protectedCookieDomains", "\"a.com\""),
        ("appearance", "null"),
    ];
    for (key, literal) in cases {
        let mut text = base.to_string();
        // Değeri metin düzeyinde değiştir: sayı biçimi (1e10, NaN dizgesi) korunur.
        let old = base[*key].to_string();
        text = text.replacen(
            &format!("\"{key}\":{old}"),
            &format!("\"{key}\":{literal}"),
            1,
        );
        assert!(text.contains(literal), "{key}: yük kurulamadı: {text}");
        let decoded = serde_json::from_str::<PreferencesDto>(&text);
        assert!(decoded.is_err(), "{key}={literal} çözülmemeliydi");
    }
    // Ham NaN/Infinity metni geçerli JSON değildir.
    let nan_text =
        base.to_string()
            .replacen("\"diskWarningPercent\":91", "\"diskWarningPercent\":NaN", 1);
    assert!(serde_json::from_str::<PreferencesDto>(&nan_text).is_err());
    // Eksik alan (eski/yeni arayüz) tüm kaydı düşürür; varsayılan yalnız silme biçiminde var.
    let mut missing = base.clone();
    missing
        .as_object_mut()
        .unwrap()
        .remove("keepLocalStatistics");
    assert!(serde_json::from_value::<PreferencesDto>(missing).is_err());
    let mut no_disposal = base;
    no_disposal
        .as_object_mut()
        .unwrap()
        .remove("defaultDisposal");
    let dto: PreferencesDto = serde_json::from_value(no_disposal).unwrap();
    assert_eq!(dto.default_disposal, DisposalMode::Trash);
}

#[test]
fn bug_p18_b10_range_error_message_is_turkish_and_names_the_field() {
    let (_guard, home) = fake_home();
    let mut dto = custom_dto();
    dto.disk_warning_percent = 10;

    let message = prefs::save_preferences_at(&home, &dto)
        .unwrap_err()
        .to_string();

    // Arayüz bu metni olduğu gibi gösterir (showInvokeError). Beklenen: Türkçe ve alan/aralık adı.
    assert!(
        message.contains("Disk") || message.contains("disk"),
        "mesaj alanı adlandırmıyor: {message:?}"
    );
    assert!(
        !message.contains("preference threshold"),
        "mesaj İngilizce: {message:?}"
    );
}

// ---------------------------------------------- S03 · bozuk / yarım / eski dosya

#[test]
fn s03_corrupt_preferences_variants_never_panic_and_fall_back_to_defaults() {
    // (ad, bayt, sorun bekleniyor mu, hızlı temizlik günü)
    let mut cases: Vec<(&str, Vec<u8>, bool, u32)> = vec![
        ("kesik değer", b"quick_clean_age_days = ".to_vec(), true, 7),
        (
            "yanlış tür",
            b"quick_clean_age_days = \"abc\"\n".to_vec(),
            true,
            7,
        ),
        (
            "aralık dışı",
            b"quick_clean_age_days = 0\nkeep_local_statistics = false\n".to_vec(),
            true,
            7,
        ),
        ("boş dosya", Vec::new(), false, 7),
        (
            "ikili çöp",
            vec![0xff, 0xfe, 0x00, 0x01, 0x80, 0x81],
            true,
            7,
        ),
        // Bozuk bir komşu alan geçerli alanı düşürmez (P18-B1): yaş 14 korunur.
        (
            "sayısal silme biçimi",
            b"quick_clean_age_days = 14\ndefault_disposal = 5\n".to_vec(),
            true,
            14,
        ),
        (
            "metin olarak bool",
            b"quick_clean_age_days = 14\nkeep_local_statistics = \"false\"\n".to_vec(),
            true,
            14,
        ),
        (
            "devasa sayı",
            b"quick_clean_age_days = 99999999999\n".to_vec(),
            true,
            7,
        ),
        (
            "bilinmeyen anahtar (yeni sürüm)",
            b"future_option = 1\nquick_clean_age_days = 14\n".to_vec(),
            false,
            14,
        ),
        (
            "CRLF satır sonu",
            b"quick_clean_age_days = 14\r\nreduce_motion = true\r\n".to_vec(),
            false,
            14,
        ),
        (
            "BOM'lu geçerli dosya",
            "\u{feff}quick_clean_age_days = 14\n".as_bytes().to_vec(),
            false,
            14,
        ),
        (
            "eski sürüm (yalnız iki anahtar)",
            b"quick_clean_age_days = 30\nkeep_local_statistics = false\n".to_vec(),
            false,
            30,
        ),
    ];
    // Çok büyük ama geçerli dosya.
    let mut large = b"quick_clean_age_days = 14\n".to_vec();
    large.extend(std::iter::repeat_n(b'#', 4 * 1024 * 1024));
    cases.push(("4 MiB yorum satırı", large, false, 14));

    for (name, bytes, expect_issue, expect_age) in cases {
        let (_guard, home) = fake_home();
        write_state(&home, "preferences.toml", &bytes);
        let loaded = LocalStore::for_home(&home).unwrap().load_preferences();
        eprintln!(
            "[S03] {name}: issue={:?} age={}",
            loaded
                .issue
                .as_deref()
                .map(|s| s.chars().take(70).collect::<String>()),
            loaded.value.quick_clean_age_days
        );
        assert_eq!(loaded.issue.is_some(), expect_issue, "{name}");
        assert_eq!(loaded.value.quick_clean_age_days, expect_age, "{name}");
        // Okuma kaynak dosyayı yeniden yazmaz.
        assert_eq!(
            fs::read(store_dir(&home).join("preferences.toml")).unwrap(),
            bytes,
            "{name}"
        );
    }
}

#[test]
fn s03_one_bad_field_resets_only_that_field() {
    let (_guard, home) = fake_home();
    write_state(
        &home,
        "preferences.toml",
        b"quick_clean_age_days = 0\nkeep_local_statistics = false\nreduce_motion = true\nappearance = \"dark\"\ndefault_disposal = \"Delete\"\n",
    );

    let loaded = LocalStore::for_home(&home).unwrap().load_preferences();

    assert!(loaded.issue.is_some());
    // Kısmi kurtarma (P18-B1): yalnız bozuk eşik varsayılana döner; gizlilik, hareket, görünüm
    // ve silme biçimi kullanıcının kayıtlı değeri olarak kalır.
    assert_eq!(
        loaded.value,
        Preferences {
            keep_local_statistics: false,
            reduce_motion: true,
            appearance: theme::Appearance::Dark,
            default_disposal: DisposalMode::Delete,
            ..Preferences::default()
        }
    );
}

#[test]
fn s03_corrupt_statistics_variants_never_panic_and_never_get_rewritten() {
    let ok_entry = "[[history]]\nkind = \"QuickClean\"\nlogical_bytes = 5\nat_unix_seconds = 1\n";
    let cases: Vec<(&str, String)> = vec![
        (
            "kesik tablo",
            "operations = 3\nlogical_bytes = 35\n[[history]]".into(),
        ),
        ("yanlış tür", "operations = \"çok\"\n".into()),
        ("negatif sayaç", "operations = -1\n".into()),
        (
            "i64 üstü sayaç",
            "operations = 18446744073709551615\n".into(),
        ),
        (
            "bilinmeyen işlem türü (yeni sürüm)",
            format!(
                "operations = 2\nlogical_bytes = 10\n{ok_entry}[[history]]\nkind = \"Zamanlanmış\"\nlogical_bytes = 5\nat_unix_seconds = 2\n"
            ),
        ),
        ("history sayı", "operations = 1\nhistory = 5\n".into()),
        ("JSON içeriği", "{\"operations\": 3, \"history\": [".into()),
    ];
    for (name, text) in cases {
        let (_guard, home) = fake_home();
        write_state(&home, "statistics.toml", text.as_bytes());
        let store = LocalStore::for_home(&home).unwrap();
        let loaded = store.load_statistics();
        assert!(loaded.issue.is_some(), "{name}: sorun bildirilmeli");
        assert_eq!(loaded.value.operations, 0, "{name}");
        // Yeni kayıt bozuk deftere yazılmaz; baytlar yerinde kalır.
        let error = store
            .record_success_batch_with_category(
                OperationKind::QuickClean,
                StatsCategory::Cache,
                &[1],
            )
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData, "{name}");
        assert_eq!(
            fs::read(store_dir(&home).join("statistics.toml")).unwrap(),
            text.as_bytes(),
            "{name}"
        );
    }
}

#[test]
fn s03_one_bad_history_row_makes_the_whole_ledger_unreadable() {
    let (_guard, home) = fake_home();
    let mut text = String::from("operations = 101\nlogical_bytes = 505\n");
    for i in 0..100 {
        text.push_str(&format!(
            "[[history]]\nkind = \"QuickClean\"\nlogical_bytes = 5\nat_unix_seconds = {i}\n"
        ));
    }
    text.push_str("[[history]]\nkind = \"Bilinmeyen\"\nlogical_bytes = 5\nat_unix_seconds = 200\n");
    write_state(&home, "statistics.toml", text.as_bytes());

    let loaded = LocalStore::for_home(&home).unwrap().load_statistics();

    assert!(loaded.issue.is_some());
    assert!(
        loaded.value.history.is_empty(),
        "100 sağlam satır da kayıp: kısmi kurtarma yok"
    );
}

#[test]
fn s03_successful_writes_leave_no_temp_files_and_orphans_are_ignored_not_swept() {
    let (_guard, home) = fake_home();
    let store = LocalStore::for_home(&home).unwrap();
    for i in 0..20 {
        store
            .record_success_batch_with_category(
                OperationKind::QuickClean,
                StatsCategory::Cache,
                &[i + 1],
            )
            .unwrap();
        prefs::save_preferences_at(&home, &recording_dto()).unwrap();
    }
    assert_eq!(
        state_names(&home),
        vec![".state.lock", "preferences.toml", "statistics.toml"]
    );

    // Çökmüş bir sürecin bıraktığı yetim geçici dosya.
    let orphan = store_dir(&home).join(".statistics.toml.99999-0");
    fs::write(&orphan, b"yarim").unwrap();
    store
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Cache, &[1])
        .unwrap();
    assert_eq!(store.load_statistics().value.operations, 21);
    assert!(orphan.exists(), "yetim dosya temizlenmiyor (gözlem)");
}

#[test]
fn s03_failed_write_keeps_the_previous_bytes_and_leaves_no_temp_file() {
    if is_root() {
        return;
    }
    let (_guard, home) = fake_home();
    prefs::save_preferences_at(&home, &recording_dto()).unwrap();
    let store = LocalStore::for_home(&home).unwrap();
    store
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Cache, &[7])
        .unwrap();
    let prefs_before = fs::read(store_dir(&home).join("preferences.toml")).unwrap();
    let stats_before = fs::read(store_dir(&home).join("statistics.toml")).unwrap();
    let names_before = state_names(&home);

    {
        let _ro = Restore::lock(&store_dir(&home), 0o500);
        let mut other = recording_dto();
        other.quick_clean_age_days = 99;
        assert!(prefs::save_preferences_at(&home, &other).is_err());
        assert!(
            store
                .record_success_batch_with_category(
                    OperationKind::QuickClean,
                    StatsCategory::Log,
                    &[9]
                )
                .is_err()
        );
    }

    assert_eq!(
        fs::read(store_dir(&home).join("preferences.toml")).unwrap(),
        prefs_before
    );
    assert_eq!(
        fs::read(store_dir(&home).join("statistics.toml")).unwrap(),
        stats_before
    );
    assert_eq!(state_names(&home), names_before, "geçici dosya kalmamalı");
}

#[test]
fn bug_p18_b1_corrupt_preferences_are_not_presented_as_defaults_without_notice() {
    let (_guard, home) = fake_home();
    write_state(
        &home,
        "preferences.toml",
        b"quick_clean_age_days = 0\nkeep_local_statistics = false\n",
    );

    let shown = prefs::get_preferences_at(&home);

    // Beklenen: hata dönmesi YA DA DTO'nun bir sorun/uyarı alanı taşıması.
    let signalled = match &shown {
        Err(_) => true,
        Ok(dto) => {
            // DTO'nun bilinen 12 alanı dışında bir anahtarı (sorun/uyarı) varsa haber verilmiştir.
            let known = as_json(&custom_dto());
            as_json(dto)
                .as_object()
                .unwrap()
                .keys()
                .any(|key| known.get(key).is_none())
        }
    };
    assert!(
        signalled,
        "get_preferences Ok(varsayılanlar) döndü ve bozulmayı haber vermedi: keepLocalStatistics={:?}",
        shown.as_ref().map(|d| d.keep_local_statistics)
    );
}

#[test]
fn bug_p18_b1_next_save_silently_reverts_the_statistics_opt_out() {
    let (_guard, home) = fake_home();
    // Kullanıcı opt-out yaptı; dosyaya sonradan (elle düzenleme/başka sürüm) aralık dışı bir alan girdi.
    write_state(
        &home,
        "preferences.toml",
        b"quick_clean_age_days = 0\nkeep_local_statistics = false\n",
    );

    // Arayüz tam bu DTO'yu alır (`currentPrefs`), bir eşiği değiştirir ve Kaydet der. Geçerli
    // alan (gizlilik tercihi) korunur: ekran 'Kapalı' gösterir, yalnız bozuk eşik varsayılana döner.
    let mut shown = prefs::get_preferences_at(&home).unwrap();
    assert!(
        !shown.keep_local_statistics,
        "ekran kaydedilmiş 'Kapalı'yı göstermeli"
    );
    shown.quick_clean_age_days = 14;
    prefs::save_preferences_at(&home, &shown).unwrap();

    let store = LocalStore::for_home(&home).unwrap();
    store
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Cache, &[10])
        .unwrap();
    assert_eq!(
        store.load_statistics().value.operations,
        0,
        "kullanıcı opt-out yapmıştı; hiçbir kayıt yazılmamalıydı"
    );
}

#[test]
fn bug_p18_b2_save_over_a_corrupt_preferences_file_keeps_a_recoverable_copy() {
    let (_guard, home) = fake_home();
    let corrupt: &[u8] = b"quick_clean_age_days = 0\ndefault_disposal = \"Delete\"\nprotected_cookie_domains = [\"banka.com\"]\n";
    write_state(&home, "preferences.toml", corrupt);

    let shown = prefs::get_preferences_at(&home).unwrap();
    prefs::save_preferences_at(&home, &shown).unwrap();

    let recoverable = fs::read_dir(store_dir(&home)).unwrap().any(|e| {
        fs::read(e.unwrap().path())
            .map(|bytes| bytes == corrupt)
            .unwrap_or(false)
    });
    assert!(
        recoverable,
        "özgün baytlar hiçbir yerde kalmadı; dosyalar: {:?}",
        state_names(&home)
    );
}

#[test]
fn bug_p18_b3_corrupt_statistics_are_reported_not_shown_as_zero() {
    let (_guard, home) = fake_home();
    write_state(
        &home,
        "statistics.toml",
        b"operations = 40\nlogical_bytes = 123\n[[history]]",
    );

    let shown = quick::get_statistics_at(&home);

    // Kaynak yorumu "Fails loudly when the store cannot be opened" der; açılabilen ama bozuk dosya sessiz.
    assert!(
        shown.is_err(),
        "Ok(task_count={}, history={}) döndü: bozulma görünmüyor",
        shown.as_ref().map_or(0, |s| s.task_count),
        shown.as_ref().map_or(0, |s| s.history.len())
    );
}

#[test]
fn bug_p18_b4_corrupt_ledger_message_is_turkish_and_actionable() {
    let (_guard, home) = fake_home();
    write_state(&home, "statistics.toml", b"operations = ");
    let mut issues = Vec::new();

    tauri_commands::record_stats_or_issue(
        &home,
        OperationKind::QuickClean,
        StatsCategory::Cache,
        DisposalMode::Trash,
        &[10],
        &mut issues,
    );

    assert_eq!(issues.len(), 1, "{issues:?}");
    let message = &issues[0];
    assert!(
        !message.contains("existing statistics are corrupt"),
        "temizlik raporuna giren metin İngilizce: {message:?}"
    );
    assert!(
        message.contains("statistics.toml") || message.to_lowercase().contains("sıfırla"),
        "kullanıcıya ne yapacağı söylenmiyor: {message:?}"
    );
}

#[test]
fn bug_p18_b5_dropped_statistics_are_mentioned_in_the_clean_report() {
    let (_guard, home) = fake_home();
    write_state(&home, "preferences.toml", b"quick_clean_age_days = ");
    let mut issues = Vec::new();

    tauri_commands::record_stats_or_issue(
        &home,
        OperationKind::QuickClean,
        StatsCategory::Cache,
        DisposalMode::Trash,
        &[10, 20],
        &mut issues,
    );

    assert!(
        !store_dir(&home).join("statistics.toml").exists(),
        "kayıt yazılmadı (fail-closed, e2e_durability ile uyumlu)"
    );
    assert!(
        !issues.is_empty(),
        "temizlik başarılı bildirildi ama istatistik düştü ve rapor bunu söylemiyor"
    );
}

// ---------------------------------------- P18 paketi: kurtarma, yedek, Türkçe hata

fn field_error(mutate: impl FnOnce(&mut PreferencesDto)) -> String {
    let (_guard, home) = fake_home();
    let mut dto = custom_dto();
    mutate(&mut dto);
    prefs::save_preferences_at(&home, &dto)
        .unwrap_err()
        .to_string()
}

#[test]
fn p18_b10_every_range_error_names_its_field_and_range_in_turkish() {
    let cases: [(&str, String); 6] = [
        (
            "Hızlı temizlik",
            field_error(|d| d.quick_clean_age_days = 0),
        ),
        ("Büyük dosya", field_error(|d| d.clutter_minimum_bytes = 0)),
        (
            "Eski indirilenler",
            field_error(|d| d.clutter_minimum_age_days = 3651),
        ),
        (
            "Çift dosya",
            field_error(|d| d.duplicate_minimum_bytes = GIB + 1),
        ),
        ("Disk uyarı", field_error(|d| d.disk_warning_percent = 10)),
        ("Yazı boyutu", field_error(|d| d.ui_scale_percent = 99)),
    ];
    for (label, message) in cases {
        assert!(message.contains(label), "{label}: {message:?}");
        assert!(
            message.contains("arasında"),
            "{label}: aralık yok: {message:?}"
        );
        assert!(
            !message.contains("preference"),
            "{label}: İngilizce: {message:?}"
        );
    }
}

#[test]
fn p18_b1_valid_fields_survive_an_invalid_neighbour_and_the_screen_says_which_was_reset() {
    let (_guard, home) = fake_home();
    write_state(
        &home,
        "preferences.toml",
        b"quick_clean_age_days = 0\nkeep_local_statistics = false\ndefault_disposal = \"Delete\"\nreduce_motion = true\ndisk_warning_percent = 70\nprotected_cookie_domains = [\"banka.com\"]\n",
    );

    let shown = prefs::get_preferences_at(&home).unwrap();

    assert_eq!(
        shown.quick_clean_age_days, 7,
        "yalnız bozuk alan varsayılana döner"
    );
    assert!(!shown.keep_local_statistics);
    assert_eq!(shown.default_disposal, DisposalMode::Delete);
    assert!(shown.reduce_motion);
    assert_eq!(shown.disk_warning_percent, 70);
    assert_eq!(shown.protected_cookie_domains, ["banka.com"]);
    let issue = shown.issue.expect("sorun bildirilmeli");
    assert!(issue.contains("Hızlı temizlik"), "{issue}");
    assert!(issue.contains("preferences.toml"), "{issue}");
}

#[test]
fn p18_b1_wrong_type_field_is_reset_and_named() {
    let (_guard, home) = fake_home();
    write_state(
        &home,
        "preferences.toml",
        b"quick_clean_age_days = \"abc\"\nreduce_motion = true\n",
    );

    let shown = prefs::get_preferences_at(&home).unwrap();

    assert_eq!(shown.quick_clean_age_days, 7);
    assert!(shown.reduce_motion);
    assert!(shown.issue.expect("sorun").contains("quick_clean_age_days"));
}

#[test]
fn p18_b1_unparsable_file_shows_defaults_with_an_issue_and_a_valid_file_has_none() {
    let (_guard, home) = fake_home();
    write_state(&home, "preferences.toml", b"quick_clean_age_days = ");
    let shown = prefs::get_preferences_at(&home).unwrap();
    assert_eq!(shown.quick_clean_age_days, 7);
    assert!(shown.issue.expect("sorun").contains("preferences.toml"));

    let (_guard2, home2) = fake_home();
    prefs::save_preferences_at(&home2, &custom_dto()).unwrap();
    let ok = prefs::get_preferences_at(&home2).unwrap();
    assert!(ok.issue.is_none());
    assert!(
        as_json(&ok).get("issue").is_none(),
        "sorun yokken anahtar hiç gönderilmez"
    );
}

#[test]
fn p18_b1_a_partly_bad_file_never_preselects_a_permanent_default_for_a_clean_without_mode() {
    let (_guard, home) = fake_home();
    write_state(
        &home,
        "preferences.toml",
        b"quick_clean_age_days = 0\ndefault_disposal = \"Delete\"\n",
    );
    assert_eq!(
        tauri_commands::resolve_mode(&home, None),
        DisposalMode::Trash,
        "bozuk dosyada biçim güvenli varsayılana düşer"
    );
}

#[test]
fn p18_b2_a_valid_preferences_file_is_not_backed_up_on_save() {
    let (_guard, home) = fake_home();
    prefs::save_preferences_at(&home, &custom_dto()).unwrap();
    let before = state_names(&home);
    prefs::save_preferences_at(&home, &recording_dto()).unwrap();
    assert_eq!(state_names(&home), before);
}

#[test]
fn p18_b2_an_unparsable_file_is_kept_byte_for_byte_before_it_is_replaced() {
    let (_guard, home) = fake_home();
    let corrupt: &[u8] = b"quick_clean_age_days = \xFF\xFE binary garbage";
    write_state(&home, "preferences.toml", corrupt);

    prefs::save_preferences_at(&home, &custom_dto()).unwrap();

    let backup = state_names(&home)
        .into_iter()
        .find(|name| name.starts_with("preferences.toml.bozuk-"))
        .expect("yedek dosyası");
    assert_eq!(fs::read(store_dir(&home).join(backup)).unwrap(), corrupt);
    assert!(prefs::get_preferences_at(&home).unwrap().issue.is_none());
}

#[test]
fn p18_b3_the_corrupt_statistics_error_is_turkish_and_says_how_to_recover() {
    let (_guard, home) = fake_home();
    write_state(&home, "statistics.toml", b"operations = ");

    let message = quick::get_statistics_at(&home).unwrap_err().to_string();

    assert!(message.contains("statistics.toml"), "{message}");
    assert!(message.contains("bozuk"), "{message}");
    assert!(message.contains("Kayıtları sil"), "{message}");
}

// --------------------------------------------- bir eylem = bir işlem (operation_id)

#[test]
fn op_one_action_with_several_categories_is_one_operation_with_one_row_each() {
    let (_guard, home) = fake_home();
    let store = LocalStore::for_home(&home).unwrap();

    let id = store
        .record_operation(
            OperationKind::QuickClean,
            DisposalMode::Trash,
            &[
                (StatsCategory::Cache, &[10, 20][..]),
                (StatsCategory::Log, &[5][..]),
                (StatsCategory::Development, &[][..]),
            ],
            None,
        )
        .unwrap()
        .expect("kayıt yazılmalı");

    let ledger = store.load_statistics().value;
    assert_eq!((ledger.operations, ledger.logical_bytes), (1, 35));
    assert_eq!(ledger.history.len(), 2, "boş kategori satır yazmaz");
    assert!(ledger.history.iter().all(|row| row.operation_id == id));
    assert_eq!(
        ledger
            .history
            .iter()
            .map(|row| (row.category, row.logical_bytes))
            .collect::<Vec<_>>(),
        [(StatsCategory::Cache, 30), (StatsCategory::Log, 5)]
    );
    // Hiçbir şey yoksa kayıt da, numara da yok.
    assert_eq!(
        store
            .record_operation(OperationKind::QuickClean, DisposalMode::Trash, &[], None)
            .unwrap(),
        None
    );
}

#[test]
fn op_join_reuses_the_number_only_while_that_operation_is_the_last_row() {
    let (_guard, home) = fake_home();
    let store = LocalStore::for_home(&home).unwrap();
    let part = |bytes: &'static [u64]| [(StatsCategory::Application, bytes)];

    let first = store
        .record_operation(
            OperationKind::Application,
            DisposalMode::Trash,
            &part(&[7]),
            None,
        )
        .unwrap()
        .unwrap();
    let joined = store
        .record_operation(
            OperationKind::Application,
            DisposalMode::Trash,
            &part(&[3]),
            Some(first),
        )
        .unwrap()
        .unwrap();
    assert_eq!(joined, first);
    let ledger = store.load_statistics().value;
    assert_eq!(
        (
            ledger.operations,
            ledger.logical_bytes,
            ledger.history.len()
        ),
        (1, 10, 2)
    );

    // Araya başka bir işlem girince eski numara katılmaz.
    let other = store
        .record_operation(
            OperationKind::QuickClean,
            DisposalMode::Trash,
            &part(&[1]),
            None,
        )
        .unwrap()
        .unwrap();
    assert_ne!(other, first);
    let late = store
        .record_operation(
            OperationKind::Application,
            DisposalMode::Trash,
            &part(&[1]),
            Some(first),
        )
        .unwrap()
        .unwrap();
    assert!(late != first && late != other);
    assert_eq!(store.load_statistics().value.operations, 3);
    // 0 hiçbir zaman katılma numarası olmaz (eski satırlar 0 taşır).
    let legacy = store
        .record_operation(
            OperationKind::Application,
            DisposalMode::Trash,
            &part(&[1]),
            Some(0),
        )
        .unwrap()
        .unwrap();
    assert_ne!(legacy, 0);
}

#[test]
fn op_opt_out_records_nothing_and_returns_no_number() {
    let (_guard, home) = fake_home();
    prefs::save_preferences_at(&home, &custom_dto()).unwrap(); // keep_local_statistics = false
    let store = LocalStore::for_home(&home).unwrap();
    let id = store
        .record_operation(
            OperationKind::QuickClean,
            DisposalMode::Trash,
            &[(StatsCategory::Cache, &[1][..])],
            None,
        )
        .unwrap();
    assert_eq!(id, None);
    assert!(!store_dir(&home).join("statistics.toml").exists());
}

/// P17-B7: kaydedilemeyen istatistik temizlik raporunda `notes`ta durur; `issues` yalnız dosya
/// hatalarıdır (arayüz bunları "N öğe taşınamadı" diye sayar).
#[test]
fn p17_b7_a_quick_clean_with_a_corrupt_ledger_reports_a_note_and_no_file_issue() {
    let _serial = quick_serial();
    let (_guard, home) = fake_home();
    fs::create_dir(home.join(".Trash")).unwrap();
    prefs::save_preferences_at(&home, &recording_dto()).unwrap();
    write_state(&home, "statistics.toml", b"operations = ");
    let path = home.join("Library/Caches/com.vendor.tool/a.bin");
    support::own_cache_of(&path);
    write(&path, &[1u8; 64]);
    age_days(&path, 30);

    quick::start_quick_scan_at(&home).unwrap();
    let report =
        quick::perform_quick_clean_at(&["Caches".into()], Some(DisposalMode::Trash)).unwrap();

    assert_eq!((report.moved_count, report.failed_count), (1, 0));
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    assert_eq!(report.notes.len(), 1, "{:?}", report.notes);
    assert!(
        report.notes[0].contains("statistics.toml"),
        "{:?}",
        report.notes
    );
}

// ----------------------------------------- salt okunur okuma (P16-B8) ve kilit yarışları

#[test]
fn read_preferences_never_creates_the_state_folder_and_reads_what_is_there() {
    let (_guard, home) = fake_home();
    let loaded = LocalStore::read_preferences(&home);
    assert_eq!(loaded.value, Preferences::default());
    assert!(loaded.issue.is_none());
    assert!(
        !home.join("Library").exists(),
        "salt okunur okuma hiçbir klasör oluşturmaz"
    );

    prefs::save_preferences_at(&home, &custom_dto()).unwrap();
    let loaded = LocalStore::read_preferences(&home);
    assert_eq!(loaded.value.quick_clean_age_days, 12);
    assert!(loaded.issue.is_none());

    // Bozuk dosya: kurtarılan alanlar ve sorun yine gelir.
    write_state(
        &home,
        "preferences.toml",
        b"quick_clean_age_days = 0\nreduce_motion = true\n",
    );
    let loaded = LocalStore::read_preferences(&home);
    assert!(loaded.value.reduce_motion && loaded.issue.is_some());
}

// ------------------------------------------------------------- S04 · istatistik

#[test]
fn s04_quick_clean_with_one_category_is_one_operation() {
    let _serial = quick_serial();
    let (_guard, home) = fake_home();
    fs::create_dir(home.join(".Trash")).unwrap();
    for name in ["a.bin", "b.bin", "c.bin"] {
        let path = home.join("Library/Caches/com.vendor.tool").join(name);
        support::own_cache_of(&path);
        write(&path, &[1u8; 100]);
        age_days(&path, 30);
    }

    quick::start_quick_scan_at(&home).unwrap();
    let report =
        quick::perform_quick_clean_at(&["Caches".into()], Some(DisposalMode::Trash)).unwrap();

    assert_eq!(report.moved_count, 3, "{:?}", report.issues);
    let dto = quick::get_statistics_at(&home).unwrap();
    assert_eq!(dto.task_count, 1, "3 dosya = 1 işlem");
    assert_eq!(dto.history.len(), 1);
    assert_eq!(dto.history[0].bytes, 300);
    assert_eq!(dto.history[0].category, "Önbellek");
}

#[test]
fn bug_p18_b6_one_quick_clean_click_with_three_categories_is_one_operation() {
    let _serial = quick_serial();
    let (_guard, home) = fake_home();
    fs::create_dir(home.join(".Trash")).unwrap();
    for rel in [
        "Library/Caches/com.vendor.tool/a.bin",
        "Library/Logs/com.vendor.tool/a.log",
        "Library/Developer/Xcode/DerivedData/Proj/a.o",
    ] {
        let path = home.join(rel);
        write(&path, &[1u8; 100]);
        age_days(&path, 30);
        support::own_cache_of(&path);
    }

    quick::start_quick_scan_at(&home).unwrap();
    // Arayüzdeki varsayılan seçim: Önbellek + Günlük + Geliştirme tek onayla.
    let report = quick::perform_quick_clean_at(
        &["Caches".into(), "Logs".into(), "Development".into()],
        Some(DisposalMode::Trash),
    )
    .unwrap();
    assert_eq!(report.moved_count, 3, "{:?}", report.issues);

    let dto = quick::get_statistics_at(&home).unwrap();
    eprintln!(
        "[S04] tek tıklama → task_count={} satırlar={:?}",
        dto.task_count,
        dto.history
            .iter()
            .map(|h| (&h.category, h.timestamp))
            .collect::<Vec<_>>()
    );
    assert_eq!(dto.task_count, 1, "bir temizlik = bir işlem");
    // Kategori kırılımı (İstatistikler'deki kategori süzgeci) korunur: üç satır, tek işlem numarası.
    assert_eq!(dto.history.len(), 3);
    assert!(
        dto.history
            .iter()
            .all(|row| row.operation_id == dto.history[0].operation_id)
    );
    assert_ne!(dto.history[0].operation_id, 0);
}

#[test]
fn s04_history_is_newest_first_and_totals_and_titles_come_from_the_ledger() {
    let (_guard, home) = fake_home();
    let store = LocalStore::for_home(&home).unwrap();
    let plan: [(OperationKind, StatsCategory, &[u64]); 6] = [
        (OperationKind::QuickClean, StatsCategory::Cache, &[GIB / 2]),
        (OperationKind::QuickClean, StatsCategory::Log, &[10, 20]),
        (
            OperationKind::SelectedFolder,
            StatsCategory::Duplicate,
            &[5 * MIB],
        ),
        (OperationKind::SelectedFolder, StatsCategory::Photo, &[MIB]),
        (
            OperationKind::Application,
            StatsCategory::Application,
            &[GIB / 2],
        ),
        (OperationKind::QuickClean, StatsCategory::Development, &[7]),
    ];
    for (kind, category, sizes) in plan {
        store
            .record_success_batch_with_category(kind, category, sizes)
            .unwrap();
    }

    let dto = quick::get_statistics_at(&home).unwrap();

    assert_eq!(dto.task_count, 6);
    let expected_bytes = GIB + 30 + 5 * MIB + MIB + 7;
    assert!((dto.cleaned_gigabytes - expected_bytes as f64 / GIB as f64).abs() < 1e-9);
    let titles: Vec<(&str, &str)> = dto
        .history
        .iter()
        .map(|h| (h.operation.as_str(), h.category.as_str()))
        .collect();
    assert_eq!(
        titles,
        vec![
            ("Hızlı Temizlik", "Geliştirme"),
            ("Uygulama Kaldırma", "Uygulama"),
            // Eski "Seçilen Klasör" satırları kategoriden ekran adına çevrilir (P14-E14).
            ("Fotoğraflar", "Fotoğraf"),
            ("Çift Dosyalar", "Çift dosya"),
            ("Hızlı Temizlik", "Günlük"),
            ("Hızlı Temizlik", "Önbellek"),
        ]
    );
    let stamps: Vec<u64> = dto.history.iter().map(|h| h.timestamp).collect();
    assert!(stamps.windows(2).all(|w| w[0] >= w[1]), "{stamps:?}");
}

#[test]
fn s04_history_order_follows_insertion_not_timestamp_when_the_clock_went_backwards() {
    let (_guard, home) = fake_home();
    write_ledger(
        &home,
        vec![
            entry(OperationKind::QuickClean, StatsCategory::Cache, 1, 300),
            entry(OperationKind::QuickClean, StatsCategory::Log, 1, 100),
            entry(OperationKind::QuickClean, StatsCategory::Browser, 1, 200),
        ],
    );

    let dto = quick::get_statistics_at(&home).unwrap();

    let stamps: Vec<u64> = dto.history.iter().map(|h| h.timestamp).collect();
    // Gözlem: sıra eklenme sırasının tersidir; saat geri alınırsa "en yeni başta" bozulur.
    assert_eq!(stamps, vec![200, 100, 300]);
}

#[test]
fn s04_legacy_per_file_rows_and_missing_keys_still_decode() {
    let (_guard, home) = fake_home();
    write_state(
        &home,
        "statistics.toml",
        b"operations = 3\nlogical_bytes = 60\n\
[[history]]\nkind = \"QuickClean\"\nlogical_bytes = 10\nat_unix_seconds = 1\n\
[[history]]\nkind = \"SelectedFolder\"\nlogical_bytes = 20\nat_unix_seconds = 2\ncategory = \"Photo\"\n\
[[history]]\nkind = \"Application\"\nlogical_bytes = 30\nat_unix_seconds = 3\ncategory = \"Application\"\ndisposal = \"Delete\"\n",
    );

    let dto = quick::get_statistics_at(&home).unwrap();

    assert_eq!(dto.task_count, 3);
    let categories: Vec<&str> = dto.history.iter().map(|h| h.category.as_str()).collect();
    assert_eq!(categories, vec!["Uygulama", "Fotoğraf", "Diğer"]);
    // Eski dosyaya yeni kayıt eklenir; eski satırlar korunur.
    LocalStore::for_home(&home)
        .unwrap()
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Cache, &[5])
        .unwrap();
    assert_eq!(quick::get_statistics_at(&home).unwrap().task_count, 4);
}

#[test]
fn s04_ten_thousand_row_ledger_loads_appends_and_serialises_within_budget() {
    let (_guard, home) = fake_home();
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let history: Vec<HistoryEntry> = (0..10_000u64)
        .map(|i| {
            entry(
                OperationKind::QuickClean,
                StatsCategory::Cache,
                (i % 977 + 1) * 1024,
                now - (10_000 - i) * 300,
            )
        })
        .collect();
    write_ledger(&home, history);
    let file_len = fs::metadata(store_dir(&home).join("statistics.toml"))
        .unwrap()
        .len();

    let started = Instant::now();
    let dto = quick::get_statistics_at(&home).unwrap();
    let load = started.elapsed();
    let payload = serde_json::to_string(&dto).unwrap();

    let started = Instant::now();
    LocalStore::for_home(&home)
        .unwrap()
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Log, &[42])
        .unwrap();
    let append = started.elapsed();

    eprintln!(
        "[S04] 10 000 satır: dosya={} bayt, get_statistics_at={:?}, IPC JSON={} bayt, tek ekleme (oku+yaz+fsync)={:?}",
        file_len,
        load,
        payload.len(),
        append
    );
    assert_eq!(dto.task_count, 10_000);
    assert_eq!(dto.history.len(), 10_000);
    assert_eq!(dto.history[0].timestamp, now - 300, "en yeni başta");
    // Hata ayıklama (debug) derlemesinde bile cömert bütçe.
    assert!(load < Duration::from_secs(3), "{load:?}");
    assert!(append < Duration::from_secs(3), "{append:?}");
    assert_eq!(quick::get_statistics_at(&home).unwrap().task_count, 10_001);
}

#[test]
fn s04_ledger_growth_is_unbounded_and_every_append_rewrites_the_whole_file() {
    let (_guard, home) = fake_home();
    let now = 1_700_000_000u64;
    write_ledger(
        &home,
        (0..2_000u64)
            .map(|i| {
                entry(
                    OperationKind::QuickClean,
                    StatsCategory::Cache,
                    1024,
                    now + i,
                )
            })
            .collect(),
    );
    let path = store_dir(&home).join("statistics.toml");
    let before = fs::metadata(&path).unwrap().len();

    LocalStore::for_home(&home)
        .unwrap()
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Cache, &[1])
        .unwrap();

    let after = fs::metadata(&path).unwrap().len();
    // Gözlem: budama/eski kayıt arşivi yok; dosya yalnız büyür.
    assert!(after > before, "{before} -> {after}");
    eprintln!("[S04] satır başına ≈ {} bayt", before / 2_000);
}

// ------------------------------------------------------------------ S05 · gizlilik

#[test]
fn s05_opt_out_writes_no_statistics_keeps_old_data_and_resumes_on_top_of_it() {
    let (_guard, home) = fake_home();
    let store = LocalStore::for_home(&home).unwrap();
    store
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Cache, &[100])
        .unwrap();
    store
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Log, &[200])
        .unwrap();
    let ledger = store_dir(&home).join("statistics.toml");
    let before = fs::read(&ledger).unwrap();

    let mut off = default_dto(&home);
    off.keep_local_statistics = false;
    prefs::save_preferences_at(&home, &off).unwrap();
    let mut issues = Vec::new();
    for _ in 0..3 {
        tauri_commands::record_stats_or_issue(
            &home,
            OperationKind::QuickClean,
            StatsCategory::Cache,
            DisposalMode::Trash,
            &[1, 2, 3],
            &mut issues,
        );
    }
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(
        fs::read(&ledger).unwrap(),
        before,
        "kapalıyken defter değişmez"
    );
    // Mevcut veri silinmez ve ekranda görünmeye devam eder.
    let shown = quick::get_statistics_at(&home).unwrap();
    assert_eq!((shown.task_count, shown.history.len()), (2, 2));

    // Tekrar açınca eski verinin üstüne eklenir; kapalıyken yapılan 3 temizlik kayıptır.
    let mut on = default_dto(&home);
    on.keep_local_statistics = true;
    prefs::save_preferences_at(&home, &on).unwrap();
    tauri_commands::record_stats_or_issue(
        &home,
        OperationKind::QuickClean,
        StatsCategory::Cache,
        DisposalMode::Trash,
        &[7],
        &mut issues,
    );
    assert_eq!(quick::get_statistics_at(&home).unwrap().task_count, 3);
}

#[test]
fn s05_opt_out_on_a_fresh_home_never_creates_a_statistics_file() {
    let (_guard, home) = fake_home();
    let mut off = custom_dto();
    off.keep_local_statistics = false;
    prefs::save_preferences_at(&home, &off).unwrap();
    let mut issues = Vec::new();

    tauri_commands::record_stats_or_issue(
        &home,
        OperationKind::SelectedFolder,
        StatsCategory::Duplicate,
        DisposalMode::Delete,
        &[10],
        &mut issues,
    );

    assert!(issues.is_empty());
    assert!(!store_dir(&home).join("statistics.toml").exists());
    // Yalnız kilit dosyası ve ayarlar vardır.
    assert_eq!(state_names(&home), vec![".state.lock", "preferences.toml"]);
}

#[test]
fn s05_quick_clean_with_opt_out_still_reports_success_and_records_nothing() {
    let _serial = quick_serial();
    let (_guard, home) = fake_home();
    fs::create_dir(home.join(".Trash")).unwrap();
    let file = home.join("Library/Caches/com.vendor.tool/a.bin");
    support::own_cache_of(&file);
    write(&file, &[1u8; 64]);
    age_days(&file, 30);
    let mut off = custom_dto();
    off.keep_local_statistics = false;
    prefs::save_preferences_at(&home, &off).unwrap();

    quick::start_quick_scan_at(&home).unwrap();
    let report =
        quick::perform_quick_clean_at(&["Caches".into()], Some(DisposalMode::Trash)).unwrap();

    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    assert!(!store_dir(&home).join("statistics.toml").exists());
}

#[test]
fn bug_p18_b7_a_command_exists_to_erase_recorded_statistics() {
    let main_rs = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/main.rs")).unwrap();
    let handler = main_rs
        .split("generate_handler![")
        .nth(1)
        .and_then(|rest| rest.split(']').next())
        .unwrap();
    let has_erase = handler.lines().any(|line| {
        let line = line.to_lowercase();
        (line.contains("statistic") || line.contains("stats") || line.contains("history"))
            && ["clear", "reset", "delete", "erase", "wipe", "purge"]
                .iter()
                .any(|verb| line.contains(verb))
    });
    assert!(
        has_erase,
        "main.rs komut listesinde istatistik silen komut yok; yalnız get_statistics var"
    );
}

#[test]
fn p18_b7_reset_removes_the_ledger_keeps_the_preferences_and_recording_resumes() {
    let (_guard, home) = fake_home();
    prefs::save_preferences_at(&home, &recording_dto()).unwrap();
    let store = LocalStore::for_home(&home).unwrap();
    store
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Cache, &[10])
        .unwrap();
    assert_eq!(quick::get_statistics_at(&home).unwrap().task_count, 1);
    let prefs_before = fs::read(store_dir(&home).join("preferences.toml")).unwrap();

    assert!(quick::reset_statistics_at(&home).unwrap());

    assert!(!store_dir(&home).join("statistics.toml").exists());
    let dto = quick::get_statistics_at(&home).unwrap();
    assert_eq!((dto.task_count, dto.history.len()), (0, 0));
    assert_eq!(
        fs::read(store_dir(&home).join("preferences.toml")).unwrap(),
        prefs_before
    );
    store
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Log, &[5])
        .unwrap();
    assert_eq!(quick::get_statistics_at(&home).unwrap().task_count, 1);

    let (_guard2, empty_home) = fake_home();
    assert!(
        !quick::reset_statistics_at(&empty_home).unwrap(),
        "silinecek defter yoksa hata değil, false"
    );
}

#[test]
fn p18_b7_reset_repairs_a_corrupt_ledger() {
    let (_guard, home) = fake_home();
    prefs::save_preferences_at(&home, &recording_dto()).unwrap();
    write_state(&home, "statistics.toml", b"operations = ");
    assert!(quick::get_statistics_at(&home).is_err());
    let store = LocalStore::for_home(&home).unwrap();
    assert!(
        store
            .record_success_batch_with_category(
                OperationKind::QuickClean,
                StatsCategory::Cache,
                &[1]
            )
            .is_err()
    );

    quick::reset_statistics_at(&home).unwrap();

    assert!(quick::get_statistics_at(&home).is_ok());
    store
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Cache, &[1])
        .unwrap();
}

#[test]
fn p18_b7_reset_unlinks_a_symlinked_ledger_without_touching_its_target() {
    let (_guard, home) = fake_home();
    let secret = home.join("secret.toml");
    fs::write(&secret, "operations = 7\n").unwrap();
    LocalStore::for_home(&home).unwrap();
    symlink(&secret, store_dir(&home).join("statistics.toml")).unwrap();

    assert!(quick::reset_statistics_at(&home).unwrap());

    assert!(fs::symlink_metadata(store_dir(&home).join("statistics.toml")).is_err());
    assert_eq!(fs::read_to_string(&secret).unwrap(), "operations = 7\n");
}

#[test]
fn bug_p18_b9_history_rows_expose_the_disposal_mode() {
    let (_guard, home) = fake_home();
    LocalStore::for_home(&home)
        .unwrap()
        .record_disposed_batch(
            OperationKind::QuickClean,
            StatsCategory::Cache,
            DisposalMode::SecureDelete,
            &[10],
        )
        .unwrap();
    // Defterde saklanır…
    let raw = fs::read_to_string(store_dir(&home).join("statistics.toml")).unwrap();
    assert!(raw.contains("disposal = \"SecureDelete\""), "{raw}");

    let json = serde_json::to_string(&quick::get_statistics_at(&home).unwrap()).unwrap();

    // …ama IPC yanıtında yoktur.
    assert!(
        json.to_lowercase().contains("disposal") || json.contains("SecureDelete"),
        "StatsDto.history satırı silme biçimini taşımıyor: {json}"
    );
}

// ------------------------------------------------------- S06 · varsayılan silme biçimi

#[test]
fn s06_missing_mode_follows_the_saved_default_and_an_explicit_mode_wins() {
    let (_guard, home) = fake_home();
    for saved in [
        DisposalMode::Trash,
        DisposalMode::Delete,
        DisposalMode::SecureDelete,
    ] {
        let mut dto = custom_dto();
        dto.default_disposal = saved;
        prefs::save_preferences_at(&home, &dto).unwrap();
        assert_eq!(tauri_commands::resolve_mode(&home, None), saved);
        for explicit in [
            DisposalMode::Trash,
            DisposalMode::Delete,
            DisposalMode::SecureDelete,
        ] {
            assert_eq!(
                tauri_commands::resolve_mode(&home, Some(explicit)),
                explicit
            );
        }
    }
}

#[test]
fn s06_unreadable_or_corrupt_preferences_resolve_to_the_reversible_mode() {
    for bytes in [
        &b"default_disposal = \"Delete\"\nquick_clean_age_days = 0\n"[..],
        b"default_disposal = ",
        b"default_disposal = 7\n",
        b"default_disposal = \"delete\"\n",
        b"default_disposal = \"secureDelete\"\n",
        b"default_disposal = \"Shred\"\n",
    ] {
        let (_guard, home) = fake_home();
        write_state(&home, "preferences.toml", bytes);
        assert_eq!(
            tauri_commands::resolve_mode(&home, None),
            DisposalMode::Trash,
            "{:?}",
            String::from_utf8_lossy(bytes)
        );
    }
    // Ev açılamıyorsa da güvenli biçim.
    assert_eq!(
        tauri_commands::resolve_mode(Path::new("relative/home"), None),
        DisposalMode::Trash
    );
}

#[test]
fn s06_quick_clean_without_mode_uses_a_saved_permanent_default_and_records_it() {
    let _serial = quick_serial();
    let (_guard, home) = fake_home();
    let file = home.join("Library/Caches/com.vendor.tool/a.bin");
    support::own_cache_of(&file);
    write(&file, &[1u8; 64]);
    age_days(&file, 30);
    let mut dto = custom_dto();
    dto.keep_local_statistics = true;
    dto.default_disposal = DisposalMode::Delete;
    prefs::save_preferences_at(&home, &dto).unwrap();

    quick::start_quick_scan_at(&home).unwrap();
    // Arayüz sözleşmesi her çağrıda `mode` gönderir; göndermezse kayıtlı kalıcı varsayılan geçerlidir.
    let report = quick::perform_quick_clean_at(&["Caches".into()], None).unwrap();

    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert!(!file.exists());
    assert!(!home.join(".Trash").exists(), "kalıcı biçim Çöp'e dokunmaz");
    let ledger = LocalStore::for_home(&home).unwrap().load_statistics().value;
    assert_eq!(
        ledger.history.last().unwrap().disposal,
        DisposalMode::Delete
    );
}

// ------------------------------------------------------------ S08 · ölü tercih avı

#[test]
fn s08_quick_clean_age_preference_is_live() {
    let _serial = quick_serial();
    let (_guard, home) = fake_home();
    let file = home.join("Library/Caches/com.vendor.tool/a.bin");
    support::own_cache_of(&file);
    write(&file, &[1u8; 64]);
    age_days(&file, 3);
    let cache_items = |result: &quick::QuickScanResultDto| {
        result
            .categories
            .iter()
            .find(|c| c.category == "Caches")
            .map_or(0, |c| c.item_count)
    };

    assert_eq!(
        cache_items(&quick::start_quick_scan_at(&home).unwrap()),
        0,
        "varsayılan 7 gün"
    );

    let mut dto = default_dto(&home);
    dto.quick_clean_age_days = 1;
    prefs::save_preferences_at(&home, &dto).unwrap();
    assert_eq!(
        cache_items(&quick::start_quick_scan_at(&home).unwrap()),
        1,
        "1 gün"
    );
}

#[test]
fn s08_duplicate_minimum_and_ignore_hidden_preferences_are_live() {
    let (_guard, home) = fake_home();
    let visible = vec![7u8; (3 * MIB / 2) as usize];
    let hidden = vec![9u8; (3 * MIB / 2) as usize];
    for name in ["a1.dat", "a2.dat"] {
        write(&home.join("Downloads").join(name), &visible);
    }
    for name in [".b1.dat", ".b2.dat"] {
        write(&home.join("Downloads").join(name), &hidden);
    }
    let groups = |home: &Path| {
        folders::scan_duplicates_at(home, &home.join("Downloads"))
            .unwrap()
            .groups
            .len()
    };

    assert_eq!(groups(&home), 2, "varsayılan: gizli dosyalar dâhil");

    let mut dto = default_dto(&home);
    dto.ignore_hidden_files = true;
    prefs::save_preferences_at(&home, &dto).unwrap();
    assert_eq!(groups(&home), 1, "gizli dosyaları yok say");

    dto.duplicate_minimum_bytes = 2 * MIB;
    prefs::save_preferences_at(&home, &dto).unwrap();
    assert_eq!(groups(&home), 0, "2 MiB alt sınırı 1,5 MiB'ı eler");
}

#[test]
fn bug_p18_b8_clutter_minimum_age_days_changes_the_deep_scan() {
    let _serial = quick_serial();
    let (_guard, home) = fake_home();
    write(&home.join("Downloads/old.dmg"), &[1u8; 32]);
    age_days(&home.join("Downloads/old.dmg"), 40);
    let mut dto = default_dto(&home);
    dto.clutter_minimum_age_days = 3650; // "10 yıldan genç hiçbir şeyi önerme"
    prefs::save_preferences_at(&home, &dto).unwrap();

    let result = quick::start_deep_scan_at(
        &home,
        &quick::DeepScanOptions {
            downloads: true,
            large_files: false,
        },
    )
    .unwrap();

    assert!(
        result
            .items
            .iter()
            .all(|item| !item.path.contains("old.dmg")),
        "40 günlük dosya 3650 gün eşiğine rağmen öneriliyor: {:?}",
        result.items
    );
}

#[test]
fn p18_b8_deep_scan_age_defaults_to_30_days_and_follows_the_saved_value() {
    let _serial = quick_serial();
    let (_guard, home) = fake_home();
    for (name, days) in [("new.dmg", 20), ("old.dmg", 40), ("older.dmg", 50)] {
        write(&home.join("Downloads").join(name), &[1u8; 32]);
        age_days(&home.join("Downloads").join(name), days);
    }
    let listed = |home: &Path| -> Vec<String> {
        let mut names: Vec<String> = quick::start_deep_scan_at(
            home,
            &quick::DeepScanOptions {
                downloads: true,
                large_files: false,
            },
        )
        .unwrap()
        .items
        .iter()
        .filter_map(|item| item.path.rsplit('/').next().map(str::to_owned))
        .filter(|name| name.ends_with(".dmg"))
        .collect();
        names.sort();
        names
    };

    assert_eq!(listed(&home), ["old.dmg", "older.dmg"], "varsayılan 30 gün");

    let mut dto = default_dto(&home);
    dto.clutter_minimum_age_days = 45;
    prefs::save_preferences_at(&home, &dto).unwrap();
    assert_eq!(listed(&home), ["older.dmg"], "45 gün: 40 günlük elenir");

    dto.clutter_minimum_age_days = 10;
    prefs::save_preferences_at(&home, &dto).unwrap();
    assert_eq!(listed(&home), ["new.dmg", "old.dmg", "older.dmg"], "10 gün");
}

#[test]
fn p18_b8_large_apps_are_marked_from_the_saved_threshold() {
    let (_guard, home) = fake_home();
    write(
        &home.join("Applications/Big.app/Contents/MacOS/bin"),
        &vec![1u8; 3 * MIB as usize],
    );
    write(
        &home.join("Applications/Small.app/Contents/MacOS/bin"),
        &[1u8; 10],
    );
    let roots = vec![apps_cmd::AppScanRoot {
        path: home.join("Applications"),
        source: "User",
    }];
    let marked = |home: &Path| -> Vec<String> {
        let scan = apps_cmd::scan_apps_at(home, &roots, &AtomicBool::new(false), |_| {}).unwrap();
        let mut large: Vec<String> = scan
            .apps
            .iter()
            .filter(|app| app.large)
            .map(|app| app.name.clone())
            .collect();
        large.sort();
        large
    };

    let mut dto = default_dto(&home);
    dto.large_app_bytes = 2 * MIB;
    prefs::save_preferences_at(&home, &dto).unwrap();
    assert_eq!(marked(&home), ["Big"]);

    dto.large_app_bytes = 1;
    prefs::save_preferences_at(&home, &dto).unwrap();
    assert_eq!(marked(&home), ["Big", "Small"]);

    dto.large_app_bytes = 0;
    prefs::save_preferences_at(&home, &dto).unwrap();
    assert!(marked(&home).is_empty(), "0 = işaretleme kapalı");

    // Varsayılan 1 GiB: küçük paketler işaretlenmez.
    let (_guard2, home2) = fake_home();
    write(
        &home2.join("Applications/Big.app/Contents/MacOS/bin"),
        &vec![1u8; 3 * MIB as usize],
    );
    let roots2 = vec![apps_cmd::AppScanRoot {
        path: home2.join("Applications"),
        source: "User",
    }];
    let scan = apps_cmd::scan_apps_at(&home2, &roots2, &AtomicBool::new(false), |_| {}).unwrap();
    assert!(scan.apps.iter().all(|app| !app.large));
}

fn backend_readers(field: &str) -> Vec<String> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    walk(&root, &mut files);
    let mut hits = Vec::new();
    for path in files {
        let rel = path
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        // Egui görünümleri pencerede kullanılmaz; saklama/aktarım dosyaları okuyucu sayılmaz.
        if rel.starts_with("views/")
            || rel == "app.rs"
            || rel == "persistence.rs"
            || rel == "tauri_commands/prefs.rs"
        {
            continue;
        }
        for (number, line) in fs::read_to_string(&path).unwrap().lines().enumerate() {
            if line.contains(field) {
                hits.push(format!("src/{rel}:{}: {}", number + 1, line.trim()));
            }
        }
    }
    hits
}

#[test]
fn s08_live_preferences_have_a_backend_reader() {
    for field in [
        "quick_clean_age_days",
        "clutter_minimum_bytes",
        "duplicate_minimum_bytes",
        "ignore_hidden_files",
        "default_disposal",
    ] {
        let readers = backend_readers(field);
        eprintln!("[S08] {field}: {readers:?}");
        assert!(!readers.is_empty(), "{field}");
    }
}

#[test]
fn bug_p18_b8_every_saved_threshold_has_a_backend_reader() {
    let dead: Vec<&str> = ["large_app_bytes", "clutter_minimum_age_days"]
        .into_iter()
        .filter(|field| backend_readers(field).is_empty())
        .collect();
    assert!(dead.is_empty(), "okuyucusuz tercihler: {dead:?}");
}

// ------------------------------------------------------------- S09 · eşzamanlı yazım

#[test]
fn s09_eight_threads_with_separate_handles_lose_no_update() {
    let (_guard, home) = fake_home();
    LocalStore::for_home(&home).unwrap();
    std::thread::scope(|scope| {
        let writer = scope.spawn(|| {
            for i in 0..40u32 {
                let mut dto = recording_dto();
                dto.quick_clean_age_days = 1 + i % 5;
                prefs::save_preferences_at(&home, &dto).unwrap();
            }
        });
        let recorders: Vec<_> = (0..8u64)
            .map(|t| {
                let home = &home;
                scope.spawn(move || {
                    let store = LocalStore::for_home(home).unwrap();
                    for i in 0..25u64 {
                        store
                            .record_success_batch_with_category(
                                OperationKind::QuickClean,
                                StatsCategory::Cache,
                                &[t * 1000 + i + 1],
                            )
                            .unwrap();
                    }
                })
            })
            .collect();
        writer.join().unwrap();
        for recorder in recorders {
            recorder.join().unwrap();
        }
    });

    let ledger = LocalStore::for_home(&home).unwrap().load_statistics();
    assert!(ledger.issue.is_none(), "{:?}", ledger.issue);
    assert_eq!(ledger.value.operations, 200);
    assert_eq!(ledger.value.history.len(), 200);
    let expected: u64 = (0..8u64)
        .flat_map(|t| (0..25u64).map(move |i| t * 1000 + i + 1))
        .sum();
    assert_eq!(ledger.value.logical_bytes, expected);
    assert!(
        LocalStore::for_home(&home)
            .unwrap()
            .load_preferences()
            .issue
            .is_none()
    );
    assert_eq!(
        state_names(&home),
        vec![".state.lock", "preferences.toml", "statistics.toml"]
    );
}

#[test]
fn bug_p18_b11_lock_free_reads_never_fail_while_a_save_renames_the_file() {
    let (_guard, home) = fake_home();
    prefs::save_preferences_at(&home, &recording_dto()).unwrap();
    let stop = AtomicBool::new(false);
    let (reads, failures, sample) = std::thread::scope(|scope| {
        let writer = scope.spawn(|| {
            for i in 0..300u32 {
                let mut dto = recording_dto();
                dto.quick_clean_age_days = 1 + i % 5;
                prefs::save_preferences_at(&home, &dto).unwrap();
            }
            stop.store(true, Ordering::Relaxed);
        });
        let reader = scope.spawn(|| {
            let store = LocalStore::for_home(&home).unwrap();
            let (mut reads, mut failures, mut sample) = (0u32, 0u32, None);
            while !stop.load(Ordering::Relaxed) {
                let loaded = store.load_preferences();
                reads += 1;
                if let Some(issue) = loaded.issue {
                    failures += 1;
                    sample.get_or_insert(issue);
                }
            }
            (reads, failures, sample)
        });
        writer.join().unwrap();
        reader.join().unwrap()
    });
    eprintln!("[S09] kilitsiz okuma: {reads} okuma, {failures} başarısız, örnek: {sample:?}");
    assert_eq!(
        failures, 0,
        "geçerli iki dosya arasında {failures}/{reads} okuma varsayılana düştü: {sample:?}"
    );
}

/// Alt süreç: `s09_three_processes_…` bu test ikilisini `QA18_CHILD_HOME` ile yeniden çalıştırır.
/// Ortam değişkeni yoksa hiçbir şey yapmaz.
#[test]
fn child_writer() {
    let Some(home) = std::env::var_os("QA18_CHILD_HOME") else {
        return;
    };
    let count: u64 = std::env::var("QA18_CHILD_N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let store = LocalStore::for_home(Path::new(&home)).unwrap();
    for round in 0..count {
        if let Err(error) = store.record_success_batch_with_category(
            OperationKind::QuickClean,
            StatsCategory::Cache,
            &[1],
        ) {
            let listing = fs::read_dir(store_dir(Path::new(&home)))
                .map(|rd| {
                    rd.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            panic!(
                "pid {} tur {round}: {error:?}; dizin: {listing:?}",
                std::process::id()
            );
        }
    }
}

/// `child_writer` alt süreçlerini başlatır; her biri `per_child` kayıt yazar.
/// Dönüş: (başarılı mı, alt süreç çıktısı).
fn run_children(home: &Path, children: usize, per_child: u32) -> Vec<(bool, String)> {
    let exe = std::env::current_exe().unwrap();
    let spawned: Vec<_> = (0..children)
        .map(|_| {
            std::process::Command::new(&exe)
                .args(["child_writer", "--exact", "--test-threads=1"])
                .env("QA18_CHILD_HOME", home)
                .env("QA18_CHILD_N", per_child.to_string())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    spawned
        .into_iter()
        .map(|child| {
            let output = child.wait_with_output().unwrap();
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            (output.status.success() && text.contains("1 passed"), text)
        })
        .collect()
}

#[test]
fn s09_three_processes_share_the_ledger_through_the_flock() {
    let (_guard, home) = fake_home();
    // Kilit dosyası önceden var (ilk yazım yapılmış): yarış yalnız flock'a kalır.
    LocalStore::for_home(&home)
        .unwrap()
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Cache, &[1])
        .unwrap();

    for (ok, text) in run_children(&home, 3, 30) {
        assert!(ok, "alt süreç başarısız: {text}");
    }

    let ledger = LocalStore::for_home(&home).unwrap().load_statistics();
    assert!(ledger.issue.is_none(), "{:?}", ledger.issue);
    assert_eq!(
        ledger.value.operations, 91,
        "süreçler arası güncelleme kaybı"
    );
    assert_eq!(ledger.value.history.len(), 91);
    assert_eq!(state_names(&home), vec![".state.lock", "statistics.toml"]);
}

#[test]
fn bug_p18_b12_first_ever_concurrent_lock_creation_does_not_fail() {
    let mut failures = Vec::new();
    for round in 0..8 {
        let (_guard, home) = fake_home();
        LocalStore::for_home(&home).unwrap(); // klasörler var, .state.lock henüz yok
        for (ok, text) in run_children(&home, 3, 5) {
            if !ok {
                failures.push(format!(
                    "tur {round}: {}",
                    text.lines().find(|l| l.contains("pid")).unwrap_or("?")
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} alt süreç düştü: {:?}",
        failures.len(),
        &failures[..failures.len().min(3)]
    );
}

#[test]
fn s09_symlinked_state_entries_are_refused_and_their_targets_stay_untouched() {
    let (_guard, home) = fake_home();
    let outside = home.join("outside");
    fs::create_dir(&outside).unwrap();
    let secret = outside.join("secret.toml");
    fs::write(&secret, "reduce_motion = true\n").unwrap();
    LocalStore::for_home(&home).unwrap();

    // Mutlak hedefli dosya bağlantısı: ev içinde bile reddedilir.
    symlink(&secret, store_dir(&home).join("preferences.toml")).unwrap();
    assert!(
        LocalStore::for_home(&home)
            .unwrap()
            .load_preferences()
            .issue
            .is_some()
    );
    assert!(prefs::save_preferences_at(&home, &custom_dto()).is_err());
    assert_eq!(
        fs::read_to_string(&secret).unwrap(),
        "reduce_motion = true\n"
    );

    // Asılı (hedefsiz) bağlantı istatistik dosyası yerine.
    symlink(
        outside.join("yok.toml"),
        store_dir(&home).join("statistics.toml"),
    )
    .unwrap();
    let store = LocalStore::for_home(&home).unwrap();
    assert!(store.load_statistics().issue.is_some());
    // Ayarlar dosyası da bağlantı olduğundan (issue) kayıt yazılmaz ve temizlik raporuna
    // girecek Türkçe bir hata döner (P18-B5).
    let skipped = store
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Cache, &[1])
        .unwrap_err();
    assert!(
        skipped.to_string().contains("preferences.toml"),
        "{skipped}"
    );
    // Ayarlar sağlam olsaydı istatistik bağlantısı yüzünden kayıt reddedilirdi.
    fs::remove_file(store_dir(&home).join("preferences.toml")).unwrap();
    assert!(
        store
            .record_success_batch_with_category(
                OperationKind::QuickClean,
                StatsCategory::Cache,
                &[1]
            )
            .is_err()
    );
    assert!(
        !outside.join("yok.toml").exists(),
        "bağlantı hedefi oluşturulmamalı"
    );
}

#[test]
fn s09_symlinked_store_directories_are_refused() {
    for link_name in [
        "Library",
        "Library/Application Support",
        "Library/Application Support/MacCare",
    ] {
        let (_guard, home) = fake_home();
        let sandbox = home.join("outside");
        fs::create_dir_all(&sandbox).unwrap();
        let link = home.join(link_name);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        symlink(&sandbox, &link).unwrap();

        assert!(LocalStore::for_home(&home).is_err(), "{link_name}");
        assert!(
            prefs::save_preferences_at(&home, &custom_dto()).is_err(),
            "{link_name}"
        );
        assert!(prefs::get_preferences_at(&home).is_err(), "{link_name}");
        assert!(quick::get_statistics_at(&home).is_err(), "{link_name}");
        assert_eq!(
            fs::read_dir(&sandbox).unwrap().count(),
            0,
            "{link_name}: bağlantı hedefine hiçbir şey yazılmamalı"
        );
    }
}

// ----------------------------------------------------------------- S10 · depo konumu

#[test]
fn s10_relative_dotdot_missing_and_symlinked_homes_are_refused() {
    assert!(LocalStore::for_home(Path::new("relative/home")).is_err());
    assert!(prefs::get_preferences_at(Path::new("")).is_err());

    let (_guard, home) = fake_home();
    assert!(LocalStore::for_home(&home.join("yok")).is_err());
    fs::create_dir(home.join("a")).unwrap();
    assert!(
        LocalStore::for_home(&home.join("a/..")).is_err(),
        "`..` bileşeni reddedilmeli"
    );

    let real = home.join("real-home");
    fs::create_dir(&real).unwrap();
    symlink(&real, home.join("link-home")).unwrap();
    let error = LocalStore::for_home(&home.join("link-home")).unwrap_err();
    eprintln!("[S10] sembolik HOME hatası: {error}");
    assert!(!real.join("Library").exists());
}

#[test]
fn s10_nothing_is_written_outside_the_store_directory() {
    let sandbox = tempfile::tempdir().unwrap();
    let root = sandbox.path().canonicalize().unwrap();
    let home = root.join("home");
    fs::create_dir(&home).unwrap();
    fs::create_dir(root.join("komsu")).unwrap();
    fs::write(root.join("komsu/dokunma.txt"), "x").unwrap();

    prefs::save_preferences_at(&home, &recording_dto()).unwrap();
    let store = LocalStore::for_home(&home).unwrap();
    store
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Cache, &[1])
        .unwrap();
    prefs::get_preferences_at(&home).unwrap();
    quick::get_statistics_at(&home).unwrap();

    let mut seen = Vec::new();
    fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            out.push(
                path.strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
            );
            if path.is_dir() {
                walk(base, &path, out);
            }
        }
    }
    walk(&root, &root, &mut seen);
    seen.sort();
    assert_eq!(
        seen,
        vec![
            "home",
            "home/Library",
            "home/Library/Application Support",
            "home/Library/Application Support/MacCare",
            "home/Library/Application Support/MacCare/.state.lock",
            "home/Library/Application Support/MacCare/preferences.toml",
            "home/Library/Application Support/MacCare/statistics.toml",
            "komsu",
            "komsu/dokunma.txt",
        ]
    );
}

#[test]
fn s10_read_only_store_reads_work_writes_fail_and_data_survives() {
    if is_root() {
        return;
    }
    let (_guard, home) = fake_home();
    prefs::save_preferences_at(&home, &recording_dto()).unwrap();
    LocalStore::for_home(&home)
        .unwrap()
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Cache, &[5])
        .unwrap();

    let _ro = Restore::lock(&store_dir(&home), 0o500);
    assert_eq!(default_dto(&home).quick_clean_age_days, 12, "okuma çalışır");
    assert_eq!(quick::get_statistics_at(&home).unwrap().task_count, 1);
    let save = prefs::save_preferences_at(&home, &default_dto(&home)).unwrap_err();
    eprintln!("[S10] salt okunur dizinde kayıt hatası: {save}");
    let mut issues = Vec::new();
    tauri_commands::record_stats_or_issue(
        &home,
        OperationKind::QuickClean,
        StatsCategory::Cache,
        DisposalMode::Trash,
        &[9],
        &mut issues,
    );
    eprintln!("[S10] salt okunur dizinde temizlik raporu notu: {issues:?}");
    assert_eq!(issues.len(), 1);
    assert_eq!(quick::get_statistics_at(&home).unwrap().task_count, 1);
}

#[test]
fn s10_unwritable_parents_make_every_command_fail_with_an_error_not_defaults() {
    if is_root() {
        return;
    }
    let (_guard, home) = fake_home();
    fs::create_dir_all(home.join("Library/Application Support")).unwrap();
    let _ro = Restore::lock(&home.join("Library/Application Support"), 0o500);

    let get = prefs::get_preferences_at(&home).unwrap_err().to_string();
    let stats = quick::get_statistics_at(&home).unwrap_err().to_string();
    let save = prefs::save_preferences_at(&home, &custom_dto())
        .unwrap_err()
        .to_string();
    eprintln!("[S10] get_preferences: {get} | get_statistics: {stats} | save: {save}");
    assert!(stats.starts_with("İstatistik deposu açılamadı"));
    // Gözlem: işletim sistemi hata metni (İngilizce) olduğu gibi gelir.
    assert!(get.contains("os error"), "{get}");
}

#[test]
fn s10_file_and_directory_modes_are_observed_and_never_world_writable() {
    let (_guard, home) = fake_home();
    prefs::save_preferences_at(&home, &recording_dto()).unwrap();
    LocalStore::for_home(&home)
        .unwrap()
        .record_success_batch_with_category(OperationKind::QuickClean, StatsCategory::Cache, &[5])
        .unwrap();

    let mut report = Vec::new();
    for rel in [
        "Library",
        "Library/Application Support",
        "Library/Application Support/MacCare",
        "Library/Application Support/MacCare/preferences.toml",
        "Library/Application Support/MacCare/statistics.toml",
        "Library/Application Support/MacCare/.state.lock",
    ] {
        let mode = fs::metadata(home.join(rel)).unwrap().permissions().mode() & 0o7777;
        report.push(format!("{rel}: {mode:o}"));
        assert_eq!(mode & 0o002, 0, "{rel} dünyaya yazılabilir");
        if home.join(rel).is_file() {
            assert_eq!(mode & 0o111, 0, "{rel} çalıştırılabilir");
        }
    }
    eprintln!("[S10] modlar (umask'a bağlı): {report:?}");
}
