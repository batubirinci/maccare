//! VERİ DOĞRULUK Denetçisi-1 kalıcı testleri.
//!
//! Amaç: `src/tauri_commands/` + `src/system_metrics.rs` + tarayıcı motorlarının
//! döndürdüğü sayıların bu makinedeki gerçeklerle uyuşup uyuşmadığını doğrulamak.
//! Kurallar:
//! - Hiçbir gerçek kullanıcı dosyası değiştirilmez; `du`/`ioreg`/`sysctl`/`df`
//!   yalnızca okuma amaçlı çalıştırılır.
//! - Dosya sistemi bağlantıları (fixture'lar) yalnızca geçici dizinlerde kurulur.
//! - Gerçek donanımda bulunmayan değerler (ör. masaüstünde pil) testi
//!   kırmızıya çevirmez; durum `eprintln!` ile raporlanır.
//!
//! BULGU işaretli `#[ignore]` testleri, düzeltilmesi gereken doğruluk
//! hatalarının yürütülebilir tanımıdır; ayrıntılar
//! `notes/audit/veri-backend-raporu.md` dosyasındadır.

use std::{
    ffi::{CString, OsString},
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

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
#[path = "support/mod.rs"]
mod support;
#[allow(dead_code)]
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[allow(dead_code)]
#[path = "../src/tauri_commands/mod.rs"]
mod tauri_commands;
#[allow(dead_code)]
#[path = "../src/theme.rs"]
mod theme;

use persistence::{LocalStore, OperationKind, StatsCategory};
use tauri_commands::{quick as quick_cmd, system as system_cmd};

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
/// Disk Finder gibi 1000 tabanlı gösterilir (P14-E8); bellek macOS gibi 1024 tabanlı kalır (`GIB`).
const DISK_GB: f64 = 1_000_000_000.0;

/// HOME ortam değişkenini değiştiren/okuyan testleri serileştirir. Panik
/// kaynaklı zehirlemeye karşı kilit yine de edilir (into_inner).
fn lock_home() -> std::sync::MutexGuard<'static, ()> {
    match HOME_LOCK.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// HOME ortam değişkenini değiştiren/okuyan testleri serileştirir.
static HOME_LOCK: Mutex<()> = Mutex::new(());

/// Bağımlılık gerektirmeyen minimal `block_on`: Tauri komutları `async fn`
/// olduğundan ve gövdeleri bekleyen (await) nokta içermediğinden noop waker
/// ile tek sıra yeterlidir.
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

/// Test süresince HOME'u geçici dizine çevirir ve çıkışta (panik dahil) geri yükler.
struct HomeGuard {
    previous: Option<OsString>,
}

impl HomeGuard {
    fn install(home: &Path) -> Self {
        let previous = std::env::var_os("HOME");
        unsafe { std::env::set_var("HOME", home) };
        Self { previous }
    }
}

impl Drop for HomeGuard {
    fn drop(&mut self) {
        match self.previous.take() {
            Some(value) => unsafe { std::env::set_var("HOME", value) },
            None => unsafe { std::env::remove_var("HOME") },
        }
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

/// Dosyanın değişiklik zamanını `days` gün önceye ayarlar (yaş eşiği testleri için).
fn age_file(path: &Path, days: i64) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let seconds = now - days * 86_400;
    let times = [
        libc::timespec {
            tv_sec: seconds,
            tv_nsec: 0,
        },
        libc::timespec {
            tv_sec: seconds,
            tv_nsec: 0,
        },
    ];
    let c_path = CString::new(path.as_os_str().as_bytes()).unwrap();
    let result = unsafe { libc::utimensat(libc::AT_FDCWD, c_path.as_ptr(), times.as_ptr(), 0) };
    assert_eq!(result, 0, "utimensat başarısız: {path:?}");
}

fn run_command(program: &str, args: &[&str]) -> Option<String> {
    std::process::Command::new(program)
        .args(args)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn assert_within(measured: f64, reference: f64, tolerance: f64, label: &str) {
    let deviation = (measured - reference).abs();
    let limit = reference.abs() * tolerance;
    let percent = tolerance * 100.0;
    assert!(
        deviation <= limit,
        "{label}: ölçülen {measured:.4}, beklenen {reference:.4}, sapma {deviation:.4} > sınır {limit:.4} ( %{percent:.0} )"
    );
}

/// 1. `get_system_metrics`: bağımsız sysinfo örneklemesiyle gerçek zamanlı karşılaştırma.
#[test]
fn system_metrics_match_independent_sysinfo_samples() {
    // Bağımsız sysinfo örnekleri: RAM (tolerans %2). macOS'ta "kullanılabilir
    // bellek" dinamik bir değerdir (sıkıştırma/boşaltma), bu yüzden komutun
    // öncesinde ve sonrasında örnekleyip komut değerini %2'lik zarfla
    // sınırlıyoruz.
    let mut before = sysinfo::System::new();
    before.refresh_memory();
    let dto = block_on(quick_cmd::get_system_metrics()).expect("metrikler Ok dönmeli");
    let mut after = sysinfo::System::new();
    after.refresh_memory();

    // CPU yüzdesi 0-100 aralığında olmalı.
    assert!(
        (0.0..=100.0).contains(&dto.cpu_percent),
        "cpu_percent aralık dışı: {}",
        dto.cpu_percent
    );
    assert!(dto.ram_total_gb > 0.0);
    assert!(dto.ram_used_gb > 0.0);
    assert!(
        dto.ram_used_gb <= dto.ram_total_gb,
        "RAM kullanılan > toplam"
    );
    assert!(dto.disk_total_gb > 0.0);
    assert!(
        dto.disk_used_gb <= dto.disk_total_gb,
        "Disk kullanılan > toplam"
    );

    let ram_total_ref = after.total_memory().max(before.total_memory()) as f64 / GIB;
    let used_before = (before.total_memory() - before.available_memory()) as f64 / GIB;
    let used_after = (after.total_memory() - after.available_memory()) as f64 / GIB;
    assert_within(dto.ram_total_gb, ram_total_ref, 0.02, "RAM toplam");
    let used_floor = used_before.min(used_after) * 0.98;
    let used_ceiling = used_before.max(used_after) * 1.02;
    assert!(
        (used_floor..=used_ceiling).contains(&dto.ram_used_gb),
        "RAM kullanılan: ölçülen {} GiB, örneklem zarfı [{used_floor:.4}, {used_ceiling:.4}] GiB ( %2 )",
        dto.ram_used_gb
    );
    println!(
        "bağımsız RAM kullanılan örnekleri: önce={used_before:.4} GiB, sonra={used_after:.4} GiB"
    );

    // Makine gerçeği: RAM toplamı hw.memsize ile karşılaştırılır (tolerans %2).
    if let Some(memsize) = run_command("sysctl", &["-n", "hw.memsize"])
        .and_then(|text| text.trim().parse::<u64>().ok())
    {
        assert_within(
            dto.ram_total_gb,
            memsize as f64 / GIB,
            0.02,
            "RAM toplam (hw.memsize)",
        );
    } else {
        eprintln!("ATLANDI: sysctl hw.memsize okunamadı");
    }

    // Bağımsız disk örneği: düzeltmeden sonra komut yalnız KÖK birimi raporlar
    // (/ + /System/Volumes/Data aynı APFS kapsayıcısı olduğundan toplama
    // iki katına çıkıyordu — BULGU-2 düzeltdi).
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let root = disks
        .list()
        .iter()
        .find(|disk| disk.mount_point() == std::path::Path::new("/"))
        .expect("kök birimi bulunmalı");
    let disk_total_ref = root.total_space();
    let disk_avail_ref = root.available_space();
    let disk_used_ref = disk_total_ref.saturating_sub(disk_avail_ref);
    assert_within(
        dto.disk_total_gb,
        disk_total_ref as f64 / DISK_GB,
        0.01,
        "Disk toplam",
    );
    assert_within(
        dto.disk_used_gb,
        disk_used_ref as f64 / DISK_GB,
        0.01,
        "Disk kullanılan",
    );

    // Tanılama çıktısı (rapor için; --nocapture ile görünür).
    println!("dto: {dto:#?}");
    println!("bağımsız sysinfo: ram_toplam={ram_total_ref:.4} GiB");
    println!(
        "bağımsız sysinfo disk: toplam={:.4} GB kullanilan={:.4} GB",
        disk_total_ref as f64 / DISK_GB,
        disk_used_ref as f64 / DISK_GB
    );
}

/// 1-ek. Disk toplamı makine gerçeğiyle (df kök birimi) karşılaştırma.
/// BULGU-2: komut tüm bağlı APFS birimlerini topladığından aynı kapsayıcıyı
/// paylaşan birimler (/ , /System/Volumes/VM, Preboot, Update, Data) çoklanıyor
/// ve toplam fiziksel kapasitenin üzerinde çıkıyor. Düzeltme gelince bu test
/// aktif edilmeli. Ayrıntılar: notes/audit/veri-backend-raporu.md.
#[test]
fn system_metrics_disk_total_matches_root_volume() {
    let dto = block_on(quick_cmd::get_system_metrics()).expect("metrikler Ok dönmeli");
    let df = run_command("df", &["-k", "/"]).expect("df çalışmalı");
    let root_total_gb = df
        .lines()
        .nth(1)
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|blocks| blocks.parse::<u64>().ok())
        .expect("df kök toplam bloğu") as f64
        * 1024.0
        / DISK_GB;
    assert_within(
        dto.disk_total_gb,
        root_total_gb,
        0.05,
        "Disk toplam (df kök birimi)",
    );
}

/// 2a. `get_trash_size`/`trash_probe`: geçici HOME'da bilinen boyutlu dosyalarla
/// bayt damgası — iç içe dizinler ve sembolik bağlantı hariç tutma dahil.
#[test]
fn trash_size_counts_regular_files_only_and_exact_bytes() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    write(&home.join(".Trash/x.bin"), &[3_u8; 333]);
    write(&home.join(".Trash/nested/deep/y.dat"), &[5_u8; 4_096]);
    write(&home.join(".Trash/z-buyuk.bin"), &[7_u8; 1_048_576]);
    // Sembolik bağlantı sayılmamalı: hedefi 5 MB olsa bile.
    let outside = guard.path().join("outside.bin");
    write(&outside, &[9_u8; 5_000_000]);
    std::os::unix::fs::symlink(&outside, home.join(".Trash/buyuk_alias")).unwrap();

    let result = system_cmd::trash_size_at(&home).unwrap();
    assert_eq!(
        result.bytes,
        333 + 4_096 + 1_048_576,
        "bayt damgası tam olmalı"
    );
}

/// 2b. Boş Çöp Sepeti 0 bayt, eksik Çöp Sepeti hata döndürür.
#[test]
fn trash_size_handles_empty_and_missing_trash() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    assert_eq!(system_cmd::trash_size_at(&home).unwrap().bytes, 0);

    let guard_missing = tempfile::tempdir().unwrap();
    let home_missing = canonical(&guard_missing);
    let error = system_cmd::trash_size_at(&home_missing).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "hata: {error}");
}

/// 2c. Gerçek makine karşılaştırması: sonda yalnızca okuma yapan
/// `du -sk ~/.Trash` ve `find + stat` bayt toplamı. Tolerans %1 (du blok
/// yuvarlaması ayrıca dikkate alınır). Çöp Sepeti yoksa atlanır.
#[test]
fn trash_size_matches_real_machine_references() {
    let _home_lock = lock_home();
    let real_home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .expect("HOME bulunmalı");
    let trash = real_home.join(".Trash");
    if !trash.is_dir() {
        eprintln!("ATLANDI: {trash:?} yok (bu makinede Çöp Sepeti boş/oluşmamış)");
        return;
    }

    let probe = match system_cmd::trash_size_at(&real_home) {
        Ok(dto) => dto.bytes,
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            // macOS TCC: ~/.Trash, terminalin/aplikasyonun Tam Disk Erişimi
            // olmadığı makinede okunamaz (`du` bile "Operation not permitted"
            // alır). Kod hatası değil, makine koşulu: atla ve raporla.
            eprintln!("ATLANDI: {trash:?} TCC nedeniyle okunamadı: {error}");
            return;
        }
        Err(error) => panic!("gerçek HOME'da Çöp Sepeti okunamadı: {error}"),
    };

    // Referans 1: mantıksal bayt toplamı (find -type f + stat -f %z).
    let stat_sum = run_command(
        "sh",
        &[
            "-c",
            &format!(
                "find {trash:?} -type f -exec stat -f %z {{}} + | awk '{{s+=$1}} END {{print s+0}}'"
            ),
        ],
    )
    .and_then(|text| text.trim().parse::<u64>().ok())
    .unwrap_or(0);
    if stat_sum > 0 || probe > 0 {
        assert_within(
            probe as f64,
            stat_sum as f64,
            0.01,
            "Çöp bayt toplamı (stat)",
        );
    }

    // Referans 2: du -sk (blok yuvarlamasıyla). probe <= du ve fark,
    // dosya başına 4 KiB blok yuvarlaması + %1 tolerans ile sınırlı olmalı.
    if let Some(du_output) = run_command("du", &["-sk", &trash.to_string_lossy()]) {
        let du_bytes = du_output
            .split_whitespace()
            .next()
            .and_then(|kilobytes| kilobytes.parse::<u64>().ok())
            .map(|kilobytes| kilobytes * 1024)
            .unwrap_or(0);
        let file_count = run_command("sh", &["-c", &format!("find {trash:?} -type f | wc -l")])
            .and_then(|text| text.trim().parse::<u64>().ok())
            .unwrap_or(0);
        let rounding_slack = 4_096 * file_count;
        let tolerance = du_bytes / 100 + rounding_slack;
        assert!(
            probe <= du_bytes,
            "prob {probe} > du {du_bytes}: mantıksal bayt blok toplamını aşamaz"
        );
        assert!(
            du_bytes.saturating_sub(probe) <= tolerance,
            "du {du_bytes} ile prob {probe} arasındaki fark blok yuvarlaması + %1'i aşıyor (dosya sayısı {file_count})"
        );
        println!(
            "gerçek Çöp: prob={probe} B, du={du_bytes} B, stat={stat_sum} B, dosya={file_count}"
        );
    }
}

/// Gerçek ioreg çıktısından anahtar değerini bağımsız çeker (el ile çaprazlama).
fn extract_plist_integer(xml: &str, key: &str) -> Option<i64> {
    let marker = format!("<key>{key}</key>");
    let after_key = &xml[xml.find(&marker)? + marker.len()..];
    let int_start = after_key.find("<integer>")? + "<integer>".len();
    let rest = &after_key[int_start..];
    let int_end = rest.find("</integer>")?;
    rest[..int_end].trim().parse().ok()
}

fn real_battery_xml() -> Option<String> {
    let output = std::process::Command::new("ioreg")
        .args(["-r", "-c", "AppleSmartBattery", "-a"])
        .output()
        .ok()?;
    (output.status.success() && !output.stdout.is_empty())
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// 3a. Sentetik plist ile kesin matematik: sağlık = Max/Design,
/// seviye = AppleRawCurrent/AppleRawMax, sıcaklık = Kelvin/10 - 273.15.
#[test]
fn battery_plist_math_is_exact_on_synthetic_fixture() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CycleCount</key><integer>123</integer>
    <key>DesignCapacity</key><integer>5154</integer>
    <key>MaxCapacity</key><integer>4890</integer>
    <key>AppleRawCurrentCapacity</key><integer>3612</integer>
    <key>AppleRawMaxCapacity</key><integer>4980</integer>
    <key>Temperature</key><integer>3030</integer>
</dict>
</plist>"#;
    let battery = system_metrics::parse_battery_plist(xml).expect("sentetik plist çözülmeli");
    assert_eq!(battery.cycle_count, Some(123));
    // Düzeltilmiş formül: sağlık önce AppleRawMaxCapacity/DesignCapacity.
    assert_eq!(battery.health_percent, Some((4980_i64 * 100 / 5154) as u8)); // 96
    assert_eq!(battery.level_percent, Some((3612_i64 * 100 / 4980) as u8)); // 72
    let temperature = battery.temperature_c.expect("sıcaklık dolu olmalı");
    assert!((temperature - (3030.0_f32 / 10.0 - 273.15)).abs() < 0.001);
    assert!((temperature - 29.85).abs() < 0.01); // 3030 → 29.85 °C
}

/// 3b. Gerçek ioreg çıktısındaki sayılarla el ile çaprazlama. Not: gerçek
/// çıktının kökü <array> olduğundan parser şu an None döner (BULGU-1);
/// bu yüzden gerçek değerler dict-köklü forma taşınıp matematik doğrulanır.
#[test]
fn battery_parser_math_cross_checked_with_real_ioreg_values() {
    let Some(xml) = real_battery_xml() else {
        eprintln!("ATLANDI: ioreg AppleSmartBattery çıktısı yok (masaüstü makine?)");
        return;
    };
    let Some(cycle_count) = extract_plist_integer(&xml, "CycleCount") else {
        eprintln!("ATLANDI: gerçek çıktıda CycleCount yok");
        return;
    };
    let design = extract_plist_integer(&xml, "DesignCapacity").expect("DesignCapacity");
    let max = extract_plist_integer(&xml, "MaxCapacity").expect("MaxCapacity");
    let raw_current =
        extract_plist_integer(&xml, "AppleRawCurrentCapacity").expect("AppleRawCurrentCapacity");
    let raw_max = extract_plist_integer(&xml, "AppleRawMaxCapacity").expect("AppleRawMaxCapacity");
    let temperature = extract_plist_integer(&xml, "Temperature").expect("Temperature");

    println!(
        "gerçek pil değerleri: cycle={cycle_count} design={design} max={max} raw_current={raw_current} raw_max={raw_max} temp={temperature}"
    );

    // BULGU-1 düzeltildi: gerçek (array köklü) çıktı DOĞRUDAN çözülmeli.
    let battery = system_metrics::parse_battery_plist(&xml)
        .expect("gerçek ioreg array-köklü çıktı artık çözülmeli");
    assert_eq!(battery.cycle_count, u32::try_from(cycle_count).ok());
    // BULGU-3 düzeltildi: sağlık = AppleRawMaxCapacity/DesignCapacity.
    assert_eq!(
        battery.health_percent,
        u8::try_from(raw_max * 100 / design).ok(),
        "sağlık = AppleRawMaxCapacity/DesignCapacity"
    );
    assert_eq!(
        battery.level_percent,
        u8::try_from(raw_current * 100 / raw_max).ok()
    );
    let temperature_c = battery.temperature_c.expect("sıcaklık dolu olmalı");
    assert!((temperature_c - (temperature as f32 / 10.0 - 273.15)).abs() < 0.001);
}

/// 3c. BULGU-1 (gözlem kiliti): gerçek `ioreg -a` çıktısının kökü <array>
/// olduğundan mevcut parser None döner ve get_battery ekranda "Desteklenmiyor"
/// gösterir. Düzeltme gelirse bu gözlem ters çevrilmelidir.
#[test]
fn battery_parser_currently_rejects_real_array_root_documented_finding() {
    let Some(xml) = real_battery_xml() else {
        eprintln!("ATLANDI: ioreg çıktısı yok");
        return;
    };
    if !xml.contains("<array>") {
        eprintln!("ATLANDI: bu makinede kök <array> değil; BULGU-1 geçerli değil");
        return;
    }
    assert!(
        system_metrics::parse_battery_plist(&xml).is_some(),
        "BULGU-1 (düzeltdi): array köklü gerçek çıktı artık parse edilmeli"
    );
}

/// 3d. BULGU-1 (hedef davranış): `ioreg -a` çıktısının `<array>` köklü biçimi
/// her makinede sentetik örnekle doğrulanır; pil donanımı varsa gerçek `ioreg`
/// çıktısı da çaprazlanır (pilsiz masaüstü/CI makinelerinde yalnız donanım kısmı atlanır).
#[test]
fn battery_parser_should_accept_real_ioreg_array_root() {
    let synthetic_array_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<array>
<dict>
    <key>CycleCount</key><integer>42</integer>
    <key>DesignCapacity</key><integer>5000</integer>
    <key>MaxCapacity</key><integer>4800</integer>
    <key>AppleRawCurrentCapacity</key><integer>4000</integer>
    <key>AppleRawMaxCapacity</key><integer>4900</integer>
    <key>Temperature</key><integer>3015</integer>
</dict>
</array>
</plist>"#;
    let synthetic = system_metrics::parse_battery_plist(synthetic_array_xml)
        .expect("array köklü sentetik ioreg çıktısı çözülmeli");
    assert_eq!(synthetic.cycle_count, Some(42));
    assert_eq!(synthetic.level_percent, Some(81));

    let Some(xml) = real_battery_xml() else {
        eprintln!("ATLANDI: ioreg AppleSmartBattery çıktısı yok (pilsiz masaüstü/CI makinesi)");
        return;
    };
    let battery = system_metrics::parse_battery_plist(&xml).expect("gerçek çıktı çözülmeli");
    let cycle_count = extract_plist_integer(&xml, "CycleCount").expect("CycleCount");
    assert_eq!(battery.cycle_count, u32::try_from(cycle_count).ok());
    let level = battery.level_percent.expect("seviye dolu olmalı");
    assert!(level <= 100);
}

/// 4. `get_system_info`: gerçek `sysctl` değerleriyle birebir karşılaştırma.
#[test]
fn system_info_matches_real_sysctl_values() {
    let info = system_metrics::read_system_info();

    let model = run_command("sysctl", &["-n", "hw.model"]).map(|text| text.trim().to_owned());
    assert_eq!(
        info.model.as_deref().map(str::trim),
        model.as_deref(),
        "hw.model birebir uyuşmalı"
    );

    let brand = run_command("sysctl", &["-n", "machdep.cpu.brand_string"])
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty());
    match brand {
        Some(brand) => {
            assert_eq!(
                info.processor.as_deref().map(str::trim),
                Some(brand.as_str()),
                "machdep.cpu.brand_string birebir uyuşmalı"
            );
        }
        None => {
            let perflevel = run_command("sysctl", &["-n", "hw.perflevel0.description"])
                .map(|text| text.trim().to_owned())
                .filter(|text| !text.is_empty());
            assert_eq!(
                info.processor.as_deref().map(str::trim),
                perflevel.as_deref(),
                "hw.perflevel0.description fallback'i uyuşmalı"
            );
        }
    }

    let memsize = run_command("sysctl", &["-n", "hw.memsize"])
        .and_then(|text| text.trim().parse::<u64>().ok())
        .expect("hw.memsize sayı olmalı");
    assert_eq!(
        info.memory_bytes,
        Some(memsize),
        "hw.memsize bayt cinsinden birebir uyuşmalı (0 tolerans)"
    );
    println!(
        "system_info: model={:?} processor={:?} memory_bytes={:?}",
        info.model, info.processor, info.memory_bytes
    );
}

/// Madde 5 — `start_quick_scan`: geçici HOME'da bilinen boyutlu dosyalarla
/// toplam, kategori kırılımı ve 7 günlük yaş eşiği doğrulaması.
#[test]
fn quick_scan_reports_exact_totals_and_applies_seven_day_age_threshold() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);

    // Eski dosyalar (sayılması gerekenler).
    let cache_a = home.join("Library/Caches/Demo/old1.bin");
    write(&cache_a, &[1_u8; 1_500]);
    age_file(&cache_a, 8);
    support::own_cache_of(&cache_a);
    let cache_b = home.join("Library/Caches/other/old2.bin");
    write(&cache_b, &[2_u8; 4_103]);
    age_file(&cache_b, 9);
    support::own_cache_of(&cache_b);
    let log_old = home.join("Library/Logs/Demo/old3.log");
    write(&log_old, &[4_u8; 777]);
    age_file(&log_old, 30);
    let derived = home.join("Library/Developer/Xcode/DerivedData/Demo/old4.idx");
    write(&derived, &[6_u8; 1_000_000]);
    age_file(&derived, 10);

    // Yeni dosyalar (7 günlük eşik nedeniyle sayılmamaları gerekenler):
    // biri az önce oluşturuldu, biri 1 gün önce.
    let cache_new = home.join("Library/Caches/Demo/fresh.bin");
    write(&cache_new, &[8_u8; 999]);
    let log_recent = home.join("Library/Logs/Demo/recent.log");
    write(&log_recent, &[3_u8; 123]);
    age_file(&log_recent, 1);

    // Komutun kendisi değil: o, sahiplerini gerçek `/Applications` klasöründe de arar.
    let result = quick_cmd::start_quick_scan_at(&home).expect("tarama Ok dönmeli");

    let expected_total = 1_500 + 4_103 + 777 + 1_000_000;
    assert_eq!(result.total_items, 4, "yalnızca eski dosyalar sayılmalı");
    assert_eq!(
        result.total_bytes, expected_total,
        "toplam bayt birebir olmalı"
    );

    let sum_of_categories: u64 = result
        .categories
        .iter()
        .map(|entry| entry.total_bytes)
        .sum();
    assert_eq!(
        sum_of_categories, result.total_bytes,
        "kategori toplamları eksiksiz açılım olmalı"
    );

    let category = |name: &str| {
        result
            .categories
            .iter()
            .find(|entry| entry.category == name)
            .unwrap_or_else(|| panic!("{name} kategorisi yok: {:?}", result.categories))
            .clone()
    };
    let caches = category("Caches");
    assert_eq!(caches.item_count, 2);
    assert_eq!(caches.total_bytes, 1_500 + 4_103);
    let logs = category("Logs");
    assert_eq!(logs.item_count, 1);
    assert_eq!(logs.total_bytes, 777);
    let development = category("Development");
    assert_eq!(development.item_count, 1);
    assert_eq!(development.total_bytes, 1_000_000);
}

/// Madde 6 — `get_statistics`: kaydet→yükle gidiş-dönüşü kayıpsız ve GB
/// dönüşümü 1024³ ile yapılmalı.
#[test]
fn statistics_record_load_round_trip_is_lossless() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);

    let first = 3 * 1024_u64.pow(3) + 512;
    let second = 1024_u64.pow(3) / 2;
    let third = 12_345_u64;
    {
        let store = LocalStore::for_home(&home).unwrap();
        store
            .record_success_with_category(OperationKind::QuickClean, StatsCategory::Cache, first)
            .unwrap();
        store
            .record_success_with_category(
                OperationKind::SelectedFolder,
                StatsCategory::Photo,
                second,
            )
            .unwrap();
        store
            .record_success_with_category(
                OperationKind::Application,
                StatsCategory::Application,
                third,
            )
            .unwrap();
    }

    let _home_lock = lock_home();
    let _home_guard = HomeGuard::install(&home);
    let stats = block_on(quick_cmd::get_statistics()).expect("istatistikler Ok dönmeli");

    let expected_bytes = first + second + third;
    assert_eq!(stats.task_count, 3, "üç işlem kaydedildi");
    assert_eq!(stats.history.len(), 3, "geçmiş kayıpsız gelmeli");

    let expected_gb = expected_bytes as f64 / GIB;
    assert!(
        (stats.cleaned_gigabytes - expected_gb).abs() < 1e-9,
        "GB dönüşümü 1024³ ile: ölçülen {}, beklenen {expected_gb}",
        stats.cleaned_gigabytes
    );

    let mut sorted = stats.history.clone();
    sorted.sort_by_key(|item| item.bytes);
    let mut expected = [
        (third, "Uygulama Kaldırma", "Uygulama"),
        (second, "Fotoğraflar", "Fotoğraf"),
        (first, "Hızlı Temizlik", "Önbellek"),
    ];
    expected.sort_by_key(|(bytes, _, _)| *bytes);
    for (item, (bytes, operation, category_title)) in sorted.iter().zip(expected) {
        assert_eq!(item.bytes, bytes, "bayt değeri kayıpsız gelmeli");
        assert_eq!(
            item.operation, operation,
            "işlem başlığı Türkçe ve sabit olmalı"
        );
        assert_eq!(
            item.category, category_title,
            "kategori başlığı Türkçe ve sabit olmalı"
        );
        assert!(item.timestamp > 0);
    }
}

/// 7. Türkçe başlıklar serde JSON'a ham UTF-8 olarak gidiyor mu?
#[test]
fn turkish_titles_survive_serde_json_round_trip() {
    // Sabit Türkçe kategori başlıkları (birebir beklenti).
    let expected_titles = [
        (StatsCategory::Cache, "Önbellek"),
        (StatsCategory::Log, "Günlük"),
        (StatsCategory::Browser, "Tarayıcı"),
        (StatsCategory::Duplicate, "Çift dosya"),
        (StatsCategory::Photo, "Fotoğraf"),
        (StatsCategory::Application, "Uygulama"),
        (StatsCategory::Development, "Geliştirme"),
        (StatsCategory::Other, "Diğer"),
    ];
    for (category, title) in expected_titles {
        assert_eq!(
            category.title(),
            title,
            "kategori başlığı sabit sözlükle uyuşmalı"
        );
    }
    assert_eq!(OperationKind::QuickClean.title(), "Hızlı Temizlik");
    assert_eq!(OperationKind::SelectedFolder.title(), "Seçilen Klasör");
    assert_eq!(OperationKind::Application.title(), "Uygulama Kaldırma");

    let item = quick_cmd::HistoryItemDto {
        operation: OperationKind::QuickClean.title().to_owned(),
        category: StatsCategory::Cache.title().to_owned(),
        bytes: 1_048_576,
        timestamp: 1_760_000_000,
        disposal: "Trash".to_owned(),
        kind: OperationKind::QuickClean.key().to_owned(),
        operation_id: 1,
    };
    let stats = quick_cmd::StatsDto {
        cleaned_gigabytes: 1.0,
        task_count: 1,
        history: vec![item.clone()],
        freed_bytes: 0,
        trashed_bytes: 1_048_576,
    };
    let json = serde_json::to_string(&stats).unwrap();
    assert!(
        json.contains("\"Hızlı Temizlik\""),
        "Türkçe işlem başlığı ham UTF-8 olarak serialize edilmeli: {json}"
    );
    assert!(
        json.contains("\"Önbellek\""),
        "Türkçe kategori başlığı ham UTF-8 olarak serialize edilmeli: {json}"
    );
    assert!(
        !json.contains("\\u"),
        "serde_json ASCII kaçışı kullanmamalı: {json}"
    );

    let round_trip: quick_cmd::StatsDto = serde_json::from_str(&json).unwrap();
    let round_trip_json = serde_json::to_string(&round_trip).unwrap();
    assert_eq!(round_trip_json, json, "JSON gidiş-dönüş kayıpsız olmalı");
}

/// 7-ek. Hızlı tarama DTO alan adları camelCase sözleşmesine uygun mu?
#[test]
fn quick_scan_dto_uses_camel_case_field_names() {
    let sample = quick_cmd::QuickScanResultDto {
        total_items: 1,
        total_bytes: 42,
        categories: vec![quick_cmd::CategoryScanDto {
            category: "Caches".to_owned(),
            item_count: 1,
            total_bytes: 42,
        }],
        issues: Vec::new(),
        items: Vec::new(),
        dev_roots: Vec::new(),
        cache_folders: vec![quick_cmd::CacheFolderDto {
            key: "CocoaPods".to_owned(),
            path: "~/Library/Caches/CocoaPods".to_owned(),
            owner: Some("CocoaPods".to_owned()),
            whole: true,
            file_count: 1,
            total_bytes: 42,
            unchanged_days: Some(30),
        }],
        recent_cache_folders: 2,
        minimum_age_days: 7,
        state_id: 7,
    };
    let json = serde_json::to_string(&sample).unwrap();
    for key in [
        "totalItems",
        "totalBytes",
        "itemCount",
        "categories",
        "cacheFolders",
        "fileCount",
        "unchangedDays",
        "recentCacheFolders",
        "minimumAgeDays",
        "stateId",
    ] {
        assert!(
            json.contains(&format!("\"{key}\"")),
            "camelCase anahtar eksik: {json}"
        );
    }
}
