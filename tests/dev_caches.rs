//! Faz 4A: Geliştirici & Paket Önbelleği Merkezi + atıl proje derleme klasörleri
//! (`node_modules`, `target`, `.next`, `.venv`) için yetenek-göreli tarama ve temizlik testleri.
#![allow(dead_code)]

use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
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

#[test]
fn all_eleven_new_developer_cache_roots_are_scanned_without_double_counting() {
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
        (
            ".gradle/caches/modules-2/files-2.1/kotlin.jar",
            RootKind::DevelopmentGradle,
            SafetyTier::Review,
        ),
        (
            "Library/Developer/Xcode/Archives/2026-01-01/MyApp.xcarchive/Info.plist",
            RootKind::DevelopmentXcodeArchives,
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
        "tüm 11 yeni geliştirici kökü taranmalı"
    );
    for (_, kind, _) in fixtures {
        assert!(
            dev_candidates.iter().any(|c| c.root == *kind),
            "{kind:?} adaylar içinde olmalı"
        );
    }

    // Tauri DTO özeti her geliştirici kökünü güven katmanıyla listeler.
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
