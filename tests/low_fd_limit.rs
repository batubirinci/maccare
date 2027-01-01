//! launchd uygulamaları 256 açık dosya yumuşak sınırıyla başlatır (`launchctl limit maxfiles`).
//! Taramalar bu sınırda da eksiksiz olmalı; sınır gerçekten aşılırsa sonuç sessizce eksik
//! kalmamalı. Sınır süreç genelidir: bu yüzden ayrı bir test ikilisi, testler de sırayla çalışır.
#![allow(dead_code)]

use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, atomic::AtomicBool},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[path = "../src/cleanup.rs"]
mod cleanup;
#[path = "../src/eraser.rs"]
mod eraser;
#[path = "../src/helper_protocol.rs"]
mod helper_protocol;
#[path = "../src/model.rs"]
mod model;
#[path = "../src/motion.rs"]
mod motion;
#[path = "../src/open_files.rs"]
mod open_files;
#[path = "../src/persistence.rs"]
mod persistence;
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[path = "../src/startup.rs"]
mod startup;
#[path = "support/mod.rs"]
mod support;
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[path = "../src/tauri_commands/mod.rs"]
mod tauri_commands;
#[path = "../src/theme.rs"]
mod theme;

const LAUNCHD_SOFT_LIMIT: libc::rlim_t = 256;
/// Sınırdan belirgin biçimde çok alt klasör.
const WIDE: usize = 1000;
/// Sınırdan derin tek zincir: yalnız üst klasörler açık tutulsa da sığmaz.
const DEEP: usize = 300;

static TURN: Mutex<()> = Mutex::new(());

fn open_file_limit() -> libc::rlimit {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `limit` bu çağrı boyunca geçerli, yazılabilir bir `rlimit`tir.
    assert_eq!(
        unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &raw mut limit) },
        0
    );
    limit
}

fn set_soft_limit(soft: libc::rlim_t) {
    let mut limit = open_file_limit();
    limit.rlim_cur = soft.min(limit.rlim_max);
    // SAFETY: `limit` yukarıda doldurulan geçerli bir `rlimit`tir; sert sınır değişmez.
    assert_eq!(
        unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &raw const limit) },
        0
    );
}

/// Testin sırası: düzenek bol sınırla kurulur, tarama `set_soft_limit(LAUNCHD_SOFT_LIMIT)` ile koşar.
fn take_turn() -> MutexGuard<'static, ()> {
    let turn = TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    set_soft_limit(4096);
    turn
}

fn temporary_home() -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    (guard, home)
}

fn put(path: &Path, bytes: usize, at: SystemTime) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, vec![7u8; bytes]).unwrap();
    File::open(path)
        .unwrap()
        .set_times(std::fs::FileTimes::new().set_modified(at))
        .unwrap();
}

fn days_ago(now: SystemTime, days: u64) -> SystemTime {
    now.checked_sub(Duration::from_secs(days * 24 * 60 * 60))
        .unwrap_or(UNIX_EPOCH)
}

fn deep_chain() -> PathBuf {
    std::iter::repeat_n("a", DEEP).collect()
}

fn mentions_open_files(issues: &[String]) -> bool {
    issues
        .iter()
        .any(|issue| issue.contains("çok fazla açık dosya"))
}

#[test]
fn project_folders_wider_than_the_limit_are_measured_completely() {
    let _turn = take_turn();
    let (_guard, home) = temporary_home();
    let now = SystemTime::now();
    let old = days_ago(now, 60);
    for package in 0..WIDE {
        let file = format!("Projeler/web/node_modules/p{package}/index.js");
        put(&home.join(file), 64, old);
    }
    put(&home.join("Projeler/web/package.json"), 64, old);
    // On etkin proje: 400 paketten yalnız biri dün değişti; okunamayan bir paket onu gizlerdi.
    for project in 0..10 {
        let dir = home.join(format!("Etkin/proje{project}"));
        put(&dir.join("package.json"), 64, old);
        for package in 0..400 {
            let changed = package == (37 * project + 11) % 400;
            put(
                &dir.join(format!("node_modules/p{package}/index.js")),
                64,
                if changed { days_ago(now, 1) } else { old },
            );
        }
    }

    set_soft_limit(LAUNCHD_SOFT_LIMIT);
    let wide =
        tauri_commands::dev::scan_dev_projects_at(&home, &home.join("Projeler"), 30, now).unwrap();
    let active =
        tauri_commands::dev::scan_dev_projects_at(&home, &home.join("Etkin"), 30, now).unwrap();

    assert_eq!(wide.issues.first(), None);
    assert_eq!(wide.items.len(), 1);
    assert_eq!(wide.items[0].file_count, WIDE as u64);
    assert_eq!(active.issues.first(), None);
    assert_eq!(
        active
            .items
            .iter()
            .map(|item| item.display_path.clone())
            .collect::<Vec<_>>(),
        Vec::<String>::new(),
        "etkin projeler atıl listelenmemeli"
    );
}

/// Yüklü uygulamanın klasörleri dosya dosya okunur (`scanner::scan`).
#[test]
fn quick_scan_lists_every_cache_folder() {
    let _turn = take_turn();
    let (_guard, home) = temporary_home();
    let old = days_ago(SystemTime::now(), 60);
    support::install_app(&home, "Ornek", "com.example");
    for app in 0..WIDE {
        let file = format!("Library/Caches/com.example.app{app}/veri.bin");
        put(&home.join(file), 64, old);
    }

    set_soft_limit(LAUNCHD_SOFT_LIMIT);
    let scan = tauri_commands::quick::start_quick_scan_at(&home).unwrap();

    assert_eq!(scan.issues.first(), None);
    assert_eq!(scan.total_items, WIDE);
    assert!(scan.cache_folders.iter().all(|row| !row.whole));
}

/// `Google` gibi başka ekranın klasörünü de tutan üst klasör, alt klasörleriyle listelenir.
#[test]
fn quick_scan_lists_every_folder_of_a_shared_parent() {
    let _turn = take_turn();
    let (_guard, home) = temporary_home();
    let now = SystemTime::now();
    for product in 0..WIDE {
        let file = format!("Library/Caches/Google/Urun{product}/veri.bin");
        put(&home.join(file), 64, now);
    }

    set_soft_limit(LAUNCHD_SOFT_LIMIT);
    // Bütün klasör, dosyaları konduktan en az bir hafta sonra listelenir.
    let later = now + Duration::from_secs(30 * 24 * 60 * 60);
    let scan = tauri_commands::quick::start_quick_scan_with(
        &home,
        &[],
        later,
        &AtomicBool::new(false),
        |_| {},
    )
    .unwrap();

    assert_eq!(scan.issues.first(), None);
    assert_eq!(
        scan.cache_folders.iter().filter(|row| row.whole).count(),
        WIDE
    );
}

#[test]
fn browser_scan_lists_every_cache_folder() {
    let _turn = take_turn();
    let (_guard, home) = temporary_home();
    let now = SystemTime::now();
    for block in 0..WIDE {
        let file = format!("Library/Caches/Google/Chrome/Default/Cache/blok{block}/veri");
        put(&home.join(file), 64, now);
    }

    set_soft_limit(LAUNCHD_SOFT_LIMIT);
    let scan = scanner::browser::scan(&home, now);

    assert_eq!(scan.issues.first(), None);
    assert_eq!(scan.entries.len(), WIDE);
}

/// Sınır yine de aşılırsa tarama bunu söyler; eksik ölçülen proje atıl diye sunulmaz.
#[test]
fn running_out_of_open_files_is_reported() {
    let _turn = take_turn();
    let (_guard, home) = temporary_home();
    let now = SystemTime::now();
    let old = days_ago(now, 60);
    let deep = deep_chain();
    put(&home.join("Projeler/web/package.json"), 64, old);
    put(
        &home
            .join("Projeler/web/node_modules")
            .join(&deep)
            .join("index.js"),
        64,
        old,
    );
    support::install_app(&home, "Ornek", "com.example");
    for folder in ["com.example", "yedeklerim"] {
        let file = home.join("Library/Caches").join(folder).join(&deep);
        put(&file.join("x"), 64, old);
    }
    put(
        &home
            .join("Library/Caches/Google/Chrome/Default/Cache")
            .join(&deep)
            .join("x"),
        64,
        now,
    );

    set_soft_limit(LAUNCHD_SOFT_LIMIT);
    let projects =
        tauri_commands::dev::scan_dev_projects_at(&home, &home.join("Projeler"), 30, now).unwrap();
    let quick = tauri_commands::quick::start_quick_scan_at(&home).unwrap();
    let browser = scanner::browser::scan(&home, now);

    assert!(
        mentions_open_files(&projects.issues),
        "{:?}",
        projects.issues
    );
    assert!(projects.items.is_empty(), "{:?}", projects.items);
    // İki okuyucu da söyler: uygulamanın klasörü dosya dosya, tanınmayan klasör bütün olarak okunur.
    for folder in ["com.example/a/", "yedeklerim/a/"] {
        let about: Vec<String> = quick
            .issues
            .iter()
            .filter(|issue| issue.contains(folder))
            .cloned()
            .collect();
        assert!(mentions_open_files(&about), "{folder}: {:?}", quick.issues);
    }
    assert!(
        !browser.issues.is_empty(),
        "tarayıcı taraması eksik kaldığını söylemeli"
    );
}

/// Uygulama açılışta yumuşak sınırı yükseltir; daha yüksek bir sınırı düşürmez.
#[test]
fn the_app_raises_its_soft_limit_but_never_lowers_it() {
    let _turn = take_turn();
    set_soft_limit(LAUNCHD_SOFT_LIMIT);
    let hard = open_file_limit().rlim_max;

    open_files::raise_limit().unwrap();
    assert_eq!(
        open_file_limit().rlim_cur,
        open_files::OPEN_MAX.min(hard),
        "sert sınır {hard}"
    );
    assert_eq!(open_file_limit().rlim_max, hard, "sert sınır değişmemeli");

    if hard > open_files::OPEN_MAX {
        set_soft_limit(open_files::OPEN_MAX + 1);
        open_files::raise_limit().unwrap();
        assert_eq!(open_file_limit().rlim_cur, open_files::OPEN_MAX + 1);
    }
}
