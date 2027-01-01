//! JavaScript testleri, Node'un yerleşik test koşucusuyla: saf mantık (`ui/diskmap-logic.js`,
//! `ui/permission-logic.js` …) ve gerçek arayüzde yürütülen akışlar (`tests/js/support/page.mjs`).
//! Node yoksa test KIRMIZI olur; sessiz atlama yoktur.

use std::path::PathBuf;
use std::process::Command;

fn js_test_files() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/js");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|error| panic!("{} okunamadı: {error}", dir.display()))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "mjs"))
        .collect();
    files.sort();
    files
}

/// Kayıt: saf mantık dosyalarının testleri koşulan kümede olmalı (silinirse kırmızı).
#[test]
fn every_logic_module_has_js_tests() {
    let files = js_test_files();
    for name in [
        "band_logic.test.mjs",
        "clean_flows.test.mjs",
        "dev_projects.test.mjs",
        "diskmap_logic.test.mjs",
        "format_logic.test.mjs",
        "permission_logic.test.mjs",
        "scan_logic.test.mjs",
        "settings_logic.test.mjs",
        "startup_logic.test.mjs",
        "stats_logic.test.mjs",
        "theme_boot.test.mjs",
    ] {
        assert!(
            files.iter().any(|path| path.ends_with(name)),
            "tests/js/{name} koşulmalı"
        );
    }
}

#[test]
fn diskmap_logic_js_unit_tests_pass() {
    let files = js_test_files();
    assert!(!files.is_empty(), "tests/js/*.mjs bulunamadı");
    let output = Command::new("node")
        .arg("--test")
        .args(&files)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect(
            "Node.js gerekli: `node --test` başlatılamadı (UI mantık testleri sessizce atlanmaz)",
        );
    assert!(
        output.status.success(),
        "Node testleri başarısız:\n--- stdout ---\n{}\n--- stderr ---\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
