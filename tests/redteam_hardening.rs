//! Faz 6A: Red-Team Öz-Denetim Paketi (RT-01..RT-07).
//!
//! Savunma amaçlı (defensive) adversarial testler; tümü geçici dizinlerde çalışır, gerçek kullanıcı
//! dosyalarına, kök işlemlere veya ağa dokunmaz. Kalıcılık/imza ve duruş denetimi ayrı
//! (`tests/security_audit.rs`) kapsanır.
#![allow(dead_code)]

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

use std::{
    ffi::OsStr,
    fs, io,
    os::unix::fs::{MetadataExt as _, PermissionsExt as _, symlink},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use cap_std::{
    ambient_authority,
    fs::{Dir, Metadata},
};
use tempfile::TempDir;

use crate::{
    helper_protocol::{
        EraseMode, HelperRoot, MAX_LINE, Peer, Request, authorize, is_apple_name, parse_envelope,
        parse_request, validate_rel,
    },
    scanner::{
        disk_map,
        leftovers::{self, AppIdentity},
        open_verified_chain, open_verified_home, photos,
        selected::SelectedRoot,
        trash_probe,
    },
    tauri_commands::disk_map::Scope,
};

fn accept_metadata(parent: &Dir, name: &OsStr) -> io::Result<Metadata> {
    parent.symlink_metadata(name)
}

// =========================================================================
// RT-01: maccare-helper IPC & Protokol Sertleştirme
// =========================================================================
#[test]
fn rt01_helper_ipc_rejects_malformed_oversize_replay_apple_variants_and_shallow_paths() {
    // Bozuk JSON ve sınır üstü (> MAX_LINE) yük reddi
    assert!(parse_request("{not valid json").is_err());
    let oversized = "a".repeat((MAX_LINE as usize) + 64);
    assert!(parse_request(&oversized).is_err());

    // Tekrarlanan / yanlış nonce (replay) reddi
    let ping_env = r#"{"nonce":"old-nonce","request":{"op":"ping"}}"#;
    assert!(parse_envelope(ping_env, "fresh-nonce").is_err());
    assert!(parse_envelope(ping_env, "old-nonce").is_ok());

    // com.apple* ASCII büyük/küçük harf varyantları reddi
    assert!(is_apple_name(OsStr::new("CoM.ApPlE.Safari")));
    assert!(is_apple_name(OsStr::new("COM.APPLE")));
    assert!(!is_apple_name(OsStr::new("com.example.app")));

    let valid_auth = "00".repeat(32);
    // Sistem kökünde tek bileşenli silme yolu ve com.apple* reddi
    let shallow = format!(
        r#"{{"op":"erase","root":"SystemCaches","rel":"Vendor","dev":1,"ino":2,"mode":"Delete","auth":"{valid_auth}"}}"#
    );
    assert!(parse_request(&shallow).is_err());

    let apple_case = format!(
        r#"{{"op":"erase","root":"SystemCaches","rel":"CoM.ApPlE.foo/bar","dev":1,"ino":2,"mode":"Delete","auth":"{valid_auth}"}}"#
    );
    assert!(parse_request(&apple_case).is_err());

    // Yol çaprazması ve NUL bayt reddi
    assert!(validate_rel("../etc/passwd").is_err());
    assert!(validate_rel("/Library/Caches/a/b").is_err());
    assert!(validate_rel("a/\0b").is_err());

    // Yetkisiz gönderici (admin olmayan veya yanlış yürütülebilir/imza) reddi
    let bad_peer = Peer {
        uid: 502,
        admin: false,
        path: PathBuf::from("/tmp/fake"),
        identifier: Some("com.evil.app".into()),
        signature_valid: true,
    };
    assert!(authorize(&bad_peer).is_err());

    // Geçerli bir Request::Erase şekli hâlâ ayrıştırılabilir
    let ok_erase = format!(
        r#"{{"op":"erase","root":"SystemCaches","rel":"com.vendor.app/cache.db","dev":1,"ino":2,"mode":"Delete","auth":"{valid_auth}"}}"#
    );
    assert!(matches!(
        parse_request(&ok_erase),
        Ok(Request::Erase {
            root: HelperRoot::SystemCaches,
            mode: EraseMode::Delete,
            ..
        })
    ));
}

// =========================================================================
// RT-02: leftovers.rs Bundle-ID Sahteciliği
// =========================================================================
#[test]
fn rt02_leftovers_rejects_non_ascii_short_dotdot_and_vendor_umbrella() {
    let home = TempDir::new().unwrap();
    fs::create_dir_all(home.path().join("Library/Application Support/Google")).unwrap();
    fs::create_dir_all(home.path().join("Library/Caches/com.ev\u{0456}l.app")).unwrap();
    fs::create_dir_all(home.path().join("Library/LaunchAgents")).unwrap();
    fs::write(
        home.path().join("Library/LaunchAgents/com.tricky.plist"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>Program</key><string>/Applications/Legit.app/../../tmp/evil</string>
</dict></plist>"#,
    )
    .unwrap();

    let home_path = home.path().canonicalize().unwrap();
    let home_dir = open_verified_home(&home_path).unwrap();

    // Non-ASCII homoglyph (Kiril 'і') bundle id -> sıfır eşleşme
    let (homoglyph, _) = leftovers::find(
        &home_dir,
        &AppIdentity {
            bundle_id: "com.ev\u{0456}l.app".into(),
            name: "Evil".into(),
            helper_ids: vec![],
        },
        Path::new("/Applications/Evil.app"),
        &|_, _| true, // scanner-only fixture: no user exclusions
    );
    assert!(homoglyph.is_empty());

    // 2 segment altı bundle id -> sıfır eşleşme
    let (short_id, _) = leftovers::find(
        &home_dir,
        &AppIdentity {
            bundle_id: "single".into(),
            name: "Google".into(),
            helper_ids: vec![],
        },
        Path::new("/Applications/Google.app"),
        &|_, _| true, // scanner-only fixture: no user exclusions
    );
    assert!(short_id.is_empty());

    // Paylaşılan üretici adı ("Google") + `..` içeren LaunchAgent Program -> eşleşmemeli
    let (umbrella, _) = leftovers::find(
        &home_dir,
        &AppIdentity {
            bundle_id: "com.legit.unique".into(),
            name: "Google".into(),
            helper_ids: vec![],
        },
        Path::new("/Applications/Legit.app"),
        &|_, _| true, // scanner-only fixture: no user exclusions
    );
    assert!(
        umbrella.is_empty(),
        "üretici şemsiyesi ve '..' içeren plist reddedilmeli: {umbrella:?}"
    );
}

// =========================================================================
// RT-03: cleanup.rs & Harici .Trashes TOCTOU / Symlink Koruması
// =========================================================================
#[test]
fn rt03_trash_probe_rejects_symlink_trashes_and_unsafe_mount_points() {
    let fake_vol = TempDir::new().unwrap();
    let outside = TempDir::new().unwrap();
    let uid = unsafe { libc::geteuid() };

    // .Trashes bir symlink ise verify_volume_trash_at reddetmeli
    symlink(outside.path(), fake_vol.path().join(".Trashes")).unwrap();
    let vol_dir = Dir::open_ambient_dir(fake_vol.path(), ambient_authority()).unwrap();
    let dev = fs::metadata(fake_vol.path()).unwrap().dev();
    assert!(trash_probe::verify_volume_trash_at(&vol_dir, uid, dev).is_err());

    // Güvensiz /Volumes bağlama noktası yolları reddi
    assert!(!trash_probe::is_safe_external_mount_point(Path::new("/")));
    assert!(!trash_probe::is_safe_external_mount_point(Path::new(
        "/Volumes/A/B"
    )));
    assert!(!trash_probe::is_safe_external_mount_point(Path::new(
        "/Volumes/.."
    )));
    assert!(trash_probe::is_safe_external_mount_point(Path::new(
        "/Volumes/Yedek"
    )));
}

// =========================================================================
// RT-04: eraser.rs Ön-Denetim Kaçışı (0555 dizin & nlink > 1 hardlink)
// =========================================================================
#[test]
fn rt04_eraser_preflight_aborts_cleanly_on_readonly_dir_and_hardlink_secure_delete() {
    let tmp = TempDir::new().unwrap();
    let root_path = tmp.path().canonicalize().unwrap();
    let parent_dir = Dir::open_ambient_dir(&root_path, ambient_authority()).unwrap();
    let device = fs::metadata(&root_path).unwrap().dev();

    // 1) İç içe 0555 dizin: hiçbir dosya silinmeden reddedilmeli
    let tree = root_path.join("locked_tree");
    let sub = tree.join("ro_sub");
    fs::create_dir_all(&sub).unwrap();
    fs::write(tree.join("deletable.txt"), b"keep-me").unwrap();
    fs::write(sub.join("inner.txt"), b"locked").unwrap();
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o555)).unwrap();

    let err = eraser::erase(
        &parent_dir,
        OsStr::new("locked_tree"),
        device,
        false,
        accept_metadata,
    )
    .expect_err("0555 alt dizin ön-denetimde reddedilmeli");
    let _ = fs::set_permissions(&sub, fs::Permissions::from_mode(0o755));
    assert!(err.to_string().contains("hiçbir şey silinmedi"));
    assert!(
        tree.join("deletable.txt").exists(),
        "kısmi silme asla olmamalı"
    );

    // 2) Hardlink (nlink > 1) üzerinde SecureDelete reddedilmeli ve veri bozulmamalı
    let orig = root_path.join("orig.dat");
    let link = root_path.join("link.dat");
    fs::write(&orig, b"important-bytes").unwrap();
    fs::hard_link(&orig, &link).unwrap();
    let err_hl = eraser::erase(
        &parent_dir,
        OsStr::new("link.dat"),
        device,
        true,
        accept_metadata,
    )
    .expect_err("nlink > 1 dosya üzerine yazarak silinmemeli");
    assert!(err_hl.to_string().contains("hiçbir şey silinmedi"));
    assert_eq!(fs::read(&orig).unwrap(), b"important-bytes");
}

// =========================================================================
// RT-05: disk_map.rs & Scope Koruma Aşımı (Case-Insensitive + Ancestor)
// =========================================================================
#[test]
fn rt05_disk_map_protection_blocks_case_variants_and_protected_ancestors() {
    assert!(disk_map::is_protected(true, &["LIBRARY".into()]));
    assert!(disk_map::is_protected(
        true,
        &["LiBrArY".into(), "Keychains".into()]
    ));
    assert!(disk_map::is_protected(true, &[".ssh".into()]));

    let home = TempDir::new().unwrap();
    let home_path = home.path().canonicalize().unwrap();
    let (_, home_chain) = open_verified_chain(&home_path).unwrap();
    // Ev dizininin kendi üst klasörü taranırsa ev klasörüne giden ata yol da kilitlidir
    let parent_path = home_path.parent().unwrap();
    let parent_root = SelectedRoot::open(parent_path).unwrap();
    let scope = Scope::locate(&home_chain, &parent_root);
    let home_name = home_path
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(
        scope.is_protected(std::slice::from_ref(&home_name)),
        "ev klasörü üst kökten tarandığında kilitli kalmalı"
    );
    assert!(
        scope.is_protected(&[home_name, "LiBrArY".into()]),
        "case varyantlı ~/Library üst kökten tarandığında kilitli kalmalı"
    );
}

// =========================================================================
// RT-06: photos.rs Kırık/Kesik Görsel ve Symlink Koruması
// =========================================================================
#[test]
fn rt06_photos_scanner_handles_corrupt_files_and_skips_symlinks() {
    let root_tmp = TempDir::new().unwrap();
    let outside = TempDir::new().unwrap();
    fs::write(outside.path().join("secret.png"), b"not-a-png").unwrap();

    // Bozuk PNG ve kesik/sahte HEIC
    fs::write(
        root_tmp.path().join("corrupt.png"),
        b"\x89PNG\r\n\x1a\nbroken",
    )
    .unwrap();
    fs::write(root_tmp.path().join("broken.heic"), b"\x00\x00\x00\x08ftyp").unwrap();
    symlink(
        outside.path().join("secret.png"),
        root_tmp.path().join("link.png"),
    )
    .unwrap();

    let root_path = root_tmp.path().canonicalize().unwrap();
    let selected = SelectedRoot::open(&root_path).unwrap();
    let result = photos::scan(selected, &AtomicBool::new(false), |_| {});

    // Symlink atlanmalı
    assert!(
        !result
            .images
            .iter()
            .any(|p| p.file.relative_path.ends_with("link.png")),
        "symlink fotoğraf taranmamalı"
    );
    // Bozuk PNG paniklemeden error ile dönmeli
    let corrupt = result
        .images
        .iter()
        .find(|p| p.file.relative_path.ends_with("corrupt.png"))
        .expect("corrupt.png okunamayan olarak raporlanmalı");
    assert!(corrupt.error.is_some());
}

// =========================================================================
// RT-07: WebView CSP & XSS Kaçış Denetimi
// =========================================================================
#[test]
fn rt07_webview_csp_and_security_view_escape_html_audit() {
    let tauri_conf = include_str!("../tauri.conf.json");
    let security_js = include_str!("../ui/views-security.js");

    assert!(tauri_conf.contains("script-src 'self'"));
    for bad in ["onclick=", "onerror=", "onload=", "javascript:"] {
        assert!(
            !security_js.contains(bad),
            "views-security.js {bad} içermemeli"
        );
    }
    assert!(
        !security_js.contains("innerHTML"),
        "views-security.js dinamik metni innerHTML ile değil textContent ile yazmalı"
    );
    assert!(
        security_js.contains("textContent"),
        "views-security.js dinamik metinleri textContent ile yazmalı"
    );
}
