//! E2E eşzamanlılık / tekilleme testleri (Tauri komut katmanı `*_at` dikişi).
//!
//! Kapsam:
//! - **Yarışlar:** `std::thread` ile eşzamanlı `scan_duplicates_at` /
//!   `clean_duplicates_at` çağrıları; global `STATES` Mutex'i ve `next_state_id`
//!   atomik sayacı çekişme altında doğru kalıyor mu?
//! - **Replay:** tüketilmiş `stateId` ile ikinci temizlik temiz bir `NotFound`
//!   hatası dönmeli (`take_state` sözleşmesi) ve istatistiğe ÇİFT yazım olmamalı.
//! - **Idempotency:** tekrarlı `save_preferences` aynı durumu korumalı;
//!   istatistik kaydı başarısızlıkta çiftlenmemeli.
//! - **Stress:** geçici dizinde yüzlerce küçük dosyayla, süre sınırı olan
//!   tarama/temizlik döngüleri.
//! - **Bounded-Retry:** `src/` altındaki döngü denetimi ayrı bir rapor kalemi
//!   olarak yürütüldü (tek üretim retry döngüsü `cleanup.rs` `0..128` sınırlı).
//!
//! Güvenlik (AGENTS.md): tüm testler `tempfile` geçici dizinleri ve geçici home
//! altındaki sahte `.Trash` dizini ile çalışır; gerçek kullanıcı dosyalarına,
//! önbelleklere veya başlangıç öğelerine asla dokunulmaz. Kalıcı silme yoktur;
//! her şey özel `renameatx_np(RENAME_EXCL)` ile geçici `.Trash` altına taşınır.
//!
//! Not — kilit zehirlenmesi (poison): `STATES` kilidi yalnızca HashMap
//! insert/remove üzerinde tutulur (`src/tauri_commands/folders.rs:97-119`) ve
//! `STATISTICS_LOCK` altında kullanıcı kodu çalışmaz, hatalar `io::Error`'a
//! eşlenir (`src/persistence.rs:305-328`); poison harici olarak enjekte
//! edilemez. Bu dosyadaki yarış testleri ağır çekişme altında kilitlenme veya
//! panik olmadığını gözlemler; poison yolunun kendisi
//! `src/persistence.rs:309`'da temiz hataya eşlenir.

#[allow(dead_code)]
#[path = "../src/cleanup.rs"]
mod cleanup;
#[allow(dead_code)]
#[path = "../src/eraser.rs"]
mod eraser;
#[allow(dead_code)]
#[path = "../src/helper_protocol.rs"]
mod helper_protocol;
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
#[path = "../src/tauri_commands/mod.rs"]
mod tauri_commands;
#[allow(dead_code)]
#[path = "../src/theme.rs"]
mod theme;

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use tauri_commands::{folders as folders_cmd, prefs as prefs_cmd};

/// `STATES` haritası en fazla 8 canlı tarama durumu tutar ve fazlasında en
/// eskisini düşürür (`folders.rs` `store_state`). Test binary'i içindeki
/// paralel testler birbirinin durumlarını düşürmesin diye, canlı `stateId`
/// tutan tüm testler bu serdeyle girer (test başına iç eşzamanlılık korunur).
static SCAN_STATE_SERIALIZER: Mutex<()> = Mutex::new(());

/// Test guard'ı: tek bir testin panigi sonraki testleri `PoisonError` ile
/// maskilemesin diye zehirlenmede kilit yine edilir.
fn state_serializer() -> std::sync::MutexGuard<'static, ()> {
    match SCAN_STATE_SERIALIZER.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn canonical(guard: &tempfile::TempDir) -> PathBuf {
    guard.path().canonicalize().unwrap()
}

fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, bytes).unwrap();
}

fn make_trash(home: &Path) {
    fs::create_dir_all(home.join(".Trash")).unwrap();
}

fn downloads(home: &Path) -> PathBuf {
    home.join("Downloads")
}

fn store_dir(home: &Path) -> PathBuf {
    home.join("Library/Application Support/MacCare")
}

/// Tarama eşiğini 1 bayta indirir; küçük dosyalarla stress/yarış testleri
/// gerçekçi kalır (varsayılan 1 MiB eşiği yüzlerce küçük dosyayı eler).
fn prefer_minimum_duplicate_bytes(home: &Path, minimum: u64) {
    let mut prefs = prefs_cmd::get_preferences_at(home).unwrap();
    prefs.duplicate_minimum_bytes = minimum;
    prefs_cmd::save_preferences_at(home, &prefs).unwrap();
}

fn load_stats(home: &Path) -> persistence::Statistics {
    persistence::LocalStore::for_home(home)
        .unwrap()
        .load_statistics()
        .value
}

/// `leaf` ile biten dosyanın grup içi indeksini bulur (grup dosyaları
/// göreli yola göre sıralıdır; isimden bulmak sıralamaya bağlı kalmayı önler).
fn keeper_index(scan: &folders_cmd::DuplicateScanDto, group: usize, leaf: &str) -> usize {
    scan.groups[group]
        .files
        .iter()
        .position(|file| file.path.ends_with(leaf))
        .unwrap_or_else(|| panic!("{leaf} grup içinde bulunamadı"))
}

/// Grubun tamamı için "keeper kalsın, diğerleri kalsın" seçimi üretir.
fn select_all_but_keeper(
    scan: &folders_cmd::DuplicateScanDto,
    group: usize,
    keep_leaf: &str,
) -> folders_cmd::DuplicateCleanSelection {
    let keep = keeper_index(scan, group, keep_leaf);
    let len = scan.groups[group].files.len();
    folders_cmd::DuplicateCleanSelection {
        group_index: group,
        keep_index: keep,
        remove_indexes: (0..len).filter(|index| *index != keep).collect(),
    }
}

/// Aynı boyutlu ama çift başına farklı içerikli bir yinelenen çifti yazar
/// (aynı dolgu kullanılırsa ayrı çiftler tek büyük grupta birleşirdi).
fn seed_pair(home: &Path, keep_leaf: &str, drop_leaf: &str, size: usize, fill: u8) {
    let dir = downloads(home);
    fs::create_dir_all(&dir).unwrap();
    write(&dir.join(keep_leaf), &vec![fill; size]);
    write(&dir.join(drop_leaf), &vec![fill; size]);
}

// ---------------------------------------------------------------------------
// (a) Yarışlar
// ---------------------------------------------------------------------------

/// 8 iş parçacığı aynı klasörü eşzamanlı tarar: gruplar tutarlı, `stateId`'ler
/// benzersiz olmalı (`next_state_id` atomik sayacı, `STATES` Mutex çekişmesi).
#[test]
fn concurrent_scans_of_same_folder_are_consistent_and_ids_unique() {
    let _state = state_serializer();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    prefer_minimum_duplicate_bytes(&home, 1);
    seed_pair(&home, "a-keep.txt", "a-drop.txt", 64, b'a');
    seed_pair(&home, "b-keep.txt", "b-drop.txt", 64, b'b');
    let folder = downloads(&home);

    let started = Instant::now();
    let results = (0..8)
        .map(|_| {
            let home = home.clone();
            let folder = folder.clone();
            thread::spawn(move || folders_cmd::scan_duplicates_at(&home, &folder).unwrap())
        })
        .map(|handle| handle.join().expect("tarama iş parçacığı paniklememeli"))
        .collect::<Vec<_>>();

    let reference = results[0]
        .groups
        .iter()
        .map(|group| {
            group
                .files
                .iter()
                .map(|file| file.path.clone())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let ids = results
        .iter()
        .map(|scan| scan.state_id)
        .collect::<HashSet<_>>();
    assert_eq!(ids.len(), 8, "her tarama benzersiz stateId dönmeli");
    for scan in &results {
        assert_eq!(scan.groups.len(), 2);
        assert!(scan.issues.is_empty(), "issues: {:?}", scan.issues);
        let paths = scan
            .groups
            .iter()
            .map(|group| {
                group
                    .files
                    .iter()
                    .map(|file| file.path.clone())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        assert_eq!(paths, reference, "eşzamanlı taramalar aynı sonucu vermeli");
        assert!(scan.groups.iter().all(|group| group.files.len() == 2));
    }
    assert!(
        started.elapsed() < Duration::from_secs(60),
        "yarış testi süre sınırını aştı: {:?}",
        started.elapsed()
    );
}

/// 8 iş parçacığı, her biri KENDİ geçici home'unda tarama → temizlik yapar:
/// durumlar karışmamalı, tüm temizlikler tam olarak bir kopya taşımalı.
#[test]
fn concurrent_scan_clean_pairs_on_private_homes_all_succeed() {
    let _state = state_serializer();
    const THREADS: usize = 8; // STATES sınırı 8; bu yüzden daha fazlası güvenilir olmaz.
    // Guard'lar test sonuna kadar canlı kalır (drop'ta geçici dizin temizlenir).
    let mut guards = Vec::new();
    let mut homes = Vec::new();
    for _ in 0..THREADS {
        let guard = tempfile::tempdir().unwrap();
        let home = canonical(&guard);
        prefer_minimum_duplicate_bytes(&home, 1);
        seed_pair(&home, "keep.txt", "drop.txt", 64, 7);
        make_trash(&home);
        homes.push(home);
        guards.push(guard);
    }

    let started = Instant::now();
    let outcomes = homes
        .iter()
        .cloned()
        .map(|home| {
            thread::spawn(move || {
                let folder = downloads(&home);
                let scan = folders_cmd::scan_duplicates_at(&home, &folder).unwrap();
                assert_eq!(scan.groups.len(), 1);
                let selection = select_all_but_keeper(&scan, 0, "keep.txt");
                let report =
                    folders_cmd::clean_duplicates_at(&home, &folder, scan.state_id, &[selection])
                        .expect("kendi stateId'si ile temizlik başarılı olmalı");
                (home, report)
            })
        })
        .map(|handle| handle.join().expect("iş parçacığı paniklememeli"))
        .collect::<Vec<_>>();

    for (home, report) in outcomes {
        assert_eq!(report.moved_count, 1, "home={}", home.display());
        assert_eq!(report.freed_bytes, 64);
        assert!(report.issues.is_empty(), "issues: {:?}", report.issues);
        assert!(downloads(&home).join("keep.txt").exists());
        assert!(!downloads(&home).join("drop.txt").exists());
        let stats = load_stats(&home);
        assert_eq!(stats.operations, 1, "home={}", home.display());
        assert_eq!(stats.logical_bytes, 64);
    }
    assert!(
        started.elapsed() < Duration::from_secs(60),
        "yarış testi süre sınırını aştı: {:?}",
        started.elapsed()
    );
}

/// AYNI `stateId` ile eşzamanlı 4 temizlik: `take_state` atomik olduğu için
/// tam olarak BİRİ kazanmalı, diğerleri temiz `NotFound` almalı ve istatistiğe
/// yalnızca kazananın boyutu yazılmalı (çift yazım yok).
#[test]
fn concurrent_cleans_with_same_state_id_exactly_one_wins() {
    let _state = state_serializer();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    prefer_minimum_duplicate_bytes(&home, 1);
    seed_pair(&home, "keep.txt", "drop.txt", 64, 7);
    make_trash(&home);
    let folder = downloads(&home);
    let scan = folders_cmd::scan_duplicates_at(&home, &folder).unwrap();
    let selection = Arc::new(select_all_but_keeper(&scan, 0, "keep.txt"));

    let outcomes = (0..4)
        .map(|_| {
            let home = home.clone();
            let folder = folder.clone();
            let selection = Arc::clone(&selection);
            thread::spawn(move || {
                folders_cmd::clean_duplicates_at(
                    &home,
                    &folder,
                    scan.state_id,
                    &[(*selection).clone()],
                )
            })
        })
        .map(|handle| handle.join().expect("temizlik iş parçacığı paniklememeli"))
        .collect::<Vec<_>>();

    let winners = outcomes.iter().filter(|result| result.is_ok()).count();
    assert_eq!(
        winners, 1,
        "aynı stateId ile yalnızca bir temizlik kazanmalı"
    );
    for result in outcomes.iter().filter(|result| result.is_err()) {
        let error = result.as_ref().unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
        assert!(
            error.to_string().contains("Tarama durumu bulunamadı"),
            "hata: {error}"
        );
    }
    let report = outcomes.into_iter().find(Result::is_ok).unwrap().unwrap();
    assert_eq!(report.moved_count, 1);
    assert!(downloads(&home).join("keep.txt").exists());
    assert!(!downloads(&home).join("drop.txt").exists());
    let stats = load_stats(&home);
    assert_eq!(stats.operations, 1, "istatistiğe çift yazım olmamalı");
    assert_eq!(stats.logical_bytes, 64);
}

// ---------------------------------------------------------------------------
// (b) Replay — take_state sözleşmesi
// ---------------------------------------------------------------------------

/// Tüketilmiş `stateId` ile İKİNCİ (ve üçüncü) temizlik temiz `NotFound`
/// dönmeli; istatistik yalnızca ilk başarılı temizliği bir kez kaydetmeli.
#[test]
fn replayed_clean_with_consumed_state_id_fails_cleanly_without_double_stats() {
    let _state = state_serializer();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    prefer_minimum_duplicate_bytes(&home, 1);
    seed_pair(&home, "keep.txt", "drop.txt", 64, 7);
    make_trash(&home);
    let folder = downloads(&home);

    let scan = folders_cmd::scan_duplicates_at(&home, &folder).unwrap();
    let selection = select_all_but_keeper(&scan, 0, "keep.txt");
    let first = folders_cmd::clean_duplicates_at(
        &home,
        &folder,
        scan.state_id,
        std::slice::from_ref(&selection),
    )
    .expect("ilk temizlik başarılı olmalı");
    assert_eq!(first.moved_count, 1);
    assert_eq!(first.freed_bytes, 64);

    for attempt in 2..=3 {
        let replay = folders_cmd::clean_duplicates_at(
            &home,
            &folder,
            scan.state_id,
            std::slice::from_ref(&selection),
        );
        let error = replay.expect_err(&format!("{attempt}. tekrar temiz hata dönmeli"));
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
        assert!(
            error.to_string().contains("Tarama durumu bulunamadı"),
            "hata: {error}"
        );
    }

    // Çöp Sepeti'nde tam olarak 1 taşınan öğe; kaynakta keeper duruyor.
    assert!(downloads(&home).join("keep.txt").exists());
    assert!(!downloads(&home).join("drop.txt").exists());
    assert_eq!(fs::read_dir(home.join(".Trash")).unwrap().count(), 1);

    let stats = load_stats(&home);
    assert_eq!(stats.operations, 1, "replay istatistiği çiftlememeli");
    assert_eq!(stats.logical_bytes, 64);
    assert_eq!(stats.history.len(), 1);
}

// ---------------------------------------------------------------------------
// (c) Idempotency
// ---------------------------------------------------------------------------

/// Tekrarlı ve eşzamanlı `save_preferences` aynı durumu korumalı; geçersiz
/// eşik hâlâ reddedilmeli; dosya içeriği ikinci kayıtta bit-bit aynı kalmalı.
#[test]
fn save_preferences_repeated_and_concurrent_calls_stay_idempotent() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let mut prefs = prefs_cmd::get_preferences_at(&home).unwrap();
    prefs.duplicate_minimum_bytes = 1;
    prefs.protected_cookie_domains = vec!["ornek.com".to_string()];
    prefs_cmd::save_preferences_at(&home, &prefs).unwrap();
    let first_bytes = fs::read(store_dir(&home).join("preferences.toml")).unwrap();

    for _ in 0..3 {
        prefs_cmd::save_preferences_at(&home, &prefs).unwrap();
    }
    let again = prefs_cmd::get_preferences_at(&home).unwrap();
    assert_eq!(again.duplicate_minimum_bytes, 1);
    assert_eq!(
        again.protected_cookie_domains,
        vec!["ornek.com".to_string()]
    );
    let repeated_bytes = fs::read(store_dir(&home).join("preferences.toml")).unwrap();
    assert_eq!(
        first_bytes, repeated_bytes,
        "aynı tercihlerin tekrar kaydı dosyayı değiştirmemeli"
    );

    // Geçersiz eşik kaydedilmemeli (sınır dışı → InvalidInput).
    let mut invalid = prefs.clone();
    invalid.duplicate_minimum_bytes = 1024 * 1024 * 1024 + 1;
    let error = prefs_cmd::save_preferences_at(&home, &invalid).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    assert_eq!(
        prefs_cmd::get_preferences_at(&home)
            .unwrap()
            .duplicate_minimum_bytes,
        1,
        "başarısız kayıt önceki durumu bozmamalı"
    );

    // Aynı değeri eşzamanlı kaydeden 4 iş parçacığı: son durum tam olarak
    // o değer olmalı (atomik yazma; yırtık/karışık durum yok).
    let started = Instant::now();
    let handles = (0..4)
        .map(|_| {
            let home = home.clone();
            let prefs = prefs.clone();
            thread::spawn(move || {
                for _ in 0..5 {
                    prefs_cmd::save_preferences_at(&home, &prefs).unwrap();
                }
            })
        })
        .collect::<Vec<_>>();
    for handle in handles {
        handle
            .join()
            .expect("tercih kaydı iş parçacığı paniklememeli");
    }
    assert_eq!(
        prefs_cmd::get_preferences_at(&home)
            .unwrap()
            .duplicate_minimum_bytes,
        1
    );
    assert!(
        started.elapsed() < Duration::from_secs(60),
        "tercih yarışması süre sınırını aştı"
    );
}

/// İstatistik kaydı başarısız olduğunda (bozuk statistics.toml) temizlik
/// raporu YİNE başarılı dönmeli, dosya bit-bit değişmeden kalmalı ve hiçbir
//  kısmi/çift yazım oluşmamalı.
#[test]
fn failed_statistics_recording_leaves_file_untouched_and_clean_succeeds() {
    let _state = state_serializer();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    prefer_minimum_duplicate_bytes(&home, 1);
    seed_pair(&home, "keep.txt", "drop.txt", 64, 7);
    make_trash(&home);

    // İstatistik deposunu bilerek boz: kayıt yolu InvalidData ile reddetmeli.
    let garbage = b"bu gecerli bir toml degil {{{".to_vec();
    write(&store_dir(&home).join("statistics.toml"), &garbage);

    let folder = downloads(&home);
    let scan = folders_cmd::scan_duplicates_at(&home, &folder).unwrap();
    let selection = select_all_but_keeper(&scan, 0, "keep.txt");
    let report = folders_cmd::clean_duplicates_at(&home, &folder, scan.state_id, &[selection])
        .expect("istatistik hatası temizliği başarısız yapmamalı");
    assert_eq!(report.moved_count, 1);
    // Kayıt hatası artık yutulmuyor: issues içinde görünür kalmalı.
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("İstatistik kaydı yapılamadı")),
        "kayıt hatası notes içinde görünmeli (dosya hatası değildir): {:?} / {:?}",
        report.notes,
        report.issues
    );
    assert!(
        report
            .issues
            .iter()
            .all(|issue| !issue.contains("İstatistik kaydı yapılamadı")),
        "kayıt hatası dosya sorunu olarak sayılmamalı: {:?}",
        report.issues
    );

    // Dosya bit-bit aynı kalmalı: kısmi yazma veya çiftleme yok.
    let after = fs::read(store_dir(&home).join("statistics.toml")).unwrap();
    assert_eq!(after, garbage, "bozuk istatistik dosyasına dokunulmamalı");
    let stats = load_stats(&home);
    assert_eq!(
        stats.operations, 0,
        "başarısız kayıt istatistiği çiftlememeli"
    );
    assert_eq!(stats.logical_bytes, 0);
    // Taşıma sözleşmesi yerine getirildi: kaynak yok, Çöp Sepeti'nde 1 öğe.
    assert!(downloads(&home).join("keep.txt").exists());
    assert!(!downloads(&home).join("drop.txt").exists());
    assert_eq!(fs::read_dir(home.join(".Trash")).unwrap().count(), 1);
}

/// Kısmi taşıma başarısızlığı (tarama ile temizlik arasında dosya kaybolursa):
/// yalnızca TAŞINAN dosyalar istatistiğe yazılmalı; freed_bytes ve issues
/// tutarlı olmalı.
#[test]
fn partial_move_failure_records_only_moved_files_in_stats() {
    let _state = state_serializer();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    prefer_minimum_duplicate_bytes(&home, 1);
    let dir = downloads(&home);
    fs::create_dir_all(&dir).unwrap();
    write(&dir.join("keep.txt"), &[5_u8; 64]);
    write(&dir.join("drop1.txt"), &[5_u8; 64]);
    write(&dir.join("drop2.txt"), &[5_u8; 64]);
    make_trash(&home);

    let folder = downloads(&home);
    let scan = folders_cmd::scan_duplicates_at(&home, &folder).unwrap();
    assert_eq!(scan.groups.len(), 1);
    assert_eq!(scan.groups[0].files.len(), 3);

    // Taramadan sonra, temizlikten önce bir kopyayı dışarıdan kaldır.
    fs::remove_file(dir.join("drop2.txt")).unwrap();

    let selection = select_all_but_keeper(&scan, 0, "keep.txt");
    let report = folders_cmd::clean_duplicates_at(&home, &folder, scan.state_id, &[selection])
        .expect("kısmi hata planı tümünü düşürmemeli");
    assert_eq!(report.moved_count, 1, "rapor: {report:?}");
    assert_eq!(report.freed_bytes, 64, "rapor: {report:?}");
    assert_eq!(report.issues.len(), 1, "rapor: {report:?}");
    assert!(
        report.issues[0].contains("drop2.txt"),
        "issues: {:?}",
        report.issues
    );

    assert!(dir.join("keep.txt").exists());
    assert!(!dir.join("drop1.txt").exists());
    let stats = load_stats(&home);
    assert_eq!(stats.operations, 1, "yalnızca taşınan dosya yazılmalı");
    assert_eq!(stats.logical_bytes, 64);
    assert_eq!(stats.history.len(), 1);
}

// ---------------------------------------------------------------------------
// (d) Stress — yüzlerce küçük dosya, süre sınırlı döngü
// ---------------------------------------------------------------------------

/// 3 tur × 100 grup × 3 kopya = 900 küçük dosya: her tur tarama → tam seçim →
/// temizlik; grup sayısı, taşınan sayısı, kazanılan alan, Çöp Sepeti ve kümülatif
/// istatistik tutarlı kalmalı. Süre sınırı: 120 saniye (nominal çalışma ≈ saniye
/// mertebesinde).
#[test]
fn stress_scan_clean_cycles_over_hundreds_of_small_files() {
    let _state = state_serializer();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    prefer_minimum_duplicate_bytes(&home, 1);
    make_trash(&home);
    let dir = downloads(&home);
    fs::create_dir_all(&dir).unwrap();

    const ROUNDS: usize = 3;
    const GROUPS: usize = 100;
    const SIZE: usize = 64;
    let started = Instant::now();
    let mut previous_state_id = 0_u64;

    for round in 0..ROUNDS {
        for group in 0..GROUPS {
            let label = format!("stress-r{round:02}-g{group:03}");
            let mut content = label.as_bytes().to_vec();
            content.resize(SIZE, b'x');
            for leaf in ["keep.txt", "drop1.txt", "drop2.txt"] {
                write(&dir.join(format!("{label}-{leaf}")), &content);
            }
        }

        let scan = folders_cmd::scan_duplicates_at(&home, &dir).unwrap();
        assert!(
            scan.state_id > previous_state_id,
            "stateId monotonik artmalı"
        );
        previous_state_id = scan.state_id;
        assert_eq!(scan.groups.len(), GROUPS, "tur {round}: grup sayısı");
        assert!(
            scan.issues.is_empty(),
            "tur {round} issues: {:?}",
            scan.issues
        );

        let selection = (0..scan.groups.len())
            .map(|group| select_all_but_keeper(&scan, group, "keep.txt"))
            .collect::<Vec<_>>();
        let report =
            folders_cmd::clean_duplicates_at(&home, &dir, scan.state_id, &selection).unwrap();
        let moved_per_round = GROUPS * 2;
        assert_eq!(report.moved_count, moved_per_round, "tur {round}: rapor");
        assert_eq!(report.freed_bytes, (moved_per_round * SIZE) as u64);
        assert!(
            report.issues.is_empty(),
            "tur {round} rapor issues: {:?}",
            report.issues
        );

        for group in 0..GROUPS {
            let label = format!("stress-r{round:02}-g{group:03}");
            assert!(dir.join(format!("{label}-keep.txt")).exists());
            assert!(!dir.join(format!("{label}-drop1.txt")).exists());
            assert!(!dir.join(format!("{label}-drop2.txt")).exists());
        }
        let stats = load_stats(&home);
        assert_eq!(
            stats.operations,
            (round + 1) as u64,
            "tur {round}: kümülatif istatistik (tur başına tek temizlik işlemi)"
        );
        assert_eq!(
            stats.logical_bytes,
            ((round + 1) * moved_per_round * SIZE) as u64
        );
    }

    let trash_count = fs::read_dir(home.join(".Trash")).unwrap().count();
    assert_eq!(
        trash_count,
        ROUNDS * GROUPS * 2,
        "Çöp Sepeti taşınanları saymalı"
    );
    assert!(
        started.elapsed() < Duration::from_secs(120),
        "stress testi süre sınırını aştı: {:?}",
        started.elapsed()
    );
}

// ---------------------------------------------------------------------------
// Belgelenmiş sınır: STATES haritası 8 canlı durumla sınırlı
// ---------------------------------------------------------------------------

/// `store_state` haritası 8'i aşınca en eski `stateId`'yi düşürür
/// (`folders.rs`, "Keep the map bounded" yorumu). 9. taramadan sonra 1.
/// taramanın durumu geçerli olmamalı (temiz `NotFound`), 9. hâlâ geçerli
/// olmalı. Bu, kasıtlı belgelenmiş bir sınırdır (bellek sızıntısı önlemi).
#[test]
fn state_map_bound_evicts_oldest_state_after_eight_live_scans() {
    let _state = state_serializer();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    prefer_minimum_duplicate_bytes(&home, 1);
    seed_pair(&home, "keep.txt", "drop.txt", 64, 7);
    make_trash(&home);
    let folder = downloads(&home);

    let mut states = Vec::new();
    let mut last_scan = None;
    for _ in 0..9 {
        let scan = folders_cmd::scan_duplicates_at(&home, &folder).unwrap();
        states.push(scan.state_id);
        last_scan = Some(scan);
    }

    let selection = select_all_but_keeper(&last_scan.unwrap(), 0, "keep.txt");
    let evicted = folders_cmd::clean_duplicates_at(
        &home,
        &folder,
        states[0],
        std::slice::from_ref(&selection),
    )
    .expect_err("en eski durum 9 tarama sonra düşürülmüş olmalı");
    assert_eq!(evicted.kind(), std::io::ErrorKind::NotFound);

    let live = folders_cmd::clean_duplicates_at(&home, &folder, states[8], &[selection])
        .expect("en yeni durum hâlâ geçerli olmalı");
    assert_eq!(live.moved_count, 1);
    assert!(downloads(&home).join("keep.txt").exists());
    assert!(!downloads(&home).join("drop.txt").exists());
    let stats = load_stats(&home);
    assert_eq!(stats.operations, 1);
}

// ---------------------------------------------------------------------------
// BULGU-1: keep_index bounds denetimi yok → panik
// ---------------------------------------------------------------------------

/// BULGU-1 (high, DÜZELTİLDİ): `clean_duplicates_at` daha önce `keep_index`'i
/// doğrulamadığı için `group.files[chosen.keep_index]` index-out-of-bounds
/// panikletiyordu. Sınır denetimi eklendi; artık sınırların hemen dışındaki
/// keep_index tanımlı `InvalidInput` hatası döndürüyor ve hiçbir dosya
/// taşınmıyor.
#[test]
fn keeper_index_out_of_bounds_returns_clean_error() {
    let _state = state_serializer();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    prefer_minimum_duplicate_bytes(&home, 1);
    seed_pair(&home, "keep.txt", "drop.txt", 64, 7);
    make_trash(&home);
    let folder = downloads(&home);

    let scan = folders_cmd::scan_duplicates_at(&home, &folder).unwrap();
    let len = scan.groups[0].files.len();
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let selection = [folders_cmd::DuplicateCleanSelection {
            group_index: 0,
            keep_index: len, // sınırların hemen dışı
            remove_indexes: Vec::new(),
        }];
        folders_cmd::clean_duplicates_at(&home, &folder, scan.state_id, &selection)
    }))
    .expect("komut paniklememeli: sınır dışı keep_index tanımlı hata döndürmeli");
    assert!(outcome.is_err(), "sınır dışı keep_index Err döndürmeli");
}
