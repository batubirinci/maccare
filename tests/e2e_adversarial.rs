//! Adversarial (saldırı) sınırları + break-dependencies e2e testleri.
//!
//! Kapsam (GÖREV maddeleri):
//! (a) sembolik bağ enjeksiyonu — tarama kökü/kapsamındaki symlink'lerle kök
//!     dışına kaçma denemeleri tarayıcı tarafından budanmalı/reddedilmeli;
//! (b) yol çaprazması — `../` ve mutlak yol içeren folder/category girdileri;
//! (c) .app paket geçişi — yalnız salt-okunur boyut kestirimine izin var,
//!     paket içi dosyalar silme akışına giremez, destek dosyaları dokunulmaz;
//! (d) aygıt sınırı — başka aygıt kökü yalnız analiz; taşıma arka ucu
//!     (backend) hiç çağrılmamalı;
//! (e) devre kesme — HOME tanımsız/boş/göreli/dosya, okunamaz dizin, bozuk
//!     yerel depo: komutlar PANİKLEMEDEN tanımlı hata/sonuç döndürmeli.
//!
//! Güvenlik kuralları (AGENTS.md):
//! - Yalnızca tempfile geçici dizinleri ve sahte `.Trash` deseni
//!   (tests/parity_commands.rs `make_trash`) kullanılır; gerçek kullanıcı
//!   dosyaları/önbellekleri/başlangıç öğeleri asla değiştirilmez.
//! - Env değişkenli senaryolar tek bir #[test] içinde sıralı çalışır
//!   (HOME_LOCK + geri-yükleme guard'ı; tests/vere-data-accuracy.rs deseni).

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
    ffi::OsString,
    io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use cleanup::{AppTrashBackend, SelectedTrashBackend};
use scanner::{apps, open_verified_home, selected};
use tauri_commands::{
    apps as apps_cmd, browser as browser_cmd, folders as folders_cmd, prefs as prefs_cmd,
    quick as quick_cmd, system as system_cmd,
};

/// Varsayılan yinelenen eşiği 1 MiB olduğu için (persistence.rs) eşik üstü boyut.
const DUP: usize = 1_100_000;

/// HOME ortam değişkenini değiştiren/okuyan testleri serileştirir.
static HOME_LOCK: Mutex<()> = Mutex::new(());

/// Komut katmanı global durum kullanır (folders.rs `STATES` 8 girişle sınırlı,
/// browser.rs `CACHE`, quick.rs `LAST_SCAN`). Paralel testler birbirinin
/// state'ini düşürebileceği için bu dosyadaki tüm testler sıralı çalışır.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    match SERIAL.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn lock_home() -> MutexGuard<'static, ()> {
    match HOME_LOCK.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn set_home(path: &Path) {
    unsafe { std::env::set_var("HOME", path) };
}

fn set_home_raw(value: OsString) {
    unsafe { std::env::set_var("HOME", value) };
}

fn clear_home() {
    unsafe { std::env::remove_var("HOME") };
}

/// Test süresince (panik dahil) yakalanan HOME değerini drop'ta geri yükler.
struct RestoreHome {
    previous: Option<OsString>,
}

impl RestoreHome {
    fn capture() -> Self {
        Self {
            previous: std::env::var_os("HOME"),
        }
    }
}

impl Drop for RestoreHome {
    fn drop(&mut self) {
        match self.previous.take() {
            Some(value) => set_home_raw(value),
            None => clear_home(),
        }
    }
}

/// Bağımlılık gerektirmeyen minimal `block_on`: Tauri komut gövdeleri bekleyen
/// nokta içermediğinden noop waker ile tek sıra yeterli.
fn block_on<F: Future>(future: F) -> F::Output {
    let waker = std::task::Waker::noop();
    let mut context = std::task::Context::from_waker(waker);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            std::task::Poll::Ready(output) => return output,
            std::task::Poll::Pending => std::thread::sleep(Duration::from_millis(1)),
        }
    }
}

/// Dizin izinlerini geçici olarak düşürür, panikte bile geri yükler.
struct ChmodGuard {
    path: PathBuf,
}

impl ChmodGuard {
    fn deny_reads(dir: &Path) -> io::Result<Self> {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o000))?;
        Ok(Self {
            path: dir.to_path_buf(),
        })
    }
}

impl Drop for ChmodGuard {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(&self.path, std::fs::Permissions::from_mode(0o755));
    }
}

fn canonical(guard: &tempfile::TempDir) -> PathBuf {
    guard.path().canonicalize().unwrap()
}

fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, bytes).unwrap();
}

/// Sahte Çöp Sepeti deseni (tests/parity_commands.rs `make_trash`).
fn make_trash(home: &Path) {
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
}

fn trash_entry_count(home: &Path) -> usize {
    std::fs::read_dir(home.join(".Trash"))
        .map(|entries| entries.count())
        .unwrap_or(0)
}

/// (a) Sembolik bağ enjeksiyonu: kök içindeki dizin/dosya symlink'leri kök
/// dışındaki alana işaret etse bile taranan sonuçlara sızamamalı.
#[test]
fn symlink_escape_attempts_are_pruned_from_folder_scans() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let base = canonical(&guard);
    let prefs_home = base.join("prefs-home");
    std::fs::create_dir_all(&prefs_home).unwrap();
    let root = base.join("root");
    std::fs::create_dir_all(&root).unwrap();
    // Kaçış hedefi: kökün DIŞINDA, aynı içerikli kopya + büyük dosya.
    let outside = base.join("kacak-alan");
    write(&outside.join("kacis.bin"), &[1_u8; DUP]);
    write(&outside.join("buyuk.bin"), &[9_u8; 5_000_000]);
    // Kök içi gerçek yinelenenler.
    write(&root.join("a.bin"), &[1_u8; DUP]);
    write(&root.join("b.bin"), &[1_u8; DUP]);
    // Enjeksiyon 1: kök içi dizin symlink'i → dış alan.
    std::os::unix::fs::symlink(&outside, root.join("link-dizine")).unwrap();
    // Enjeksiyon 2: kök içi dosya symlink'i → dış dosya (içerik aynı).
    std::os::unix::fs::symlink(outside.join("kacis.bin"), root.join("alias.bin")).unwrap();

    let result = folders_cmd::scan_duplicates_at(&prefs_home, &root).unwrap();

    // Tek grup, yalnız kök içi iki gerçek dosya; symlink takip edilseydi
    // "kacis.bin" gruba üçüncü kopya olarak girerdi.
    assert_eq!(result.groups.len(), 1, "issues: {:?}", result.issues);
    assert_eq!(result.groups[0].files.len(), 2, "{:?}", result.groups);
    for group in &result.groups {
        for file in &group.files {
            let inside = file.path.starts_with(root.to_string_lossy().as_ref());
            assert!(
                inside && !file.path.contains("kacak-alan") && !file.path.contains("link-dizine"),
                "symlink üzerinden kök dışı yol sızdı: {}",
                file.path
            );
        }
    }
}

/// (a) Sembolik bağ kök olarak: tarama kökünün kendisi ya da bir bileşeni
/// symlink ise `SelectedRoot::open` reddetmeli (bileşen-bileşen doğrulama).
#[test]
fn symlinked_scan_roots_are_rejected() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let base = canonical(&guard);
    let prefs_home = base.join("prefs-home");
    let real = base.join("gercek");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::create_dir_all(&prefs_home).unwrap();
    write(&real.join("a.bin"), &[1_u8; DUP]);
    let link = base.join("kok-linki");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    // Ara bileşen symlink'i.
    let nested_base = base.join("ara");
    std::fs::create_dir_all(&nested_base).unwrap();
    std::os::unix::fs::symlink(&real, nested_base.join("ara-link")).unwrap();

    let as_root = folders_cmd::scan_duplicates_at(&prefs_home, &link);
    assert!(as_root.is_err(), "symlink kök reddedilmeli: {as_root:?}");

    let through_component =
        folders_cmd::scan_duplicates_at(&prefs_home, &nested_base.join("ara-link"));
    assert!(
        through_component.is_err(),
        "symlink ara bileşen reddedilmeli: {through_component:?}"
    );
}

/// (a) TOCTOU: tarama ile temizlik arasında bir kopya, kök dışındaki bir
/// kurban dosyasına symlink ile değiştirilirse taşıma reddedilmeli ve kurban
/// dosyası yerinde/dokunulmamış kalmalı.
#[test]
fn symlink_swap_between_scan_and_clean_fails_safe() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let base = canonical(&guard);
    let prefs_home = base.join("prefs-home");
    std::fs::create_dir_all(&prefs_home).unwrap();
    let root = base.join("root");
    std::fs::create_dir_all(&root).unwrap();
    make_trash(&prefs_home);
    write(&root.join("keep.txt"), &[7_u8; DUP]);
    write(&root.join("drop.txt"), &[7_u8; DUP]);
    // Kök dışı kurban: taşınırsa veri kaybı olur.
    let victim = base.join("kurban-alani/victim.txt");
    write(&victim, &[3_u8; 64]);

    let scan = folders_cmd::scan_duplicates_at(&prefs_home, &root).unwrap();
    assert_eq!(scan.groups.len(), 1);
    let keep_index = scan.groups[0]
        .files
        .iter()
        .position(|file| file.path.ends_with("keep.txt"))
        .unwrap();
    let remove_index = 1 - keep_index;
    let remove_name = if keep_index == 0 {
        "drop.txt"
    } else {
        "keep.txt"
    };

    // Saldırı: kaldırılacak kopyayı kök dışı kurbanı işaret eden symlink yap.
    std::fs::remove_file(root.join(remove_name)).unwrap();
    std::os::unix::fs::symlink(&victim, root.join(remove_name)).unwrap();

    let selection = vec![folders_cmd::DuplicateCleanSelection {
        group_index: 0,
        keep_index,
        remove_indexes: vec![remove_index],
    }];
    // Panik yok; hata rapor içinde tanımlı biçimde dönmeli.
    let report =
        folders_cmd::clean_duplicates_at(&prefs_home, &root, scan.state_id, &selection).unwrap();
    assert_eq!(
        report.moved_count, 0,
        "symlink kopya taşınmamalı: {report:?}"
    );
    assert!(
        !report.issues.is_empty(),
        "başarısızlık issues içinde raporlanmalı: {report:?}"
    );
    // Kurban dosyası içerikleriyle yerinde durmalı.
    assert_eq!(
        std::fs::read(&victim).unwrap(),
        vec![3_u8; 64],
        "kök dışı kurban taşınmış/değişmiş olmamalı"
    );
    // Sahte Çöp Sepeti boş kalmalı.
    assert_eq!(
        trash_entry_count(&prefs_home),
        0,
        "Çöp Sepeti'ne hiçbir şey taşınmamalı"
    );
    // Tutulan kopya hâlâ kök içinde var.
    let keeper_name = if keep_index == 0 {
        "keep.txt"
    } else {
        "drop.txt"
    };
    assert!(root.join(keeper_name).is_file());
}

/// (b) Yol çaprazması: göreli `../`, bileşenli `..`, mutlak-dosya, NUL ve
/// bilinen-ad-arkasına-`..` girdileri tanımlı hata döndürmeli.
#[test]
fn traversal_folder_inputs_return_defined_errors() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let base = canonical(&guard);
    let prefs_home = base.join("prefs-home");
    std::fs::create_dir_all(&prefs_home).unwrap();
    std::fs::create_dir_all(prefs_home.join("Downloads")).unwrap();
    let secret = base.join("gizli-alan");
    write(&secret.join("sirli.bin"), &[2_u8; DUP]);

    let cases: Vec<(&str, PathBuf)> = vec![
        ("goreli ../", Path::new("../gizli-alan").to_path_buf()),
        (
            "mutlak + coklu ..",
            base.join("prefs-home/../Downloads/../../gizli-alan"),
        ),
        ("mutlak dosya (dizin degil)", secret.join("sirli.bin")),
        ("NUL iceren", Path::new("Downl\0ads").to_path_buf()),
        (
            "bilinen ad + kacis",
            Path::new("Downloads/../../gizli-alan").to_path_buf(),
        ),
    ];
    for (label, folder) in cases {
        let result = folders_cmd::scan_duplicates_at(&prefs_home, &folder);
        let error = result.expect_err(&format!("{label}: reddedilmeli"));
        assert!(!error.to_string().is_empty(), "{label}: hata metni boş");
    }

    // Pozitif kontrol: boş girdi varsayılan (home/Downloads) olarak çözümlenir.
    let ok = folders_cmd::scan_duplicates_at(&prefs_home, Path::new("")).unwrap();
    assert!(ok.groups.is_empty());
}

/// (b) Tarayıcı temizlik seçimi: `path` alanı `../`/mutlak yol ile sahtelenirse
/// hiçbir eşleşme olmamalı, hiçbir dosya taşınmamalı; geçerli seçim çalışmalı.
#[test]
fn browser_selection_forged_paths_move_nothing() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let history = "Library/Application Support/Google/Chrome/Default/History";
    write(&home.join(history), &[7_u8; 512]);
    make_trash(&home);

    let scan = browser_cmd::scan_browser_at(&home).unwrap();
    assert_eq!(scan.entries.len(), 1);
    let entry = &scan.entries[0];

    let forged = vec![
        // path çaprazması, diğer alanlar doğru.
        browser_cmd::BrowserSelectionDto {
            browser: entry.browser.clone(),
            profile: entry.profile.clone(),
            category: entry.category.clone(),
            path: "../../../etc/passwd".to_owned(),
        },
        // profile enjeksiyonu, gerçek path.
        browser_cmd::BrowserSelectionDto {
            browser: entry.browser.clone(),
            profile: "../../Default".to_owned(),
            category: entry.category.clone(),
            path: entry.path.clone(),
        },
        // mutlak yol enjeksiyonu.
        browser_cmd::BrowserSelectionDto {
            browser: entry.browser.clone(),
            profile: entry.profile.clone(),
            category: entry.category.clone(),
            path: "/etc/passwd".to_owned(),
        },
    ];
    let report = browser_cmd::clean_browser_at(&home, &forged).unwrap();
    assert_eq!(report.moved_count, 0, "{report:?}");
    assert_eq!(report.failed_count, 3, "{report:?}");
    assert_eq!(report.issues.len(), 3, "{report:?}");
    assert!(home.join(history).is_file(), "gerçek dosya dokunulmamalı");
    assert_eq!(trash_entry_count(&home), 0, "Çöp Sepeti boş kalmalı");

    // Geçerli seçim hâlâ çalışıyor (kontrol).
    let valid = vec![browser_cmd::BrowserSelectionDto {
        browser: entry.browser.clone(),
        profile: entry.profile.clone(),
        category: entry.category.clone(),
        path: entry.path.clone(),
    }];
    let report = browser_cmd::clean_browser_at(&home, &valid).unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
    assert!(!home.join(history).exists());
    assert_eq!(trash_entry_count(&home), 1);
}

/// (c) .app paket geçişi: paket yalnız salt-okunur boyut kestirimi olarak
/// listelenir; paket içi yollar yinelenen taramasına sızmaz, paket içi kök
/// reddedilir, paket içi seçim string'i kaldırmaya eşleşmez.
#[test]
fn app_packages_are_size_estimated_only_and_inner_paths_rejected() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let base = canonical(&guard);
    let prefs_home = base.join("prefs-home");
    std::fs::create_dir_all(&prefs_home).unwrap();
    let apps_dir = base.join("Applications");
    let bundle = apps_dir.join("Evil.app");
    write(&bundle.join("Contents/MacOS/Evil"), &[1_u8; 2_048]);
    write(
        &bundle.join("Contents/Info.plist"),
        b"<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleName</key><string>Evil</string></dict></plist>",
    );
    // Paket içinde yinelenen çift: paket geçilseydi bir grup oluşurdu.
    write(&bundle.join("Contents/X/a.bin"), &[5_u8; DUP]);
    write(&bundle.join("Contents/X/b.bin"), &[5_u8; DUP]);

    // Salt-okunur envanter: paket listelenir, boyut kestirilir.
    let roots = [apps_cmd::AppScanRoot {
        path: apps_dir.clone(),
        source: "User",
    }];
    let inventory = apps_cmd::scan_apps_roots(&roots).unwrap();
    assert_eq!(inventory.apps.len(), 1, "{:?}", inventory.issues);
    assert!(inventory.apps[0].path.ends_with("Evil.app"));
    assert!(inventory.apps[0].size_bytes >= (2 * DUP + 2_048) as u64);

    // Yinelenen taraması pakete inmez: grup oluşmamalı.
    let dup_scan = folders_cmd::scan_duplicates_at(&prefs_home, &apps_dir).unwrap();
    assert!(
        dup_scan.groups.is_empty(),
        "paket içi dosyalar yinelenen taramasına sızdı: {:?}",
        dup_scan.groups
    );

    // Paket içi kök açıkça reddedilmeli.
    let inside = folders_cmd::scan_duplicates_at(&prefs_home, &bundle.join("Contents"));
    assert!(inside.is_err(), "paket içi kök reddedilmeli: {inside:?}");

    // Paket içi seçim string'i hiçbir bundle ile eşleşmez → tanımlı hata.
    let inner_paths = [
        bundle.join("Contents/MacOS/Evil"),
        bundle.join("Contents"),
        bundle.join("Contents/X/a.bin"),
    ];
    for path in &inner_paths {
        let result = apps_cmd::uninstall_apps_at(
            &prefs_home,
            &roots,
            &[path.to_string_lossy().into_owned()],
        );
        assert!(
            result.is_err(),
            "paket içi seçim reddedilmeli: {path:?} → {result:?}"
        );
        assert!(
            bundle.is_dir(),
            "başarısız kaldırma denemesi pakete zarar vermemeli: {path:?}"
        );
    }
}

/// Saldırı arka ucu: çağrılırsa sayar ve hata döner. Aygıt sınırı testlerinde
/// hiç çağrılmamalı.
#[derive(Default)]
struct DeniedBackend {
    selected: u32,
    app: u32,
}

impl SelectedTrashBackend for DeniedBackend {
    fn move_selected(
        &mut self,
        _home: &cap_std::fs::Dir,
        _root: &selected::SelectedRoot,
        _file: &selected::SelectedFile,
    ) -> io::Result<()> {
        self.selected += 1;
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "beklenmedik arka uç çağrısı (aygıt sınırı delindi)",
        ))
    }
}

impl AppTrashBackend for DeniedBackend {
    fn move_app(
        &mut self,
        _home: &cap_std::fs::Dir,
        _root: &selected::SelectedRoot,
        _bundle: &apps::AppBundle,
    ) -> io::Result<()> {
        self.app += 1;
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "beklenmedik arka uç çağrısı (aygıt sınırı delindi)",
        ))
    }
}

/// (d) Aygıt sınırı: kök kayıtlı aygıtı home aygıtıyla uyuşmadığında
/// (`root.device` değişimiyle simüle — tests/selected.rs deseni) taşıma
/// planları `Unsupported` ile reddedilmeli ve arka uç HİÇ çağrılmamalı.
#[test]
fn cross_device_roots_are_analysis_only_with_no_backend_calls() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let base = canonical(&guard);
    let home = base.join("home");
    std::fs::create_dir_all(&home).unwrap();
    make_trash(&home);
    let root_path = base.join("root");
    write(&root_path.join("dosya.bin"), &[4_u8; 777]);

    let cancelled = AtomicBool::new(false);
    let mut root = selected::SelectedRoot::open(&root_path).unwrap();
    let file = selected::walk(&root, &cancelled, |_| {}).files[0].clone();
    let home_dir = open_verified_home(&home).unwrap();

    // Saldırı simülasyonu: kök, başka bir aygıttan gelmiş gibi.
    root.device += 1;
    let mut denied = DeniedBackend::default();
    let plan = cleanup::SelectedCleanupPlan {
        groups: vec![cleanup::SelectedCleanupGroup {
            keeper: None,
            files: vec![file],
        }],
        confirmed: true,
    };
    let err = cleanup::move_selected_plan(&home_dir, &root, &plan, &cancelled, |_| {}, &mut denied)
        .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::Unsupported, "hata: {err}");
    assert_eq!(denied.selected, 0, "arka uç hiç çağrılmamalı");
    assert!(
        root_path.join("dosya.bin").is_file(),
        "dosya yerinde kalmalı"
    );
    assert_eq!(trash_entry_count(&home), 0);

    // Aynı sınır uygulama kaldırma planı için de geçerli.
    let apps_dir = base.join("apps-root");
    write(
        &apps_dir.join("Demo.app/Contents/MacOS/Demo"),
        &[1_u8; 1_024],
    );
    let app_root = selected::SelectedRoot::open(&apps_dir).unwrap();
    let scanned = apps::scan(app_root.clone(), &cancelled, |_| {});
    assert_eq!(scanned.bundles.len(), 1);
    let mut foreign_root = app_root;
    foreign_root.device += 1;
    let app_plan = cleanup::AppCleanupPlan {
        bundles: vec![scanned.bundles[0].clone()],
        confirmed: true,
    };
    let err = cleanup::move_app_plan(
        &home_dir,
        &foreign_root,
        &app_plan,
        &cancelled,
        |_| {},
        &mut denied,
    )
    .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::Unsupported, "hata: {err}");
    assert_eq!(denied.app, 0, "arka uç hiç çağrılmamalı");
    assert!(
        apps_dir.join("Demo.app/Contents/MacOS/Demo").is_file(),
        "paket yerinde kalmalı (yalnız analiz)"
    );
    assert_eq!(trash_entry_count(&home), 0);

    // Kontrol: aynı aygıt köküyle gerçek akış çalışır.
    let root_same = selected::SelectedRoot::open(&root_path).unwrap();
    let file_same = selected::walk(&root_same, &cancelled, |_| {}).files[0].clone();
    let plan_same = cleanup::SelectedCleanupPlan {
        groups: vec![cleanup::SelectedCleanupGroup {
            keeper: None,
            files: vec![file_same],
        }],
        confirmed: true,
    };
    let mut real = cleanup::SystemTrash::default();
    let report = cleanup::move_selected_plan(
        &home_dir,
        &root_same,
        &plan_same,
        &cancelled,
        |_| {},
        &mut real,
    )
    .unwrap();
    assert_eq!(report.moved, 1);
    assert!(!root_path.join("dosya.bin").exists());
    assert_eq!(trash_entry_count(&home), 1);
}

/// (b)/(e) Geçersiz temizlik girdileri: sahte state_id, geçersiz grup/dosya
/// indeksi, tutulacak=kaldırılacak çakışması tanımlı hata döndürmeli.
#[test]
fn invalid_clean_selections_and_state_ids_return_defined_errors() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let base = canonical(&guard);
    let prefs_home = base.join("prefs-home");
    std::fs::create_dir_all(&prefs_home).unwrap();
    make_trash(&prefs_home);
    let root = base.join("root");
    std::fs::create_dir_all(&root).unwrap();
    write(&root.join("keep.txt"), &[7_u8; DUP]);
    write(&root.join("drop.txt"), &[7_u8; DUP]);

    // Sahte state_id: tarama olmadan temizlik.
    let err = folders_cmd::clean_duplicates_at(
        &prefs_home,
        &root,
        u64::MAX,
        &[folders_cmd::DuplicateCleanSelection {
            group_index: 0,
            keep_index: 0,
            remove_indexes: vec![1],
        }],
    )
    .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::NotFound, "hata: {err}");

    let scan = folders_cmd::scan_duplicates_at(&prefs_home, &root).unwrap();
    assert_eq!(scan.groups.len(), 1);

    // Geçersiz grup indeksi (state tek kullanımlıktır: take_state tüketir).
    let err = folders_cmd::clean_duplicates_at(
        &prefs_home,
        &root,
        scan.state_id,
        &[folders_cmd::DuplicateCleanSelection {
            group_index: 999,
            keep_index: 0,
            remove_indexes: vec![1],
        }],
    )
    .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidInput, "hata: {err}");

    // Geçersiz dosya indeksi.
    let rescan = folders_cmd::scan_duplicates_at(&prefs_home, &root).unwrap();
    let err = folders_cmd::clean_duplicates_at(
        &prefs_home,
        &root,
        rescan.state_id,
        &[folders_cmd::DuplicateCleanSelection {
            group_index: 0,
            keep_index: 0,
            remove_indexes: vec![99],
        }],
    )
    .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidInput, "hata: {err}");

    // Yan etki yok: dosyalar yerinde, Çöp Sepeti boş.
    assert!(root.join("keep.txt").is_file() && root.join("drop.txt").is_file());
    assert_eq!(trash_entry_count(&prefs_home), 0);

    // Tutulan kopyanın aynı zamanda kaldırılması reddedilmeli.
    let rescan = folders_cmd::scan_duplicates_at(&prefs_home, &root).unwrap();
    let err = folders_cmd::clean_duplicates_at(
        &prefs_home,
        &root,
        rescan.state_id,
        &[folders_cmd::DuplicateCleanSelection {
            group_index: 0,
            keep_index: 0,
            remove_indexes: vec![0, 1],
        }],
    )
    .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidInput, "hata: {err}");
    assert!(root.join("keep.txt").is_file() && root.join("drop.txt").is_file());
    assert_eq!(trash_entry_count(&prefs_home), 0);
}

/// (b) BULGU-1: aralık dışı `keepIndex` (0..files.len() dışı) panik YERİNE
/// tanımlı hata döndürmeli. folders.rs:251 `group.files[chosen.keep_index]`
/// doğrudan indekslediğinden keep_index=99 panikletiyor (panic = sözleşme
/// ihlali). Düzeltme gelince `#[ignore]` kaldırılmalı.
#[test]
fn duplicate_clean_out_of_range_keep_index_returns_error_not_panic() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let base = canonical(&guard);
    let prefs_home = base.join("prefs-home");
    std::fs::create_dir_all(&prefs_home).unwrap();
    make_trash(&prefs_home);
    let root = base.join("root");
    std::fs::create_dir_all(&root).unwrap();
    write(&root.join("keep.txt"), &[7_u8; DUP]);
    write(&root.join("drop.txt"), &[7_u8; DUP]);

    let scan = folders_cmd::scan_duplicates_at(&prefs_home, &root).unwrap();
    assert_eq!(scan.groups.len(), 1);

    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        folders_cmd::clean_duplicates_at(
            &prefs_home,
            &root,
            scan.state_id,
            &[folders_cmd::DuplicateCleanSelection {
                group_index: 0,
                keep_index: 99,
                remove_indexes: vec![0],
            }],
        )
    }))
    .expect("komut paniklememeli");
    assert!(
        outcome.is_err(),
        "aralık dışı keep_index tanımlı hata döndürmeli: {outcome:?}"
    );
    assert!(root.join("keep.txt").is_file() && root.join("drop.txt").is_file());
    assert_eq!(trash_entry_count(&prefs_home), 0);
}

/// (e) Devre kesme: HOME tanımsız/boş/göreli/dosya, okunamaz dizin, bozuk
/// yerel depo, taramasız temizlik ve sahte HOME'lu .app kaldırma — komutlar
/// paniklemeden tanımlı sonuç döndürmeli. Env mutasyonu sıralıdır ve tek
/// testtedir.
#[test]
fn broken_home_and_corrupted_store_return_defined_errors() {
    let _home_lock = lock_home();
    let _serial = serial();
    let _restore = RestoreHome::capture();

    // --- 1) HOME tanımsız. ---
    clear_home();
    assert!(folders_cmd::scan_duplicates(None).is_err());
    assert!(system_cmd::get_trash_size().is_err());
    let stats_error = block_on(quick_cmd::get_statistics())
        .expect_err("HOME'suz istatistik sessiz sıfır yerine tanımlı hata dönmeli");
    assert!(
        stats_error.contains("İstatistik deposu açılamadı"),
        "hata iletisi depo açılmamasını belirtmeli: {stats_error}"
    );
    assert!(
        block_on(quick_cmd::perform_quick_clean(
            vec!["Caches".to_owned()],
            None,
            None,
            None
        ))
        .is_err(),
        "taramasız temizlik tanımlı hata dönmeli"
    );
    assert!(prefs_cmd::get_preferences().is_err());
    assert!(apps_cmd::scan_apps().is_err());
    assert!(browser_cmd::scan_browser(None).is_err());

    // --- 2) HOME boş string. ---
    set_home(Path::new(""));
    assert!(folders_cmd::scan_duplicates(None).is_err());
    assert!(system_cmd::get_trash_size().is_err());

    // --- 3) HOME göreli yol. ---
    set_home(Path::new("gorecel/home"));
    assert!(folders_cmd::scan_duplicates(None).is_err());
    assert!(apps_cmd::scan_apps().is_err());

    // --- 4) HOME bir dosya. ---
    {
        let guard = tempfile::tempdir().unwrap();
        let file_home = canonical(&guard).join("home-dosya.txt");
        write(&file_home, b"dosya");
        set_home(&file_home);
        assert!(folders_cmd::scan_duplicates(None).is_err());
        assert!(system_cmd::get_trash_size().is_err());
        assert!(prefs_cmd::get_preferences().is_err());
    }

    // --- 5) Okunabilir olmayan tarama kökü. ---
    {
        let guard = tempfile::tempdir().unwrap();
        let home = canonical(&guard);
        std::fs::create_dir_all(home.join("Downloads")).unwrap();
        set_home(&home);
        {
            let _deny = ChmodGuard::deny_reads(&home.join("Downloads")).unwrap();
            let outcome = folders_cmd::scan_duplicates(Some("Downloads".to_owned()));
            let euid = unsafe { libc::geteuid() };
            match outcome {
                Err(message) => assert!(
                    message.contains("izin yok") || euid == 0,
                    "okunamaz kök için izin hatası beklenirdi: {message}"
                ),
                Ok(dto) => assert_eq!(euid, 0, "root olmayan kullanıcıda hata beklenirdi: {dto:?}"),
            }
        }
        // İzin geri gelince tarama çalışır.
        folders_cmd::scan_duplicates(Some("Downloads".to_owned()))
            .expect("izin geri gelince tarama çalışmalı");
    }

    // --- 6) Bozuk yerel depo. ---
    {
        let guard = tempfile::tempdir().unwrap();
        let home = canonical(&guard);
        write(
            &home.join("Library/Application Support/MacCare/preferences.toml"),
            b"<<<bozuk-toml>>>",
        );
        write(
            &home.join("Library/Application Support/MacCare/statistics.toml"),
            b"not-valid-toml = = =",
        );
        set_home(&home);

        let prefs = prefs_cmd::get_preferences().expect("bozuk ayar → varsayılanla Ok");
        assert_eq!(prefs.duplicate_minimum_bytes, 1024 * 1024);
        assert!(
            prefs.issue.is_some(),
            "bozuk ayar dosyası ekranda söylenmeli"
        );
        // Bozuk defter sıfır gibi görünmez (P18-B3): Türkçe neden ve çıkış yolu gelir.
        let stats_error =
            block_on(quick_cmd::get_statistics()).expect_err("bozuk istatistik → Err");
        assert!(
            stats_error.contains("statistics.toml") && stats_error.contains("Kayıtları sil"),
            "{stats_error}"
        );

        // Geçerli kayıt bozuk dosyanın üzerine yazabilmeli.
        let mut next = prefs;
        next.duplicate_minimum_bytes = 2 * 1024 * 1024;
        prefs_cmd::save_preferences(next).expect("kayıt üzerine yazabilmeli");
        assert_eq!(
            prefs_cmd::get_preferences()
                .unwrap()
                .duplicate_minimum_bytes,
            2 * 1024 * 1024
        );

        // .Trash yokken tanımlı hata; varken Ok.
        assert!(system_cmd::get_trash_size().is_err());
        make_trash(&home);
        assert_eq!(system_cmd::get_trash_size().unwrap().bytes, 0);

        // Başlangıç envanteri (salt-okunur) paniksiz dönmeli.
        let inventory = system_cmd::scan_startup_at(&home, &Default::default());
        assert!(
            inventory
                .items
                .iter()
                .all(|item| !item.path.contains("gorecel"))
        );
    }

    // --- 7) .app kaldırma akışı sahte HOME ile: destek dosyası dokunulmaz. ---
    {
        let guard = tempfile::tempdir().unwrap();
        let home = canonical(&guard);
        make_trash(&home);
        let apps_dir = home.join("Applications");
        let bundle = apps_dir.join("Evil.app");
        write(&bundle.join("Contents/MacOS/Evil"), &[1_u8; 2_048]);
        let support = home.join("Library/Application Support/Evil/settings.plist");
        write(&support, b"<plist/>");
        set_home(&home);

        let report = apps_cmd::uninstall_apps_at(
            &home,
            &[apps_cmd::AppScanRoot {
                path: apps_dir.clone(),
                source: "User",
            }],
            &[bundle.to_string_lossy().into_owned()],
        )
        .expect("aynı-aygıt kaldırma çalışmalı");
        assert_eq!(report.moved_count, 1, "{report:?}");
        assert!(!bundle.exists(), "paket taşınmış olmalı");
        assert!(
            support.is_file(),
            "paket dışındaki destek dosyasına dokunulmamalı"
        );
        assert_eq!(trash_entry_count(&home), 1);
    }
    // Geri yükleme `_restore` guard'ı ile drop'ta yapılır.
}

/// Hızlı tarama motoru kök açılamadığında aday olmadan tanımlı sonuç
/// döndürmeli (env gerektirmez; motor doğrudan çalıştırılır).
#[test]
fn quick_scan_engine_reports_home_failure_without_panicking() {
    let cancelled = AtomicBool::new(false);
    let config = scanner::ScanConfig::for_home(
        PathBuf::from("/bu/yol/kesinlikle/yok"),
        Duration::from_secs(1),
        std::time::SystemTime::now(),
    );
    let result = scanner::scan(&config, &cancelled, |_| {});
    assert!(result.candidates.is_empty());
    assert!(result.home.is_none());
    assert!(
        !result.issues.is_empty(),
        "kök açılamaması issues içinde raporlanmalı"
    );
    assert!(!cancelled.load(Ordering::Relaxed));
}
