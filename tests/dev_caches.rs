//! Faz 4A: Geliştirici & Paket Önbelleği Merkezi + atıl proje derleme klasörleri
//! (`node_modules`, `target`, `.next`, `.venv`) için yetenek-göreli tarama ve temizlik testleri.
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

use model::{CleanCategory, DisposalMode};
use scanner::{
    ScanConfig,
    roots::{RootKind, SafetyTier},
};

fn canonical_home(guard: &tempfile::TempDir) -> PathBuf {
    guard.path().canonicalize().unwrap()
}

fn set_mtime(path: &Path, at: SystemTime) {
    let file = File::open(path).unwrap();
    file.set_times(std::fs::FileTimes::new().set_modified(at))
        .unwrap();
}

fn days_ago(now: SystemTime, days: u64) -> SystemTime {
    now.checked_sub(Duration::from_secs(days * 24 * 60 * 60))
        .unwrap_or(UNIX_EPOCH)
}

/// Hızlı tarama ile temizlik tek küresel durumu paylaşır: bu testler sırayla çalışır.
static QUICK_STATE: Mutex<()> = Mutex::new(());

fn quick_state() -> MutexGuard<'static, ()> {
    QUICK_STATE
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
}

/// Proje taramalarının yalnız son dördü saklanır: aynı anda çalışan testler birbirinin henüz
/// temizlemediği taramayı düşürürdü.
static PROJECT_STATE: Mutex<()> = Mutex::new(());

fn project_state() -> MutexGuard<'static, ()> {
    PROJECT_STATE
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
}

fn put(path: &Path, bytes: usize, at: SystemTime) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, vec![7u8; bytes]).unwrap();
    set_mtime(path, at);
}

/// Ağaçtaki her dosyanın köke göreli yolu, sıralı.
fn files_under(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.push(path.strip_prefix(root).unwrap().display().to_string());
            }
        }
    }
    found.sort();
    found
}

/// Ekrandaki her şey, bütün önbellek satırları da seçilse neyin gittiği. Saat bir ay ileridir: bütün
/// klasör, dosyaları konduktan ancak bir hafta sonra listelenir.
fn clean_everything(home: &Path) -> tauri_commands::quick::CleanReportDto {
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let scan = tauri_commands::quick::start_quick_scan_with(
        home,
        &[home.join("Applications")],
        SystemTime::now() + Duration::from_secs(30 * 24 * 60 * 60),
        &AtomicBool::new(false),
        |_| {},
    )
    .unwrap();
    let rows: Vec<String> = scan.cache_folders.into_iter().map(|row| row.key).collect();
    tauri_commands::quick::perform_quick_clean_for(
        Some(scan.state_id),
        &["Caches".into(), "Logs".into(), "Development".into()],
        Some(&rows),
        Some(DisposalMode::Trash),
    )
    .unwrap()
}

/// Dağıtılmış sürümlerin arşivi ve dSYM'leri yeniden derlenemez: önbellek değildir.
#[test]
fn xcode_archives_are_never_offered_or_taken_apart() {
    let _state = quick_state();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let old = days_ago(SystemTime::now(), 45);
    let archives = home.join("Library/Developer/Xcode/Archives");
    let archive = archives.join("2026-01-01/MyApp 1.0.xcarchive");
    put(&archive.join("Info.plist"), 512, old);
    put(
        &archive.join("dSYMs/MyApp.app.dSYM/Contents/Resources/DWARF/MyApp"),
        8192,
        old,
    );
    put(
        &home.join("Library/Developer/Xcode/DerivedData/MyApp-abc/index.dat"),
        4096,
        old,
    );
    let before = files_under(&archives);

    let report = clean_everything(&home);

    assert_eq!(
        report.moved_count, 1,
        "yalnız DerivedData gitmeli: {report:?}"
    );
    assert_eq!(files_under(&archives), before, "arşiv parçalanmamalı");
    let again = tauri_commands::quick::start_quick_scan_at(&home).unwrap();
    assert!(
        again
            .dev_roots
            .iter()
            .all(|root| !root.path.contains("Archives")),
        "arşivler temizlik satırı olmamalı: {:?}",
        again.dev_roots
    );
}

/// `~/Library/Caches` içinde de yeniden üretilemeyen veri var: JetBrains Yerel Geçmiş'i sistem
/// klasöründe (`JetBrains/<ürün><sürüm>/LocalHistory`), Poetry sanal ortamları önbellek
/// klasöründe (`pypoetry/virtualenvs`) tutar. Kardeş önbellekler yine temizlenir.
#[test]
fn local_history_and_poetry_environments_are_not_treated_as_cache() {
    let _state = quick_state();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let old = days_ago(SystemTime::now(), 45);
    let caches = home.join("Library/Caches");
    for kept in [
        "JetBrains/IntelliJIdea2026.3/LocalHistory/changes.storageData",
        "JetBrains/PyCharm2026.3/caches/names.dat",
        "pypoetry/virtualenvs/proje-AbCd-py3.13/pyvenv.cfg",
        "pypoetry/virtualenvs/proje-AbCd-py3.13/lib/python3.13/site-packages/yerel/__init__.py",
    ] {
        put(&caches.join(kept), 4096, old);
    }
    let before = files_under(&caches);
    put(
        &caches.join("pypoetry/cache/repositories/pypi/a.whl"),
        4096,
        old,
    );
    let app_cache = caches.join("com.example.app/cache.bin");
    support::own_cache_of(&app_cache);
    put(&app_cache, 4096, old);

    let report = clean_everything(&home);

    assert_eq!(files_under(&caches), before, "{report:?}");
    assert_eq!(
        report.moved_count, 2,
        "kardeş önbellekler temizlenmeli: {report:?}"
    );
}

/// Gradle bir önbellek kaydını klasör olarak doğrular: dosyaları tek tek gidip klasörü kalan kayıt
/// (`metadata.bin` yok) Gradle 8.14 ve 9.2'de derlemeyi durdurur. Gradle bu klasörü kendisi temizler.
#[test]
fn gradle_cache_entries_are_never_taken_apart() {
    let _state = quick_state();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let old = days_ago(SystemTime::now(), 45);
    let gradle = home.join(".gradle/caches");
    for file in [
        "9.2/transforms/0123abcd/metadata.bin",
        "9.2/transforms/0123abcd/transformed/x.jar",
        "modules-2/files-2.1/org.jetbrains.kotlin/kotlin.jar",
    ] {
        put(&gradle.join(file), 4096, old);
    }
    let before = files_under(&gradle);

    let report = clean_everything(&home);

    assert_eq!(files_under(&gradle), before, "{report:?}");
    assert_eq!(report.moved_count, 0, "{report:?}");
}

#[test]
fn every_developer_cache_root_is_scanned_without_double_counting() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let now = SystemTime::now();
    let old = days_ago(now, 45);

    let fixtures: &[(&str, RootKind, SafetyTier)] = &[
        (
            "Library/Caches/Homebrew/downloads/foo.bottle.tar.gz",
            RootKind::DevelopmentHomebrew,
            SafetyTier::Safe,
        ),
        (
            ".npm/_cacache/content-v2/sha512/aa/pkg.tgz",
            RootKind::DevelopmentNpm,
            SafetyTier::Safe,
        ),
        (
            "Library/pnpm/store/v3/files/00/blob",
            RootKind::DevelopmentPnpm,
            SafetyTier::Review,
        ),
        (
            "Library/Caches/Yarn/v6/npm-react/archive.tgz",
            RootKind::DevelopmentYarn,
            SafetyTier::Safe,
        ),
        (
            ".bun/install/cache/lodash@4.17.21.tgz",
            RootKind::DevelopmentBun,
            SafetyTier::Safe,
        ),
        (
            "Library/Caches/pip/wheels/ab/numpy.whl",
            RootKind::DevelopmentPip,
            SafetyTier::Safe,
        ),
        (
            "Library/Caches/uv/archive-v0/xyz/pkg.whl",
            RootKind::DevelopmentUv,
            SafetyTier::Safe,
        ),
        (
            ".cargo/registry/cache/index.crates.io/serde-1.0.crate",
            RootKind::DevelopmentCargoRegistry,
            SafetyTier::Safe,
        ),
        (
            ".cargo/git/db/my-crate/objects/pack.idx",
            RootKind::DevelopmentCargoGit,
            SafetyTier::Review,
        ),
    ];

    for (rel, kind, tier) in fixtures {
        let full = home.join(rel);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(&full, vec![7u8; 4096]).unwrap();
        set_mtime(&full, old);
        assert_eq!(kind.category(), CleanCategory::Development);
        assert_eq!(kind.safety_tier(), *tier);
        assert!(
            !kind.description().is_empty(),
            "{kind:?} Türkçe açıklama taşımalı"
        );
    }

    // Normal bir uygulama önbelleği hâlâ Caches altında gelmeli.
    let regular_cache = home.join("Library/Caches/com.example.app/cache.bin");
    std::fs::create_dir_all(regular_cache.parent().unwrap()).unwrap();
    std::fs::write(&regular_cache, vec![1u8; 2048]).unwrap();
    set_mtime(&regular_cache, old);

    let config = ScanConfig::for_home(home.clone(), Duration::from_secs(7 * 24 * 60 * 60), now);
    let result = scanner::scan(&config, &AtomicBool::new(false), |_| {});

    // Library/Caches/{Homebrew,Yarn,pip,uv} çift sayılmamalı (yalnız Development).
    let cache_candidates: Vec<_> = result
        .candidates
        .iter()
        .filter(|c| c.category == CleanCategory::Caches)
        .collect();
    assert_eq!(
        cache_candidates.len(),
        1,
        "Homebrew/Yarn/pip/uv Caches altında çift sayılmamalı: {cache_candidates:?}"
    );

    let dev_candidates: Vec<_> = result
        .candidates
        .iter()
        .filter(|c| c.category == CleanCategory::Development)
        .collect();
    assert_eq!(
        dev_candidates.len(),
        fixtures.len(),
        "listedeki her geliştirici kökü taranmalı"
    );
    for (_, kind, _) in fixtures {
        assert!(
            dev_candidates.iter().any(|c| c.root == *kind),
            "{kind:?} adaylar içinde olmalı"
        );
    }

    // Tauri DTO özeti her geliştirici kökünü güven katmanıyla listeler.
    let _state = quick_state();
    let dto = tauri_commands::quick::start_quick_scan_at(&home).unwrap();
    assert_eq!(dto.dev_roots.len(), fixtures.len());
    assert!(dto.dev_roots.iter().any(|r| r.safety_tier == "safe"));
    assert!(dto.dev_roots.iter().any(|r| r.safety_tier == "review"));
    for r in &dto.dev_roots {
        assert!(r.total_bytes >= 4096);
        assert!(r.item_count >= 1);
        assert!(!r.safety_label.is_empty());
        assert!(!r.description.is_empty());
    }
}

#[test]
fn developer_cache_roots_respect_age_filter_and_skip_symlinks() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let now = SystemTime::now();

    let brew_dir = home.join("Library/Caches/Homebrew");
    std::fs::create_dir_all(&brew_dir).unwrap();
    let old_file = brew_dir.join("old.tar.gz");
    let fresh_file = brew_dir.join("fresh.tar.gz");
    std::fs::write(&old_file, vec![1u8; 1024]).unwrap();
    std::fs::write(&fresh_file, vec![2u8; 1024]).unwrap();
    set_mtime(&old_file, days_ago(now, 40));
    set_mtime(&fresh_file, now);

    // Kök içindeki sembolik bağ kesinlikle atlanmalı.
    let outside = home.join("secret.txt");
    std::fs::write(&outside, b"do-not-touch").unwrap();
    set_mtime(&outside, days_ago(now, 40));
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, brew_dir.join("linked.tar.gz")).unwrap();

    // Kökün kendisi symlink ise taranmamalı (sorun satırı döner, dışarı çıkmaz).
    let npm_target = home.join("fake-npm");
    std::fs::create_dir_all(&npm_target).unwrap();
    std::fs::write(npm_target.join("a.tgz"), vec![3u8; 512]).unwrap();
    std::fs::create_dir_all(home.join(".npm")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&npm_target, home.join(".npm/_cacache")).unwrap();

    let config = ScanConfig::for_home(home, Duration::from_secs(7 * 24 * 60 * 60), now);
    let result = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    let dev_paths: Vec<_> = result
        .candidates
        .iter()
        .filter(|c| c.category == CleanCategory::Development)
        .map(|c| c.relative_path.to_string_lossy().into_owned())
        .collect();
    assert_eq!(dev_paths, vec!["old.tar.gz"]);
}

#[test]
fn stale_dev_projects_scanner_finds_inactive_artifacts_and_skips_active_projects() {
    let _state = project_state();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let now = SystemTime::now();
    let old = days_ago(now, 60);

    let workspace = home.join("Projeler");
    // 1) Atıl JS projesi (node_modules + .next 60 gün eski)
    let stale_web = workspace.join("eski-web");
    std::fs::create_dir_all(stale_web.join("node_modules/react")).unwrap();
    std::fs::create_dir_all(stale_web.join(".next/cache")).unwrap();
    let pkg = stale_web.join("package.json");
    let react = stale_web.join("node_modules/react/index.js");
    let next_file = stale_web.join(".next/cache/chunk.js");
    std::fs::write(&pkg, b"{}").unwrap();
    std::fs::write(&react, vec![1u8; 8192]).unwrap();
    std::fs::write(&next_file, vec![2u8; 4096]).unwrap();
    set_mtime(&pkg, old);
    set_mtime(&react, old);
    set_mtime(&next_file, old);

    // 2) Atıl Rust projesi (target 60 gün eski)
    let stale_rust = workspace.join("eski-rust");
    std::fs::create_dir_all(stale_rust.join("target/debug")).unwrap();
    let cargo_toml = stale_rust.join("Cargo.toml");
    let rlib = stale_rust.join("target/debug/libapp.rlib");
    std::fs::write(&cargo_toml, b"[package]").unwrap();
    std::fs::write(&rlib, vec![3u8; 16384]).unwrap();
    set_mtime(&cargo_toml, old);
    set_mtime(&rlib, old);

    // 3) Atıl Python projesi (.venv 60 gün eski)
    let stale_py = workspace.join("eski-py");
    std::fs::create_dir_all(stale_py.join(".venv/lib")).unwrap();
    let py_file = stale_py.join(".venv/lib/site.py");
    std::fs::write(&py_file, vec![4u8; 4096]).unwrap();
    set_mtime(&py_file, old);
    put(&stale_py.join(".venv/pyvenv.cfg"), 64, old);

    // 4) Aktif proje: node_modules 60 gün eski ama package.json bugün değişmiş!
    let active_proj = workspace.join("aktif-proje");
    std::fs::create_dir_all(active_proj.join("node_modules/pkg")).unwrap();
    let active_dep = active_proj.join("node_modules/pkg/index.js");
    let active_pkg = active_proj.join("package.json");
    std::fs::write(&active_dep, vec![5u8; 8192]).unwrap();
    std::fs::write(&active_pkg, b"{\"name\":\"aktif\"}").unwrap();
    set_mtime(&active_dep, old);
    set_mtime(&active_pkg, now);

    // 5) Symlink node_modules kesinlikle atlanmalı
    let linked_proj = workspace.join("bag-proje");
    let target_outside = home.join("dokunma-klasor");
    std::fs::create_dir_all(&linked_proj).unwrap();
    std::fs::create_dir_all(&target_outside).unwrap();
    let outside_file = target_outside.join("data.bin");
    std::fs::write(&outside_file, vec![9u8; 4096]).unwrap();
    set_mtime(&outside_file, old);
    #[cfg(unix)]
    std::os::unix::fs::symlink(&target_outside, linked_proj.join("node_modules")).unwrap();

    let scan = tauri_commands::dev::scan_dev_projects_at(&home, &workspace, 30, now).unwrap();
    let found_paths: Vec<String> = scan
        .items
        .iter()
        .map(|item| item.segments.join("/"))
        .collect();
    assert_eq!(found_paths.len(), 4, "bulunanlar: {found_paths:?}");
    assert!(found_paths.contains(&"eski-web/node_modules".to_string()));
    assert!(found_paths.contains(&"eski-web/.next".to_string()));
    assert!(found_paths.contains(&"eski-rust/target".to_string()));
    assert!(found_paths.contains(&"eski-py/.venv".to_string()));
    assert!(
        !found_paths.iter().any(|p| p.contains("aktif-proje")),
        "aktif proje atıl olarak listelenmemeli: {found_paths:?}"
    );
    assert!(
        !found_paths.iter().any(|p| p.contains("bag-proje")),
        "symlink node_modules atlanmalı: {found_paths:?}"
    );

    // Seçilen atıl dizini kalıcı silme (veya Çöp Sepeti) ile temizle; diğerleri yerinde kalır.
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let report = tauri_commands::dev::clean_dev_projects_at(
        scan.state_id,
        vec![vec!["eski-rust".into(), "target".into()]],
        Some(DisposalMode::Delete),
    )
    .unwrap();
    assert_eq!(report.moved_count, 1);
    assert_eq!(report.failed_count, 0);
    assert!(!stale_rust.join("target").exists());
    assert!(stale_rust.join("Cargo.toml").exists());
    assert!(stale_web.join("node_modules").exists());
    assert!(target_outside.join("data.bin").exists());
}

#[test]
fn stale_dev_projects_scanner_rejects_protected_home_trees() {
    let _state = project_state();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let now = SystemTime::now();
    let library_proj = home.join("Library/MyHiddenProj");
    std::fs::create_dir_all(library_proj.join("node_modules")).unwrap();
    let old_file = library_proj.join("node_modules/a.js");
    std::fs::write(&old_file, vec![1u8; 4096]).unwrap();
    set_mtime(&old_file, days_ago(now, 60));

    let err = tauri_commands::dev::scan_dev_projects_at(&home, &library_proj, 30, now)
        .expect_err("~/Library altındaki klasör proje taramasında reddedilmeli");
    assert!(
        err.contains("korunan") || err.contains("Korunan"),
        "Türkçe koruma açıklaması bekleniyordu: {err}"
    );
}

/// Taramanın listelediği klasörler, sıralı.
fn idle_folders(scan: &tauri_commands::dev::DevProjectsScanDto) -> Vec<String> {
    let mut paths: Vec<String> = scan
        .items
        .iter()
        .map(|item| item.segments.join("/"))
        .collect();
    paths.sort();
    paths
}

/// Ad tek başına kanıt değildir: içinde yalnız belge olan bir `target` "Rust target" diye listeleniyordu.
#[test]
fn a_build_folder_needs_the_marker_of_the_tool_that_made_it() {
    let _state = project_state();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let now = SystemTime::now();
    let old = days_ago(now, 60);
    let root = home.join("Projeler");
    for file in [
        // Kullanıcının kendi klasörleri: yalnız adları benziyor.
        "tez/target/rapor.docx",
        "notlar/node_modules/okuma-listesi.txt",
        "notlar/node_modules/paket/package.json",
        "notlar/node_modules/paket/node_modules/alt/index.js",
        "arsiv/.next/fikirler.txt",
        "py-notlar/.venv/notlar.txt",
        // Aracın kendi işaretini taşıyanlar.
        "rust/Cargo.toml",
        "rust/target/debug/app",
        "ortak/target/CACHEDIR.TAG",
        "ortak/target/debug/app",
        "web/package.json",
        "web/node_modules/react/index.js",
        "web/.next/cache/a.js",
        "py/.venv/pyvenv.cfg",
        "py/.venv/lib/site.py",
    ] {
        put(&root.join(file), 4096, old);
    }
    // İşaret gerçek bir dosya olmalı: aynı adlı klasör ya da bağlantı kanıt sayılmaz.
    put(&root.join("klasor-isaret/target/rapor.docx"), 4096, old);
    std::fs::create_dir(root.join("klasor-isaret/Cargo.toml")).unwrap();
    put(&root.join("bag-isaret/target/rapor.docx"), 4096, old);
    std::os::unix::fs::symlink(
        root.join("rust/Cargo.toml"),
        root.join("bag-isaret/Cargo.toml"),
    )
    .unwrap();

    let scan = tauri_commands::dev::scan_dev_projects_at(&home, &root, 30, now).unwrap();

    assert_eq!(
        idle_folders(&scan),
        [
            "ortak/target",
            "py/.venv",
            "rust/target",
            "web/.next",
            "web/node_modules",
        ],
        "{:?}",
        scan.issues
    );
}

/// Gerçek bir `target` içindeki, Cargo'nun oluşturmadığı klasörler ve dosyalar adıyla bildirilir.
#[test]
fn content_cargo_did_not_create_in_a_target_folder_is_named() {
    let _state = project_state();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let now = SystemTime::now();
    let old = days_ago(now, 60);
    let project = home.join("Projeler/arac");
    for file in [
        "Cargo.toml",
        "target/CACHEDIR.TAG",
        "target/.rustc_info.json",
        "target/debug/.cargo-lock",
        "target/debug/arac",
        "target/release/arac",
        "target/doc/arac/index.html",
        "target/package/arac-1.0.0.crate",
        "target/tmp/gecici.bin",
        "target/cargo-timings/cargo-timing.html",
        // Özel profil ve `--target` derlemesi: profil klasörü `.cargo-lock` taşır.
        "target/dagitim/.cargo-lock",
        "target/aarch64-apple-darwin/release/.cargo-lock",
        // Cargo'nun işi değil.
        "target/deney-sonuclari/olcum.csv",
        "target/rapor.docx",
    ] {
        put(&project.join(file), 4096, old);
    }
    put(&home.join("Projeler/temiz/Cargo.toml"), 64, old);
    put(&home.join("Projeler/temiz/target/debug/app"), 4096, old);

    let scan =
        tauri_commands::dev::scan_dev_projects_at(&home, &home.join("Projeler"), 30, now).unwrap();

    let unknown = |path: &str| {
        let item = scan
            .items
            .iter()
            .find(|item| item.display_path == path)
            .unwrap_or_else(|| panic!("{path} listelenmeli: {:?}", idle_folders(&scan)));
        serde_json::to_value(item).unwrap()["unknownEntries"].clone()
    };
    assert_eq!(
        unknown("arac/target"),
        serde_json::json!(["deney-sonuclari", "rapor.docx"])
    );
    assert_eq!(unknown("temiz/target"), serde_json::json!([]));
}

/// Bugün dokunulan proje, değişiklik ne kadar derinde olursa olsun atıl değildir.
#[test]
fn a_project_used_today_is_never_listed_as_idle() {
    let _state = project_state();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let now = SystemTime::now();
    let old = days_ago(now, 60);
    let root = home.join("Projeler");
    let project = |name: &str, extra: &[(&str, SystemTime)]| {
        let dir = root.join(name);
        put(&dir.join("package.json"), 64, old);
        put(&dir.join("node_modules/react/index.js"), 4096, old);
        put(&dir.join("src/index.tsx"), 64, old);
        for (file, at) in extra {
            put(&dir.join(file), 64, *at);
        }
    };
    project("bilesen", &[("src/components/Button.tsx", now)]);
    project(
        "cok-derin",
        &[("src/main/java/com/firma/urun/modul/ekran/Ana.java", now)],
    );
    project("git-index", &[(".git/index", now), (".git/logs/HEAD", old)]);
    project("git-log", &[(".git/index", old), (".git/logs/HEAD", now)]);
    // Tek depoda birden çok proje: depo bugün kullanıldıysa içindeki paketler de kullanımda.
    put(&root.join("depo/.git/index"), 64, now);
    project("depo/packages/paylasilan", &[]);
    // Paketin ve gizli klasörün içi aranmaz ama oradaki değişiklik de kullanımdır.
    project(
        "paketli",
        &[("Vendor/Motor.framework/Headers/motor.h", now)],
    );
    project("gizli", &[(".storybook/main.ts", now)]);
    // Bugün derlenen proje bağımlılıklarını da kullanıyor.
    project("derlenen", &[(".next/server/app.js", now)]);
    // Gerçekten atıl: arka plan `git fetch`i etkinlik değildir.
    project(
        "atil",
        &[
            (".git/index", old),
            (".git/logs/HEAD", old),
            (".git/FETCH_HEAD", now),
        ],
    );
    // Kendi deposu atıl olan proje, dıştaki etkin deponun etkinliğini devralmaz.
    project("depo/eski-kopya", &[(".git/index", old)]);

    let scan = tauri_commands::dev::scan_dev_projects_at(&home, &root, 30, now).unwrap();

    assert_eq!(
        idle_folders(&scan),
        ["atil/node_modules", "depo/eski-kopya/node_modules"],
        "{:?}",
        scan.issues
    );
    assert!(scan.items.iter().all(|item| item.inactive_days == 60));
}

/// Tarama ile onay arasında proje kullanılabilir: yaş taşımadan hemen önce yeniden denetlenir.
#[test]
fn a_project_used_after_the_scan_is_not_cleaned() {
    let _state = project_state();
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    std::fs::create_dir(home.join(".Trash")).unwrap();
    let now = SystemTime::now();
    let old = days_ago(now, 60);
    let root = home.join("Projeler");
    for name in ["kullanilan", "eklenen", "atil"] {
        put(&root.join(name).join("Cargo.toml"), 64, old);
        put(&root.join(name).join("target/debug/app"), 4096, old);
    }
    put(&root.join("kullanilan/src/a/b/c.rs"), 64, old);
    put(&home.join("tasinan/olcum.csv"), 4096, old);

    let scan = tauri_commands::dev::scan_dev_projects_at(&home, &root, 30, now).unwrap();
    assert_eq!(scan.items.len(), 3, "{scan:?}");
    // Kullanıcı onay penceresi açıkken dosya düzenledi; başka bir `target` içine eski tarihli
    // klasör taşıdı (taşıma dosya tarihini değiştirmez; onayda adı yazmıyordu).
    put(&root.join("kullanilan/src/a/b/c.rs"), 64, SystemTime::now());
    std::fs::rename(
        home.join("tasinan"),
        root.join("eklenen/target/deney-sonuclari"),
    )
    .unwrap();

    let report = tauri_commands::dev::clean_dev_projects_at(
        scan.state_id,
        scan.items
            .iter()
            .map(|item| item.segments.clone())
            .collect(),
        Some(DisposalMode::Trash),
    )
    .unwrap();

    assert!(root.join("kullanilan/target/debug/app").exists());
    assert!(
        root.join("eklenen/target/deney-sonuclari/olcum.csv")
            .exists()
    );
    assert!(!root.join("atil/target").exists());
    assert_eq!(
        (report.moved_count, report.failed_count),
        (1, 2),
        "{report:?}"
    );
    let issue = |path: &str| {
        report
            .issues
            .iter()
            .find(|issue| issue.starts_with(path))
            .unwrap_or_else(|| panic!("{path} için neden yazılmalı: {:?}", report.issues))
    };
    assert!(issue("kullanilan/target").contains("taramadan sonra"));
    assert!(issue("eklenen/target").contains("deney-sonuclari"));
}

/// Okunamayan bir klasör projenin etkinliğini gizleyebilir: atıl denmez, nedeni yazılır.
#[test]
fn a_project_that_cannot_be_read_completely_is_reported_and_not_listed() {
    let _state = project_state();
    use std::os::unix::fs::PermissionsExt;
    let guard = tempfile::tempdir().unwrap();
    let home = canonical_home(&guard);
    let now = SystemTime::now();
    let old = days_ago(now, 60);
    let root = home.join("Projeler");
    for name in ["kilitli-paket", "kilitli-kaynak", "atil"] {
        put(&root.join(name).join("package.json"), 64, old);
        put(&root.join(name).join("node_modules/a/index.js"), 4096, old);
    }
    let locked = [
        root.join("kilitli-paket/node_modules/gizli"),
        root.join("kilitli-kaynak/src/gizli"),
    ];
    for dir in &locked {
        put(&dir.join("index.js"), 64, now);
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o000)).unwrap();
    }

    let scan = tauri_commands::dev::scan_dev_projects_at(&home, &root, 30, now);

    for dir in &locked {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let scan = scan.unwrap();
    assert_eq!(idle_folders(&scan), ["atil/node_modules"]);
    for path in [
        "kilitli-paket/node_modules/gizli",
        "kilitli-kaynak/src/gizli",
    ] {
        assert!(
            scan.issues.iter().any(|issue| issue.contains(path)),
            "{path} bildirilmeli: {:?}",
            scan.issues
        );
    }
}
