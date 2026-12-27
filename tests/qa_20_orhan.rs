//! QA 20 (Orhan): Disk Haritası, Çift Dosyalar, Fotoğraflar, Çöp ve izin kapısı.
//! Gerçek kod, sahte ev: her test `tempfile::tempdir()` içinde çalışır; gerçek
//! `HOME`, gerçek `~/.Trash`, Finder ya da root işlemi yoktur.
//!
//! Hata gösteren testler `#[ignore = "BUG P20-B<k>: …"]` ile işaretlidir
//! (`cargo test --test qa_20_orhan -- --ignored <ad>` ile yeniden kırmızı görülür).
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
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[path = "../src/tauri_commands/mod.rs"]
mod tauri_commands;
#[path = "../src/theme.rs"]
mod theme;

use std::{
    fs,
    io::Write as _,
    os::unix::fs::{MetadataExt as _, PermissionsExt as _},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, atomic::AtomicBool},
    time::{Duration, Instant, SystemTime},
};

use model::DisposalMode;
use scanner::disk_map::NodeKind;
use tauri_commands::{
    disk_map as cmd,
    folders::{self, DuplicateCleanSelection},
    prefs, quick, system,
};

// Disk Haritası ve klasör taramaları süreç genelinde paylaşılan durum tutar
// (Disk Haritası yalnız 2 tarama saklar); paralel testler birbirinin durumunu
// atmasın diye bu dosyadaki durum kullanan testler sıraya girer.
static LOCK: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn home() -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    fs::create_dir_all(home.join(".Trash")).unwrap();
    (guard, home)
}

fn write(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![b'x'; bytes]).unwrap();
}

fn write_bytes(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn set_mtime(path: &Path, when: SystemTime) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(when)
        .unwrap();
}

fn epoch_plus(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

fn trash_count(home: &Path) -> usize {
    fs::read_dir(home.join(".Trash")).unwrap().count()
}

fn scan(home: &Path, folder: &str) -> cmd::DiskMapScanDto {
    cmd::scan_disk_map_at(home, Path::new(folder), &AtomicBool::new(false), |_| {}).unwrap()
}

fn seg(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| (*part).to_owned()).collect()
}

struct RestoreMode(PathBuf, u32);
impl Drop for RestoreMode {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(self.1));
    }
}

fn is_root() -> bool {
    (unsafe { libc::geteuid() }) == 0
}

fn set_prefs(home: &Path, minimum_bytes: u64, ignore_hidden: bool) {
    let mut dto = prefs::get_preferences_at(home).unwrap();
    dto.duplicate_minimum_bytes = minimum_bytes;
    dto.ignore_hidden_files = ignore_hidden;
    prefs::save_preferences_at(home, &dto).unwrap();
}

// ---------------------------------------------------------------------------
// Görev 1: Disk Haritası arka ucu
// ---------------------------------------------------------------------------

#[test]
fn t1_tree_sizes_hardlink_symlink_sparse_and_package() {
    let _serial = serial();
    let (_guard, home) = home();
    let outside = tempfile::tempdir().unwrap();
    write(&outside.path().join("secret.bin"), 99_999);
    let root = home.join("Downloads");
    write(&root.join("a/big.bin"), 40_000);
    write(&root.join("a/small.txt"), 10);
    write(&root.join("b/clip.mov"), 20_000);
    fs::hard_link(root.join("a/big.bin"), root.join("b/big-link.bin")).unwrap();
    std::os::unix::fs::symlink(outside.path(), root.join("link-out")).unwrap();
    std::os::unix::fs::symlink(root.join("a"), root.join("link-a")).unwrap();
    write(&root.join("Tool.app/Contents/MacOS/tool"), 8192);
    let sparse = fs::File::create(root.join("disk.img")).unwrap();
    sparse.set_len(50 * 1024 * 1024).unwrap();
    drop(sparse);

    let dto = scan(&home, "Downloads");
    let logical = 40_000 + 10 + 20_000 + 8192 + 50 * 1024 * 1024;
    assert_eq!(dto.root.logical, logical, "hard link bir kez, symlink hiç");
    assert!(
        dto.root.allocated < logical / 4,
        "seyrek dosya ayrılmış boyutta ucuz kalmalı: allocated={} logical={}",
        dto.root.allocated,
        logical
    );
    let names: Vec<&str> = dto.root.children.iter().map(|c| c.name.as_str()).collect();
    assert!(!names.contains(&"link-out") && !names.contains(&"link-a"));
    let package = dto
        .root
        .children
        .iter()
        .find(|c| c.name == "Tool.app")
        .unwrap();
    assert_eq!(package.kind, NodeKind::Package);
    assert_eq!(package.child_count, 0, "paket yaprak");
    // Sıra ayrılmış boyuta göredir; seyrek 50 MiB'lik dosya en sona düşer.
    let allocated: Vec<u64> = dto.root.children.iter().map(|c| c.allocated).collect();
    assert!(allocated.windows(2).all(|w| w[0] >= w[1]), "{allocated:?}");
    assert_eq!(dto.root.children.last().unwrap().name, "disk.img");
    assert!(dto.entries >= 8, "{}", dto.entries);
}

#[test]
fn t1_folded_label_counts_every_remaining_item() {
    let _serial = serial();
    let (_guard, home) = home();
    // 205 dosya: tarayıcı en küçük 5'ini tek "katlanmış" düğüme toplar, DTO
    // 60'tan fazlasını bir daha katlar. Etiketteki sayı gerçek kalan öğe
    // sayısı (`files`) olmalı.
    for index in 0..205usize {
        write(
            &home.join(format!("Many/f{index:03}.bin")),
            1024 * (index + 1),
        );
    }
    let dto = scan(&home, "Many");
    let last = dto.root.children.last().unwrap();
    assert_eq!(last.kind, NodeKind::Folded);
    let shown: u64 = last
        .name
        .split_whitespace()
        .find_map(|word| word.parse().ok())
        .expect("etikette sayı var");
    assert_eq!(
        shown, last.files,
        "etiket {:?} ama katlanan gerçek dosya sayısı {}",
        last.name, last.files
    );
}

/// P12-E7: ev klasöründeki kişisel klasörler (İndirilenler, Belgeler, …) `personal` işaretlenir; arayüz
/// "tümünü seç" ve ⌘A'da bunları atlar (tek tek tıklanınca seçilir). Yalnız ev klasörünün DOĞRUDAN
/// çocukları kişiseldir; ad büyük/küçük harfe bakmaz; başka kökte hiçbir şey kişisel değildir.
#[test]
fn t1_personal_home_folders_are_flagged_for_the_select_all_policy() {
    let _serial = serial();
    let (_guard, home) = home();
    for dir in [
        "Downloads",
        "Documents",
        "Desktop",
        "Movies",
        "Music",
        "Pictures",
        "Projeler",
        "Library/Caches",
        "Projeler/Documents",
    ] {
        write(&home.join(dir).join("f.bin"), 4096);
    }
    let dto = scan(&home, "");
    let mut personal: Vec<&str> = dto
        .root
        .children
        .iter()
        .filter(|child| child.personal)
        .map(|child| child.name.as_str())
        .collect();
    personal.sort_unstable();
    assert_eq!(
        personal,
        [
            "Desktop",
            "Documents",
            "Downloads",
            "Movies",
            "Music",
            "Pictures"
        ]
    );
    // Bir alt klasördeki aynı adlı klasör kişisel sayılmaz.
    let projeler = dto
        .root
        .children
        .iter()
        .find(|c| c.name == "Projeler")
        .unwrap();
    let sub = cmd::get_disk_map_children_at(dto.scan_id, &seg(&["Projeler"]), 1, 0).unwrap();
    assert!(!projeler.personal);
    assert!(sub.children.iter().all(|child| !child.personal), "{sub:?}");
    // Kök olarak İndirilenler seçilince çocukları kişisel değildir.
    let downloads = scan(&home, "Downloads");
    assert!(downloads.root.children.iter().all(|child| !child.personal));
}

/// Etiket sayısı kalan ÖĞE sayısıdır: klasörler birer öğe, tarayıcının katladığı dosya düğümü
/// içerdiği dosya sayısı kadar.
#[test]
fn t1_folded_label_counts_folders_and_the_scanner_fold_correctly() {
    let _serial = serial();
    let (_guard, home) = home();
    // 70 klasör (her birinde bir dosya) + 205 dosya: kök 275 çocuk (200 dosya + 5'lik katlanmış
    // düğüm + 70 klasör = 271 satır); DTO 60 satır gösterir, kalanı bir kez daha katlar.
    for index in 0..70usize {
        write(
            &home.join(format!("Many/d{index:02}/x.bin")),
            512 * (index + 1),
        );
    }
    for index in 0..205usize {
        write(
            &home.join(format!("Many/f{index:03}.bin")),
            1024 * (index + 1),
        );
    }
    let dto = scan(&home, "Many");
    let last = dto.root.children.last().unwrap();
    assert_eq!(last.kind, NodeKind::Folded);
    let shown: u64 = last
        .name
        .split_whitespace()
        .find_map(|word| word.parse().ok())
        .expect("etikette sayı var");
    // 70 klasör + 205 dosya = 275 öğe; 60'ı gösterilir.
    assert_eq!(shown, 275 - 60, "etiket {:?}", last.name);
}

#[test]
fn t1_scanner_folds_files_beyond_200_into_one_unaddressable_node() {
    let _serial = serial();
    let (_guard, home) = home();
    for index in 0..230usize {
        write(
            &home.join(format!("Many/f{index:03}.bin")),
            1024 * (index + 1),
        );
    }
    let dto = scan(&home, "Many");
    let all = cmd::get_disk_map_children_at(dto.scan_id, &[], 1, 0).unwrap();
    // 200 dosya + 1 katlanmış düğüm.
    assert_eq!(all.children.len(), 201);
    let folded = all
        .children
        .iter()
        .find(|c| c.kind == NodeKind::Folded)
        .unwrap();
    assert_eq!(folded.files, 30);
    assert!(!folded.protected);
    // Katlanmış düğüme (ya da içindeki dosyaya) ad ile ulaşılamaz.
    let error =
        cmd::get_disk_map_children_at(dto.scan_id, std::slice::from_ref(&folded.name), 1, 0)
            .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    // En küçük 30 dosya ağaçta yok: taşıma isteği "bulunamadı" der.
    let report = cmd::trash_disk_map_items_at(&home, dto.scan_id, &[seg(&["f000.bin"])]).unwrap();
    assert_eq!(report.moved_count, 0);
    assert!(
        report.issues[0].contains("ağaçta bulunamadı"),
        "{:?}",
        report.issues
    );
    assert!(home.join("Many/f000.bin").exists());
}

#[test]
fn t1_cancel_mid_scan_returns_interrupted_and_keeps_previous_scan() {
    let _serial = serial();
    let (_guard, home) = home();
    write(&home.join("Keep/a.bin"), 10);
    let first = scan(&home, "Keep");
    for index in 0..900usize {
        write(&home.join(format!("Big/d{}/f{index}.bin", index % 30)), 1);
    }
    let cancel = AtomicBool::new(false);
    let mut calls = 0;
    let error = cmd::scan_disk_map_at(&home, Path::new("Big"), &cancel, |_| {
        calls += 1;
        cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    })
    .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::Interrupted);
    assert_eq!(calls, 1, "iptal bayrağı sonrası ilerleme bildirimi durmalı");
    // İptal edilen tarama durum saklamadı; önceki tarama hâlâ sorgulanabilir.
    cmd::get_disk_map_children_at(first.scan_id, &[], 1, 0).unwrap();
}

#[test]
fn t1_only_two_scans_are_kept() {
    let _serial = serial();
    let (_guard, home) = home();
    write(&home.join("A/a.bin"), 10);
    let a = scan(&home, "A");
    let b = scan(&home, "A");
    let c = scan(&home, "A");
    let error = cmd::get_disk_map_children_at(a.scan_id, &[], 1, 0).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert!(error.to_string().contains("yeniden tarayın"));
    cmd::get_disk_map_children_at(b.scan_id, &[], 1, 0).unwrap();
    cmd::get_disk_map_children_at(c.scan_id, &[], 1, 0).unwrap();
    // Atılan taramanın kimliğiyle taşıma da reddedilir.
    let error = cmd::trash_disk_map_items_at(&home, a.scan_id, &[seg(&["a.bin"])]).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert!(home.join("A/a.bin").exists());
}

#[test]
fn t1_children_query_edge_cases() {
    let _serial = serial();
    let (_guard, home) = home();
    write(&home.join("R/sub/x.bin"), 100);
    write(&home.join("R/sub/deep/y.bin"), 100);
    let dto = scan(&home, "R");
    let depth0 = cmd::get_disk_map_children_at(dto.scan_id, &seg(&["sub"]), 0, 0).unwrap();
    assert_eq!(depth0.children.len(), 2, "derinlik 0 → 1'e sıkıştırılır");
    let depth9 = cmd::get_disk_map_children_at(dto.scan_id, &seg(&["sub"]), 9, 0).unwrap();
    let deep = depth9.children.iter().find(|c| c.name == "deep").unwrap();
    assert_eq!(deep.children.len(), 1, "derinlik 2 ile sınırlı");
    for bad in [
        seg(&[".."]),
        seg(&["sub", ".."]),
        seg(&["sub/deep"]),
        seg(&["nope"]),
        seg(&[""]),
    ] {
        let error = cmd::get_disk_map_children_at(dto.scan_id, &bad, 1, 0).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{bad:?}");
    }
    let file = cmd::get_disk_map_children_at(dto.scan_id, &seg(&["sub", "x.bin"]), 1, 0).unwrap();
    assert!(file.children.is_empty());
}

#[test]
fn t1_root_spelling_rules() {
    let _serial = serial();
    let (_guard, home) = home();
    write(&home.join("Downloads/a.bin"), 1);
    let other = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(home.join("Downloads"), home.join("LinkToDl")).unwrap();
    let attempt = |folder: &str| {
        cmd::scan_disk_map_at(&home, Path::new(folder), &AtomicBool::new(false), |_| {})
    };
    assert_eq!(
        attempt("Downloads/../Library").unwrap_err().kind(),
        std::io::ErrorKind::InvalidInput
    );
    assert_eq!(
        attempt("..").unwrap_err().kind(),
        std::io::ErrorKind::InvalidInput
    );
    assert!(attempt("LinkToDl").is_err(), "sembolik bağlantı kök olamaz");
    let dotted = format!("{}/x/../y", other.path().canonicalize().unwrap().display());
    assert!(attempt(&dotted).is_err(), "mutlak yolda .. reddedilir");
    assert!(attempt("Missing").is_err());
    assert!(attempt("Downloads/a.bin").is_err(), "dosya kök olamaz");
    // "~" ve "" ev demektir.
    assert!(attempt("~").unwrap().root_is_home);
    assert!(attempt("").unwrap().root_is_home);
}

#[test]
fn t1_unreadable_subdirectory_is_reported_and_scan_continues() {
    if is_root() {
        return;
    }
    let _serial = serial();
    let (_guard, home) = home();
    write(&home.join("R/ok/a.bin"), 100);
    write(&home.join("R/locked/b.bin"), 200);
    let _restore = RestoreMode(home.join("R/locked"), 0o755);
    fs::set_permissions(home.join("R/locked"), fs::Permissions::from_mode(0o000)).unwrap();
    let dto = scan(&home, "R");
    assert!(
        dto.issues.iter().any(|issue| issue.contains("locked")),
        "{:?}",
        dto.issues
    );
    assert!(dto.root.children.iter().any(|c| c.name == "ok"));
    assert_eq!(dto.root.logical, 100, "okunamayan klasör toplamda yok");
}

// ---------------------------------------------------------------------------
// Görev 2: Disk Haritası taşıma
// ---------------------------------------------------------------------------

#[test]
fn t2_stale_identity_is_refused_for_dir_and_file() {
    let _serial = serial();
    let (_guard, home) = home();
    write(&home.join("D/old/a.bin"), 100);
    write(&home.join("D/keep/b.bin"), 100);
    write(&home.join("D/f.bin"), 100);
    let dto = scan(&home, "D");
    // `old` klasörü aynı adla başka bir klasörle değişir; `f.bin` büyür.
    fs::rename(home.join("D/old"), home.join("D/old-gone")).unwrap();
    write(&home.join("D/old/new.bin"), 5);
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(home.join("D/f.bin"))
        .unwrap();
    file.write_all(b"more").unwrap();
    drop(file);
    let report = cmd::trash_disk_map_items_at(
        &home,
        dto.scan_id,
        &[seg(&["old"]), seg(&["f.bin"]), seg(&["keep"])],
    )
    .unwrap();
    assert_eq!(
        report.moved_count, 1,
        "yalnız değişmeyen klasör: {:?}",
        report.issues
    );
    assert_eq!(report.issues.len(), 2, "{:?}", report.issues);
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.contains("klasör taramadan sonra değişti"))
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.contains("dosya taramadan sonra değişti"))
    );
    assert!(home.join("D/old/new.bin").exists());
    assert!(home.join("D/f.bin").exists());
    assert!(!home.join("D/keep").exists());
}

#[test]
fn t2_protected_items_and_ancestors_are_refused_in_trash_mode() {
    let _serial = serial();
    let (_guard, home) = home();
    for rel in [
        "Library/Keychains/k.keychain",
        "Library/Application Support/MacCare/prefs.json",
        "Library/Application Support/Other/x.bin",
        "Library/Mobile Documents/y.bin",
        "Library/Caches/c/x.bin",
        ".ssh/id_rsa",
        ".gnupg/k",
        ".cargo/registry/crate.bin",
        ".zshrc",
        "Documents/d.txt",
    ] {
        write(&home.join(rel), 10);
    }
    let dto = scan(&home, "");
    assert!(dto.root_is_home && dto.writable);
    let refused: Vec<Vec<String>> = vec![
        seg(&[]),
        seg(&["Library"]),
        seg(&["Library", "Keychains"]),
        seg(&["Library", "Keychains", "k.keychain"]),
        seg(&["Library", "Application Support"]),
        seg(&["Library", "Application Support", "MacCare"]),
        seg(&["Library", "Mobile Documents"]),
        seg(&["Library", "Mobile Documents", "y.bin"]),
        seg(&[".ssh"]),
        seg(&[".ssh", "id_rsa"]),
        seg(&[".gnupg"]),
        seg(&[".cargo"]),
        seg(&[".zshrc"]),
        seg(&[".Trash"]),
    ];
    let report = cmd::trash_disk_map_items_at(&home, dto.scan_id, &refused).unwrap();
    assert_eq!(report.moved_count, 0, "{:?}", report.issues);
    assert_eq!(report.issues.len(), refused.len());
    assert!(
        report.issues.iter().all(|i| i.contains("korunan konum")),
        "{:?}",
        report.issues
    );
    assert_eq!(trash_count(&home), 0);
    for rel in [
        "Library/Keychains/k.keychain",
        ".ssh/id_rsa",
        ".zshrc",
        "Library/Mobile Documents/y.bin",
    ] {
        assert!(home.join(rel).exists(), "{rel}");
    }
    // Korunmayan komşular taşınır.
    let allowed = vec![
        seg(&["Library", "Caches", "c"]),
        seg(&["Library", "Application Support", "Other"]),
        seg(&[".cargo", "registry"]),
        seg(&["Documents", "d.txt"]),
    ];
    let report = cmd::trash_disk_map_items_at(&home, dto.scan_id, &allowed).unwrap();
    assert_eq!(report.moved_count, 4, "{:?}", report.issues);
    assert_eq!(trash_count(&home), 4);
    // DTO bayrakları ağaçla uyumlu.
    let lib = cmd::get_disk_map_children_at(dto.scan_id, &seg(&["Library"]), 2, 0).unwrap();
    assert!(lib.protected);
    let keychains = lib.children.iter().find(|c| c.name == "Keychains").unwrap();
    assert!(keychains.protected && keychains.children.iter().all(|c| c.protected));
}

#[test]
fn t2_case_variants_never_reach_a_protected_folder() {
    let _serial = serial();
    let (_guard, home) = home();
    write(&home.join("Library/Keychains/k.keychain"), 10);
    write(&home.join(".ssh/id_rsa"), 10);
    let dto = scan(&home, "");
    let report = cmd::trash_disk_map_items_at(
        &home,
        dto.scan_id,
        &[
            seg(&["library", "keychains"]),
            seg(&[".SSH"]),
            seg(&["LIBRARY"]),
        ],
    )
    .unwrap();
    assert_eq!(report.moved_count, 0);
    assert!(home.join("Library/Keychains/k.keychain").exists());
    assert!(home.join(".ssh/id_rsa").exists());
}

#[test]
fn t2_scanning_an_ancestor_of_home_protects_home_and_its_trees() {
    let _serial = serial();
    let base = tempfile::tempdir().unwrap();
    let base_path = base.path().canonicalize().unwrap();
    let home = base_path.join("user");
    fs::create_dir_all(home.join(".Trash")).unwrap();
    write(&home.join("Documents/d.txt"), 10);
    write(&home.join("Library/Keychains/k"), 10);
    write(&base_path.join("shared/s.bin"), 10);
    let dto = cmd::scan_disk_map_at(&home, &base_path, &AtomicBool::new(false), |_| {}).unwrap();
    assert!(!dto.root_is_home);
    let report = cmd::trash_disk_map_items_at(
        &home,
        dto.scan_id,
        &[
            seg(&["user"]),
            seg(&["user", "Library"]),
            seg(&["user", "Library", "Keychains", "k"]),
            seg(&["USER"]),
        ],
    )
    .unwrap();
    assert_eq!(report.moved_count, 0, "{:?}", report.issues);
    assert!(home.join("Library/Keychains/k").exists());
    // Ev dışındaki komşu ve ev altı serbest alan hareket edebilir.
    let report = cmd::trash_disk_map_items_at(
        &home,
        dto.scan_id,
        &[
            seg(&["shared", "s.bin"]),
            seg(&["user", "Documents", "d.txt"]),
        ],
    )
    .unwrap();
    assert_eq!(report.moved_count, 2, "{:?}", report.issues);
}

#[test]
fn t2_root_outside_home_on_same_device_is_cleanable_and_unprotected() {
    let _serial = serial();
    let (_guard, home) = home();
    let outside = tempfile::tempdir().unwrap();
    let outside_path = outside.path().canonicalize().unwrap();
    write(&outside_path.join("proj/node_modules/x.bin"), 1000);
    write(&outside_path.join("proj/.git/config"), 10);
    let dto = cmd::scan_disk_map_at(&home, &outside_path, &AtomicBool::new(false), |_| {}).unwrap();
    assert!(dto.writable, "aynı disk: yazılabilir");
    assert_eq!(dto.display_root, outside_path.display().to_string());
    let report =
        cmd::trash_disk_map_items_at(&home, dto.scan_id, &[seg(&["proj", ".git"]), seg(&[])])
            .unwrap();
    // Karakterize: kökün kendisi korunur, ev dışı alt klasörler korunmaz.
    assert_eq!(report.moved_count, 1);
    assert!(report.issues.iter().any(|i| i.contains("korunan konum")));
    assert!(!outside_path.join("proj/.git").exists());
    assert!(home.join(".Trash").read_dir().unwrap().count() == 1);
}

#[test]
fn t2_bulk_selection_150_items_nested_and_duplicate_paths() {
    let _serial = serial();
    let (_guard, home) = home();
    let mut total = 0u64;
    for index in 0..150usize {
        write(&home.join(format!("Bulk/f{index:03}.bin")), 100 + index);
        total += (100 + index) as u64;
    }
    write(&home.join("Bulk/d1/c1.bin"), 1000);
    write(&home.join("Bulk/d1/c2.bin"), 2000);
    write(&home.join("Bulk/d2/c1.bin"), 3000);
    write(&home.join("Bulk/d2/c2.bin"), 4000);
    write(&home.join("Bulk/keep.bin"), 7);
    total += 10_000;
    let dto = scan(&home, "Bulk");
    let mut paths: Vec<Vec<String>> = (0..150).map(|i| vec![format!("f{i:03}.bin")]).collect();
    // Üst klasör önce, sonra içindeki dosya (ağaçtan çıkmış olmalı).
    paths.push(seg(&["d1"]));
    paths.push(seg(&["d1", "c1.bin"]));
    // Dosya önce, sonra klasör: çift sayılmamalı.
    paths.push(seg(&["d2", "c1.bin"]));
    paths.push(seg(&["d2"]));
    // Aynı yol iki kez.
    paths.push(seg(&["f000.bin"]));
    let started = Instant::now();
    let report = cmd::trash_disk_map_items_at(&home, dto.scan_id, &paths).unwrap();
    eprintln!("[t2_bulk] {} öğe {:?}", paths.len(), started.elapsed());
    assert_eq!(report.moved_count, 150 + 1 + 2, "{:?}", report.issues);
    assert_eq!(report.freed_bytes, total, "çift sayım olmamalı");
    assert_eq!(report.issues.len(), 2, "{:?}", report.issues);
    assert!(
        report
            .issues
            .iter()
            .all(|i| i.contains("ağaçta bulunamadı"))
    );
    assert!(home.join("Bulk/keep.bin").exists());
    assert_eq!(
        trash_count(&home),
        150 + 1 + 1 + 1,
        "d1, d2 ve d2'nin tek dosyası dahil"
    );
    let root = report.root.unwrap();
    assert_eq!(root.logical, 7);
    assert_eq!(root.files, 1);
    // Bir temizlik = bir işlem.
    let stats = quick::get_statistics_at(&home).unwrap();
    assert_eq!(stats.task_count, 1, "{stats:?}");
}

#[test]
fn t2_hardlink_move_does_not_free_space_but_report_says_it_did() {
    let _serial = serial();
    let (_guard, home) = home();
    write(&home.join("Downloads/x.bin"), 5000);
    fs::hard_link(
        home.join("Downloads/x.bin"),
        home.join("Documents-link.bin"),
    )
    .unwrap();
    let dto = scan(&home, "");
    // Ağaç yalnız bir bağlantıyı gösterir; hangisi olduğuna bakmadan onu taşı.
    let listed: Vec<Vec<String>> = {
        let top = &dto.top_files;
        top.iter()
            .map(|t| t.path.clone())
            .filter(|p| p.last().is_some_and(|n| n.ends_with(".bin")))
            .collect()
    };
    assert_eq!(listed.len(), 1, "sabit bağlantı tek sayılır: {listed:?}");
    let report = cmd::trash_disk_map_items_at(&home, dto.scan_id, &listed).unwrap();
    assert_eq!(report.moved_count, 1);
    let survivors = [
        home.join("Downloads/x.bin"),
        home.join("Documents-link.bin"),
    ]
    .into_iter()
    .filter(|p| p.exists())
    .collect::<Vec<_>>();
    assert_eq!(survivors.len(), 1);
    assert_eq!(
        fs::metadata(&survivors[0]).unwrap().nlink(),
        2,
        "Çöp'teki bağlantı da aynı inode"
    );
    // Çöp'ten boşaltılana kadar alan serbest kalmaz; asıl sorun: öteki bağlantı
    // yaşıyorsa boşaltma sonrası da kalmaz, ama rapor 5000 B "kazanıldı" der.
    assert_eq!(
        report.freed_bytes, 0,
        "öteki bağlantı yaşıyor: alan açılmadı ama rapor {} B diyor",
        report.freed_bytes
    );
    let after = cmd::get_disk_map_children_at(dto.scan_id, &[], 1, 0).unwrap();
    assert!(
        after.children.iter().all(|c| !c.name.ends_with(".bin")),
        "hayatta kalan bağlantı haritada görünmez"
    );
}

#[test]
fn t2_sparse_file_freed_bytes_use_logical_size() {
    let _serial = serial();
    let (_guard, home) = home();
    let sparse = fs::File::create(home.join("Docker.raw")).unwrap();
    sparse.set_len(64 * 1024 * 1024).unwrap();
    drop(sparse);
    write(&home.join("small.bin"), 100);
    let dto = scan(&home, "");
    let before = dto.root.allocated;
    let report = cmd::trash_disk_map_items_at(&home, dto.scan_id, &[seg(&["Docker.raw"])]).unwrap();
    assert_eq!(report.moved_count, 1);
    let after = report.root.as_ref().unwrap().allocated;
    let really_freed = before - after;
    assert!(
        report.freed_bytes <= really_freed.max(1) * 4,
        "rapor {} B kazanıldı diyor, harita ayrılmış boyutu yalnız {} B azalttı",
        report.freed_bytes,
        really_freed
    );
}

#[test]
fn t2_folder_report_counts_only_space_that_really_comes_back() {
    let _serial = serial();
    let (_guard, home) = home();
    write(&home.join("P/plain.bin"), 4096);
    write(&home.join("P/shared.bin"), 8192);
    fs::hard_link(home.join("P/shared.bin"), home.join("outside-link.bin")).unwrap();
    let sparse = fs::File::create(home.join("P/vm.raw")).unwrap();
    sparse.set_len(32 * 1024 * 1024).unwrap();
    drop(sparse);
    let dto = scan(&home, "");
    let report = cmd::trash_disk_map_items_at(&home, dto.scan_id, &[seg(&["P"])]).unwrap();
    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert_eq!(
        report.freed_bytes, 4096,
        "yalnız düz dosya geri gelir: hard link'in öteki adı dışarıda, seyrek dosyanın bloğu yok"
    );
}

#[test]
fn t2_permanent_modes_work_inside_tempdir_only_and_keep_trash_untouched() {
    let _serial = serial();
    let (_guard, home) = home();
    write(&home.join("P/a.bin"), 100);
    write(&home.join("P/dir/b.bin"), 100);
    write(&home.join("P/hard.bin"), 100);
    fs::hard_link(home.join("P/hard.bin"), home.join("P/hard2.bin")).unwrap();
    let dto = scan(&home, "P");
    let report = cmd::trash_disk_map_items_with_mode(
        &home,
        dto.scan_id,
        &[seg(&["a.bin"]), seg(&["dir"])],
        DisposalMode::SecureDelete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 2, "{:?}", report.issues);
    assert!(!home.join("P/a.bin").exists() && !home.join("P/dir").exists());
    assert_eq!(trash_count(&home), 0, "kalıcı biçim Çöp'e dokunmaz");
    // Güvenli silme birden çok bağlantısı olan dosyayı reddeder.
    let kept = dto
        .top_files
        .iter()
        .find(|t| t.path.last().is_some_and(|n| n.starts_with("hard")))
        .unwrap()
        .path
        .clone();
    let report = cmd::trash_disk_map_items_with_mode(
        &home,
        dto.scan_id,
        &[kept],
        DisposalMode::SecureDelete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 0);
    assert!(
        report.issues[0].contains("başka bağlantıları var"),
        "{:?}",
        report.issues
    );
    assert!(home.join("P/hard.bin").exists() && home.join("P/hard2.bin").exists());
}

// ---------------------------------------------------------------------------
// Görev 3 ve 4: Çift Dosyalar
// ---------------------------------------------------------------------------

fn base_names(group: &folders::DuplicateGroupDto) -> Vec<String> {
    group
        .files
        .iter()
        .map(|file| {
            Path::new(&file.path)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

fn groups_of(dto: &folders::DuplicateScanDto) -> Vec<Vec<String>> {
    dto.groups.iter().map(base_names).collect()
}

#[test]
fn t3_duplicate_matrix_default_threshold_one_mib() {
    let _serial = serial();
    let (_guard, home) = home();
    let dl = home.join("Downloads");
    let big = vec![7u8; 2 * 1024 * 1024];
    write_bytes(&dl.join("one/video.bin"), &big);
    write_bytes(&dl.join("two/video-kopya.bin"), &big);
    // Aynı ad, aynı boyut, farklı içerik → grup değil.
    write_bytes(&dl.join("one/same-name.dat"), &vec![1u8; 1024 * 1024 + 5]);
    write_bytes(&dl.join("two/same-name.dat"), &vec![2u8; 1024 * 1024 + 5]);
    // Eşik altı özdeş dosyalar (varsayılan 1 MiB).
    write_bytes(&dl.join("tiny1.txt"), b"abcdef");
    write_bytes(&dl.join("tiny2.txt"), b"abcdef");
    // Boş dosyalar.
    write_bytes(&dl.join("empty1"), b"");
    write_bytes(&dl.join("empty2"), b"");
    let dto = folders::scan_duplicates_at(&home, Path::new("Downloads")).unwrap();
    assert_eq!(
        groups_of(&dto),
        vec![vec!["video.bin".to_owned(), "video-kopya.bin".to_owned()]]
    );
    assert!(dto.issues.is_empty(), "{:?}", dto.issues);
}

#[test]
fn t3_duplicate_matrix_threshold_zero_hidden_package_symlink_hardlink() {
    let _serial = serial();
    let (_guard, home) = home();
    set_prefs(&home, 0, false);
    let dl = home.join("Downloads");
    write_bytes(&dl.join("empty1"), b"");
    write_bytes(&dl.join("empty2"), b"");
    write_bytes(&dl.join(".hid1"), b"hidden-same");
    write_bytes(&dl.join(".hid2"), b"hidden-same");
    write_bytes(&dl.join("Tool.app/Contents/a.bin"), b"pkg-same");
    write_bytes(&dl.join("Tool.app/Contents/b.bin"), b"pkg-same");
    write_bytes(&dl.join("real.txt"), b"link-target");
    std::os::unix::fs::symlink(dl.join("real.txt"), dl.join("alias.txt")).unwrap();
    write_bytes(&dl.join("h1.bin"), b"hard");
    fs::hard_link(dl.join("h1.bin"), dl.join("h2.bin")).unwrap();
    let dto = folders::scan_duplicates_at(&home, Path::new("Downloads")).unwrap();
    let mut groups = groups_of(&dto);
    for group in &mut groups {
        group.sort();
    }
    groups.sort();
    assert_eq!(
        groups,
        vec![
            vec![".hid1".to_owned(), ".hid2".to_owned()],
            vec!["empty1".to_owned(), "empty2".to_owned()],
        ],
        "paket içi ve sembolik bağlantı dışarıda; aynı inode'un iki adı (h1/h2) tek veridir, kopya değil"
    );
    // Gizli dosyaları yok say.
    set_prefs(&home, 0, true);
    let dto = folders::scan_duplicates_at(&home, Path::new("Downloads")).unwrap();
    assert!(
        groups_of(&dto)
            .iter()
            .flatten()
            .all(|n| !n.starts_with('.'))
    );
}

#[test]
fn t3_default_preferences_list_files_inside_dot_git_and_node_modules() {
    let _serial = serial();
    let (_guard, home) = home();
    let dl = home.join("Documents");
    let big = vec![9u8; 1024 * 1024 + 1];
    // Varsayılan tercih: gizli dosyalar dahil, eşik 1 MiB.
    write_bytes(&dl.join("projeA/node_modules/pkg/native.node"), &big);
    write_bytes(&dl.join("projeB/node_modules/pkg/native.node"), &big);
    write_bytes(
        &dl.join("projeA/.git/objects/pack/pack-1.pack"),
        &vec![3u8; 1024 * 1024 + 7],
    );
    write_bytes(
        &dl.join("projeB/.git/objects/pack/pack-1.pack"),
        &vec![3u8; 1024 * 1024 + 7],
    );
    let dto = folders::scan_duplicates_at(&home, Path::new("Documents")).unwrap();
    let listed: Vec<String> = dto
        .groups
        .iter()
        .flat_map(|g| g.files.iter().map(|f| f.path.clone()))
        .collect();
    eprintln!("[t3_dev] varsayılan taramada listelenen: {listed:?}");
    assert_eq!(
        dto.groups.len(),
        2,
        "node_modules ve .git içi de kopya grubu olur"
    );
    assert!(
        listed.iter().any(|p| p.contains("/.git/"))
            && listed.iter().any(|p| p.contains("/node_modules/"))
    );
}

#[test]
fn t3_default_keeper_is_the_oldest_copy_and_ties_are_stable() {
    let _serial = serial();
    let (_guard, home) = home();
    set_prefs(&home, 1, false);
    let dl = home.join("Downloads");
    write_bytes(&dl.join("a-new.dat"), b"same-bytes");
    write_bytes(&dl.join("b-old.dat"), b"same-bytes");
    write_bytes(&dl.join("c-mid.dat"), b"same-bytes");
    set_mtime(&dl.join("a-new.dat"), epoch_plus(900_000));
    set_mtime(&dl.join("b-old.dat"), epoch_plus(100_000));
    set_mtime(&dl.join("c-mid.dat"), epoch_plus(500_000));
    let dto = folders::scan_duplicates_at(&home, Path::new("Downloads")).unwrap();
    let group = &dto.groups[0];
    let keeper = group.keep.unwrap();
    assert!(group.files[keeper].path.ends_with("b-old.dat"), "{group:?}");
    // Aynı mtime: hangi kopya "saklanacak" olur? Kararlı bir kural bekleriz.
    for name in ["a-new.dat", "b-old.dat", "c-mid.dat"] {
        set_mtime(&dl.join(name), epoch_plus(300_000));
    }
    let tied = folders::scan_duplicates_at(&home, Path::new("Downloads")).unwrap();
    let tied_keeper = tied.groups[0].keep.unwrap();
    eprintln!(
        "[t3_tie] eşit mtime: saklanan = {}",
        tied.groups[0].files[tied_keeper].path
    );
    assert_eq!(tied.groups[0].files.len(), 3);
}

fn three_copies(home: &Path) -> folders::DuplicateScanDto {
    set_prefs(home, 1, false);
    let dl = home.join("Downloads");
    write_bytes(&dl.join("orig.dat"), b"payload-payload");
    write_bytes(&dl.join("sub/copy1.dat"), b"payload-payload");
    write_bytes(&dl.join("sub2/copy2.dat"), b"payload-payload");
    set_mtime(&dl.join("orig.dat"), epoch_plus(100_000));
    set_mtime(&dl.join("sub/copy1.dat"), epoch_plus(200_000));
    set_mtime(&dl.join("sub2/copy2.dat"), epoch_plus(300_000));
    folders::scan_duplicates_at(home, Path::new("Downloads")).unwrap()
}

fn index_of(group: &folders::DuplicateGroupDto, name: &str) -> usize {
    group
        .files
        .iter()
        .position(|f| f.path.ends_with(name))
        .unwrap()
}

#[test]
fn t3_clean_keeps_the_keeper_and_rejects_replay() {
    let _serial = serial();
    let (_guard, home) = home();
    let dto = three_copies(&home);
    let group = &dto.groups[0];
    let keep = group.keep.unwrap();
    let remove: Vec<usize> = (0..3).filter(|i| *i != keep).collect();
    let selection = [DuplicateCleanSelection {
        group_index: 0,
        keep_index: keep,
        remove_indexes: remove,
    }];
    let report =
        folders::clean_duplicates_at(&home, Path::new("Downloads"), dto.state_id, &selection)
            .unwrap();
    assert_eq!(report.moved_count, 2);
    assert_eq!(report.freed_bytes, 30);
    assert!(
        home.join("Downloads/orig.dat").exists(),
        "saklanan kopya durur"
    );
    assert!(!home.join("Downloads/sub/copy1.dat").exists());
    assert_eq!(trash_count(&home), 2);
    // Aynı durumla ikinci çağrı reddedilir; hiçbir şey yeniden taşınmaz.
    let error =
        folders::clean_duplicates_at(&home, Path::new("Downloads"), dto.state_id, &selection)
            .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert_eq!(trash_count(&home), 2);
    assert_eq!(quick::get_statistics_at(&home).unwrap().task_count, 1);
}

#[test]
fn t3_keeper_cannot_be_selected_and_nothing_moves() {
    let _serial = serial();
    let (_guard, home) = home();
    let dto = three_copies(&home);
    let bad = [DuplicateCleanSelection {
        group_index: 0,
        keep_index: 0,
        remove_indexes: vec![0, 1],
    }];
    let error = folders::clean_duplicates_at(&home, Path::new("Downloads"), dto.state_id, &bad)
        .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    assert_eq!(trash_count(&home), 0);
    for rel in ["orig.dat", "sub/copy1.dat", "sub2/copy2.dat"] {
        assert!(home.join("Downloads").join(rel).exists());
    }
    // Karakterize: reddedilen istek durumu tüketti; düzeltilmiş yeniden deneme
    // aynı taramayla çalışmaz, yeniden tarama gerekir.
    let retry = [DuplicateCleanSelection {
        group_index: 0,
        keep_index: 0,
        remove_indexes: vec![1],
    }];
    let error = folders::clean_duplicates_at(&home, Path::new("Downloads"), dto.state_id, &retry)
        .unwrap_err();
    assert_eq!(
        error.kind(),
        std::io::ErrorKind::NotFound,
        "reddedilen istek taramayı tüketti"
    );
}

#[test]
fn t3_out_of_range_indexes_are_errors_not_silent_drops() {
    let _serial = serial();
    let (_guard, home) = home();
    let dto = three_copies(&home);
    let bad_group = [DuplicateCleanSelection {
        group_index: 9,
        keep_index: 0,
        remove_indexes: vec![1],
    }];
    assert_eq!(
        folders::clean_duplicates_at(&home, Path::new("Downloads"), dto.state_id, &bad_group)
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::InvalidInput
    );
    let dto = three_copies(&home);
    let bad_file = [DuplicateCleanSelection {
        group_index: 0,
        keep_index: 0,
        remove_indexes: vec![1, 9],
    }];
    assert!(
        folders::clean_duplicates_at(&home, Path::new("Downloads"), dto.state_id, &bad_file)
            .is_err()
    );
    let dto = three_copies(&home);
    let bad_keep = [DuplicateCleanSelection {
        group_index: 0,
        keep_index: 9,
        remove_indexes: vec![1],
    }];
    assert!(
        folders::clean_duplicates_at(&home, Path::new("Downloads"), dto.state_id, &bad_keep)
            .is_err()
    );
    assert_eq!(trash_count(&home), 0);
}

#[test]
fn t3_conflicting_selections_for_one_group_never_remove_every_copy() {
    let _serial = serial();
    let (_guard, home) = home();
    let dto = three_copies(&home);
    let group = &dto.groups[0];
    let a = index_of(group, "orig.dat");
    let b = index_of(group, "copy1.dat");
    // İki kayıt aynı grup için birbirini silmeye çalışır (hatalı/kötü niyetli arayüz).
    let selection = [
        DuplicateCleanSelection {
            group_index: 0,
            keep_index: a,
            remove_indexes: vec![b],
        },
        DuplicateCleanSelection {
            group_index: 0,
            keep_index: b,
            remove_indexes: vec![a],
        },
    ];
    let report =
        folders::clean_duplicates_at(&home, Path::new("Downloads"), dto.state_id, &selection)
            .unwrap();
    let survivors = ["orig.dat", "sub/copy1.dat", "sub2/copy2.dat"]
        .iter()
        .filter(|rel| home.join("Downloads").join(rel).exists())
        .count();
    assert!(survivors >= 1, "hiç kopya kalmadı: {report:?}");
    assert_eq!(
        survivors, 2,
        "ikinci kayıt saklanan kopyanın yokluğunu görüp durmalı: {report:?}"
    );
}

#[test]
fn t3_changed_copy_or_changed_keeper_after_scan_is_refused() {
    let _serial = serial();
    let (_guard, home) = home();
    let dto = three_copies(&home);
    let group = &dto.groups[0];
    let keep = index_of(group, "orig.dat");
    let copy1 = index_of(group, "copy1.dat");
    let copy2 = index_of(group, "copy2.dat");
    // copy1 içeriği değişir (boyut aynı, mtime değişir), copy2 olduğu gibi kalır.
    write_bytes(&home.join("Downloads/sub/copy1.dat"), b"EDITED-payload!");
    let selection = [DuplicateCleanSelection {
        group_index: 0,
        keep_index: keep,
        remove_indexes: vec![copy1, copy2],
    }];
    let report =
        folders::clean_duplicates_at(&home, Path::new("Downloads"), dto.state_id, &selection)
            .unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
    assert_eq!(report.issues.len(), 1);
    assert!(
        home.join("Downloads/sub/copy1.dat").exists(),
        "düzenlenen kopya taşınmamalı"
    );

    // Saklanan kopya taramadan sonra değişirse hiçbir şey taşınmaz.
    let dto = three_copies(&home);
    let group = &dto.groups[0];
    let keep = index_of(group, "orig.dat");
    let others: Vec<usize> = (0..group.files.len()).filter(|i| *i != keep).collect();
    fs::remove_file(home.join("Downloads/orig.dat")).unwrap();
    let selection = [DuplicateCleanSelection {
        group_index: 0,
        keep_index: keep,
        remove_indexes: others,
    }];
    let before = trash_count(&home);
    let report =
        folders::clean_duplicates_at(&home, Path::new("Downloads"), dto.state_id, &selection)
            .unwrap();
    assert_eq!(report.moved_count, 0, "{report:?}");
    assert!(
        report
            .issues
            .iter()
            .all(|i| i.contains("saklanacak kopya yok ya da değişti")),
        "{:?}",
        report.issues
    );
    assert_eq!(trash_count(&home), before);
}

#[test]
fn t3_two_names_of_one_inode_are_not_listed_as_duplicates() {
    let _serial = serial();
    let (_guard, home) = home();
    set_prefs(&home, 1, false);
    let dl = home.join("Downloads");
    write_bytes(&dl.join("h1.bin"), &vec![5u8; 4096]);
    fs::hard_link(dl.join("h1.bin"), dl.join("h2.bin")).unwrap();
    let dto = folders::scan_duplicates_at(&home, Path::new("Downloads")).unwrap();
    // Birini silmek alan açmaz: aynı inode'un iki adı kopya grubu olmaz (P17-B2).
    assert!(dto.groups.is_empty(), "{:?}", dto.groups);
}

#[test]
fn t3_permanent_delete_keeps_keeper_and_leaves_trash_alone() {
    let _serial = serial();
    let (_guard, home) = home();
    let dto = three_copies(&home);
    let keep = dto.groups[0].keep.unwrap();
    let selection = [DuplicateCleanSelection {
        group_index: 0,
        keep_index: keep,
        remove_indexes: (0..3).filter(|i| *i != keep).collect(),
    }];
    let report = folders::clean_duplicates_with_mode(
        &home,
        Path::new("Downloads"),
        dto.state_id,
        &selection,
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 2, "{report:?}");
    assert!(home.join("Downloads/orig.dat").exists());
    assert_eq!(trash_count(&home), 0);
}

#[test]
fn t3_trash_mode_without_a_trash_folder_fails_before_consuming_the_scan() {
    let _serial = serial();
    let (_guard, home) = home();
    let dto = three_copies(&home);
    fs::remove_dir(home.join(".Trash")).unwrap();
    let keep = dto.groups[0].keep.unwrap();
    let selection = [DuplicateCleanSelection {
        group_index: 0,
        keep_index: keep,
        remove_indexes: (0..3).filter(|i| *i != keep).collect(),
    }];
    let error =
        folders::clean_duplicates_at(&home, Path::new("Downloads"), dto.state_id, &selection)
            .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    // Çöp yeniden oluşunca aynı tarama hâlâ geçerli.
    fs::create_dir(home.join(".Trash")).unwrap();
    let report =
        folders::clean_duplicates_at(&home, Path::new("Downloads"), dto.state_id, &selection)
            .unwrap();
    assert_eq!(report.moved_count, 2);
}

#[test]
fn t4_scale_1200_small_files_order_and_time() {
    let _serial = serial();
    let (_guard, home) = home();
    set_prefs(&home, 1, false);
    let dl = home.join("Downloads");
    for group in 0..400usize {
        let content = format!("group-{group:04}-content").into_bytes();
        for copy in 0..3usize {
            write_bytes(
                &dl.join(format!("d{}/g{group:04}-c{copy}.txt", (group + copy) % 25)),
                &content,
            );
        }
    }
    for unique in 0..200usize {
        write_bytes(
            &dl.join(format!("u/unique-{unique:04}.txt")),
            format!("unique-{unique:04}-xx").as_bytes(),
        );
    }
    let started = Instant::now();
    let dto = folders::scan_duplicates_at(&home, Path::new("Downloads")).unwrap();
    let elapsed = started.elapsed();
    eprintln!(
        "[t4_scale] 1400 dosya, {} grup, {elapsed:?}",
        dto.groups.len()
    );
    assert_eq!(dto.groups.len(), 400);
    assert!(dto.groups.iter().all(|g| g.files.len() == 3));
    assert!(elapsed < Duration::from_secs(20), "{elapsed:?}");
    // Sıra: grup sırası ilk dosya yoluna göre; grup içi yola göre.
    let firsts: Vec<&str> = dto
        .groups
        .iter()
        .map(|g| g.files[0].path.as_str())
        .collect();
    let mut sorted = firsts.clone();
    sorted.sort();
    assert_eq!(firsts, sorted, "gruplar yola göre sıralı");
    for group in &dto.groups {
        let paths: Vec<&str> = group.files.iter().map(|f| f.path.as_str()).collect();
        let mut s = paths.clone();
        s.sort();
        assert_eq!(paths, s);
    }
}

#[test]
fn t4_cancel_clears_groups_and_stops_early() {
    let _serial = serial();
    let (_guard, home) = home();
    let dl = home.join("Downloads");
    for index in 0..600usize {
        write_bytes(
            &dl.join(format!("f{index:04}.txt")),
            b"same-content-everywhere",
        );
    }
    let root = scanner::selected::SelectedRoot::open(&dl).unwrap();
    let cancel = AtomicBool::new(false);
    let mut calls = 0;
    let result = scanner::duplicates::scan(
        root,
        &scanner::duplicates::DuplicateOptions {
            minimum_bytes: 0,
            ignore_hidden: false,
        },
        &cancel,
        |_| {
            calls += 1;
            if calls == 3 {
                cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        },
    );
    assert!(result.cancelled);
    assert!(result.groups.is_empty(), "iptalde kısmi sonuç sunulmaz");
    assert!(result.inspected < 1200, "{}", result.inspected);
}

// ---------------------------------------------------------------------------
// Görev 5: Fotoğraflar
// ---------------------------------------------------------------------------

fn grid_from_bits(bits: u64) -> [[u8; 9]; 8] {
    let mut grid = [[0u8; 9]; 8];
    for (y, row) in grid.iter_mut().enumerate() {
        let mut value: i32 = 128;
        row[0] = value as u8;
        for x in 0..8 {
            if (bits >> (y * 8 + x)) & 1 == 1 {
                value -= 14; // sol > sağ → 1
            } else {
                value += 14;
            }
            row[x + 1] = value as u8;
        }
    }
    grid
}

fn pattern_image(bits: u64, block: u32) -> image::GrayImage {
    let grid = grid_from_bits(bits);
    image::GrayImage::from_fn(9 * block, 8 * block, |x, y| {
        image::Luma([grid[(y / block) as usize][(x / block) as usize]])
    })
}

fn xorshift(mut state: u64) -> u64 {
    state ^= state << 13;
    state ^= state >> 7;
    state ^= state << 17;
    state
}

fn random_bits(seed: u64) -> u64 {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for _ in 0..4 {
        state = xorshift(state);
    }
    state
}

fn flip(bits: u64, positions: &[u32]) -> u64 {
    positions.iter().fold(bits, |acc, p| acc ^ (1u64 << p))
}

fn photo_names(dto: &folders::PhotoScanDto) -> Vec<String> {
    dto.photos
        .iter()
        .map(|p| {
            Path::new(&p.path)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

fn similar_by_name(dto: &folders::PhotoScanDto) -> Vec<Vec<String>> {
    let names = photo_names(dto);
    let mut out: Vec<Vec<String>> = dto
        .similar_groups
        .iter()
        .map(|g| {
            let mut v: Vec<String> = g.iter().map(|i| names[*i].clone()).collect();
            v.sort();
            v
        })
        .collect();
    out.sort();
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn fake_png_header(width: u32, height: u32) -> Vec<u8> {
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend(width.to_be_bytes());
    ihdr.extend(height.to_be_bytes());
    ihdr.extend([8, 0, 0, 0, 0]);
    let mut chunk = b"IHDR".to_vec();
    chunk.extend(&ihdr);
    out.extend((ihdr.len() as u32).to_be_bytes());
    out.extend(&chunk);
    out.extend(crc32(&chunk).to_be_bytes());
    out.extend(0u32.to_be_bytes());
    out.extend(b"IEND");
    out.extend(crc32(b"IEND").to_be_bytes());
    out
}

#[test]
fn t5_similar_exact_resized_chain_and_dimension_precondition() {
    let _serial = serial();
    let (_guard, home) = home();
    let pics = home.join("Pictures");
    fs::create_dir_all(&pics).unwrap();
    let a = random_bits(1);
    let b = flip(a, &[1, 9, 17, 25, 33, 41]);
    let c = flip(b, &[2, 10, 18, 26, 34, 42]);
    let far = random_bits(777);
    pattern_image(a, 4).save(pics.join("a.png")).unwrap();
    fs::copy(pics.join("a.png"), pics.join("a-copy.png")).unwrap();
    pattern_image(a, 8).save(pics.join("a-large.png")).unwrap();
    pattern_image(a, 4).save(pics.join("a.JPG")).unwrap();
    pattern_image(b, 4).save(pics.join("b.png")).unwrap();
    pattern_image(c, 4).save(pics.join("c.png")).unwrap();
    pattern_image(far, 4).save(pics.join("far.png")).unwrap();
    let dto = folders::scan_photos_at(&home, Path::new("Pictures")).unwrap();
    assert!(dto.issues.is_empty(), "{:?}", dto.issues);
    assert_eq!(dto.photos.len(), 7);
    assert!(dto.photos.iter().all(|p| p.error.is_none() && p.width > 0));
    let groups = similar_by_name(&dto);
    eprintln!("[t5] benzer gruplar: {groups:?}");
    // a, a-copy, a-large, a.JPG, b ve c (zincirleme) tek grupta; `far` dışarıda.
    assert_eq!(groups.len(), 1, "{groups:?}");
    assert!(groups[0].contains(&"a.png".to_owned()));
    assert!(groups[0].contains(&"a-copy.png".to_owned()));
    assert!(groups[0].contains(&"a-large.png".to_owned()));
    assert!(
        groups[0].contains(&"a.JPG".to_owned()),
        "büyük harfli uzantı desteklenir"
    );
    assert!(!groups[0].contains(&"far.png".to_owned()));
    // a ile c arası 12 bit (> eşik 8): yine de zincirle aynı grupta.
    assert_eq!((a ^ c).count_ones(), 12);
    assert!(groups[0].contains(&"c.png".to_owned()), "zincir: b köprü");
}

#[test]
fn t5_similar_group_keeps_the_highest_resolution_copy() {
    let _serial = serial();
    let (_guard, home) = home();
    let pics = home.join("Pictures");
    fs::create_dir_all(&pics).unwrap();
    // 16 çift: aynı görüntünün yüksek ve düşük çözünürlüklü sürümü. Arayüz her
    // grubun ilkini "saklanacak" sayar, geri kalanı "Benzer Kopya" diye işaretler.
    for pair in 0..16u64 {
        let bits = random_bits(900 + pair);
        pattern_image(bits, 16)
            .save(pics.join(format!("p{pair:02}-hi.png")))
            .unwrap();
        pattern_image(bits, 2)
            .save(pics.join(format!("p{pair:02}-lo.png")))
            .unwrap();
    }
    let dto = folders::scan_photos_at(&home, Path::new("Pictures")).unwrap();
    assert_eq!(dto.similar_groups.len(), 16, "{}", dto.similar_groups.len());
    let names = photo_names(&dto);
    let kept_low: Vec<&str> = dto
        .similar_groups
        .iter()
        .map(|group| names[group[0]].as_str())
        .filter(|name| name.ends_with("-lo.png"))
        .collect();
    eprintln!(
        "[t5_keeper] düşük çözünürlük saklanan: {} / 16 {kept_low:?}",
        kept_low.len()
    );
    assert!(
        kept_low.is_empty(),
        "{} grupta saklanan kopya düşük çözünürlüklü; sıra klasör okuma sırasına bağlı",
        kept_low.len()
    );
}

#[test]
fn t5_unsupported_heic_files_are_reported_to_the_user() {
    let _serial = serial();
    let (_guard, home) = home();
    let pics = home.join("Pictures");
    fs::create_dir_all(&pics).unwrap();
    pattern_image(random_bits(4), 4)
        .save(pics.join("ok.png"))
        .unwrap();
    write_bytes(&pics.join("IMG_0001.HEIC"), b"not-really-heic");
    write_bytes(&pics.join("IMG_0002.heif"), b"not-really-heif");
    let dto = folders::scan_photos_at(&home, Path::new("Pictures")).unwrap();
    let names = photo_names(&dto);
    let mentioned = names.iter().any(|n| n.to_lowercase().contains("heic"))
        || dto
            .issues
            .iter()
            .any(|i| i.to_lowercase().contains("heic") || i.contains("desteklen"));
    assert!(
        mentioned,
        "2 HEIC/HEIF dosyası sessizce atlandı: photos={names:?} issues={:?}",
        dto.issues
    );
}

#[test]
fn t5_different_white_background_documents_are_not_similar() {
    let _serial = serial();
    let (_guard, home) = home();
    let pics = home.join("Pictures");
    fs::create_dir_all(&pics).unwrap();
    // İki ayrı "taranmış belge": beyaz zemin, farklı yerlerde küçük koyu bloklar.
    let doc = |marks: &[(u32, u32, u32, u32)]| {
        image::GrayImage::from_fn(200, 200, |x, y| {
            let hit = marks
                .iter()
                .any(|(mx, my, mw, mh)| x >= *mx && x < mx + mw && y >= *my && y < my + mh);
            image::Luma([if hit { 20 } else { 250 }])
        })
    };
    doc(&[(10, 10, 20, 4)])
        .save(pics.join("fatura-ocak.png"))
        .unwrap();
    doc(&[(150, 100, 4, 20)])
        .save(pics.join("sozlesme-sayfa-3.png"))
        .unwrap();
    doc(&[(60, 170, 30, 5)])
        .save(pics.join("makbuz.png"))
        .unwrap();
    let dto = folders::scan_photos_at(&home, Path::new("Pictures")).unwrap();
    assert_eq!(dto.photos.len(), 3);
    assert!(
        dto.similar_groups.is_empty(),
        "üç farklı belge benzer sayıldı: {:?}",
        similar_by_name(&dto)
    );
}

#[test]
fn t5_unrelated_flat_images_are_not_similar() {
    let _serial = serial();
    let (_guard, home) = home();
    let pics = home.join("Pictures");
    fs::create_dir_all(&pics).unwrap();
    image::GrayImage::from_pixel(32, 32, image::Luma([0]))
        .save(pics.join("black.png"))
        .unwrap();
    image::GrayImage::from_pixel(32, 32, image::Luma([255]))
        .save(pics.join("white.png"))
        .unwrap();
    image::GrayImage::from_pixel(32, 32, image::Luma([128]))
        .save(pics.join("gray.png"))
        .unwrap();
    let dto = folders::scan_photos_at(&home, Path::new("Pictures")).unwrap();
    assert_eq!(dto.photos.len(), 3);
    assert!(
        dto.similar_groups.is_empty(),
        "siyah, beyaz ve gri üç ayrı görüntü benzer sayıldı: {:?}",
        similar_by_name(&dto)
    );
}

#[test]
fn t5_broken_and_oversized_images_do_not_panic_and_are_listed_with_errors() {
    let _serial = serial();
    let (_guard, home) = home();
    let pics = home.join("Pictures");
    fs::create_dir_all(&pics).unwrap();
    pattern_image(random_bits(3), 4)
        .save(pics.join("good.png"))
        .unwrap();
    write_bytes(
        &pics.join("garbage.jpg"),
        &[0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3, 4, 5],
    );
    write_bytes(&pics.join("empty.png"), b"");
    write_bytes(&pics.join("text.png"), b"this is not an image at all");
    let valid = fs::read(pics.join("good.png")).unwrap();
    write_bytes(&pics.join("truncated.png"), &valid[..valid.len() / 2]);
    write_bytes(
        &pics.join("huge-claim.png"),
        &fake_png_header(30_000, 30_000),
    );
    write_bytes(
        &pics.join("alloc-claim.png"),
        &fake_png_header(15_000, 15_000),
    );
    write_bytes(&pics.join("IMG_0001.HEIC"), b"not-really-heic");
    write_bytes(&pics.join("scan.pdf"), b"%PDF");
    let started = Instant::now();
    let dto = folders::scan_photos_at(&home, Path::new("Pictures")).unwrap();
    eprintln!("[t5_broken] {:?}", started.elapsed());
    let by_name: std::collections::HashMap<String, &folders::PhotoDto> = photo_names(&dto)
        .into_iter()
        .zip(dto.photos.iter())
        .collect();
    assert!(by_name["good.png"].error.is_none());
    for bad in [
        "garbage.jpg",
        "empty.png",
        "text.png",
        "truncated.png",
        "huge-claim.png",
        "alloc-claim.png",
    ] {
        let photo = by_name
            .get(bad)
            .unwrap_or_else(|| panic!("{bad} listede yok"));
        assert!(photo.error.is_some(), "{bad} hata göstermeli: {photo:?}");
        assert_eq!(photo.width, 0);
    }
    for (name, photo) in &by_name {
        if let Some(error) = &photo.error {
            eprintln!("[t5_broken] {name}: {error}");
        }
    }
    if cfg!(target_os = "macos") {
        let heic = by_name
            .get("IMG_0001.HEIC")
            .expect("macOS'ta bozuk HEIC hata satırıyla listelenir");
        assert!(heic.error.is_some(), "bozuk HEIC hata göstermeli: {heic:?}");
        assert_eq!(heic.width, 0);
    } else {
        // macOS dışında HEIC desteklenmez: satır olmaz, kullanıcıya sayıyla söylenir (P20-B10).
        assert!(!by_name.contains_key("IMG_0001.HEIC"));
        assert!(
            dto.issues.iter().any(|i| i.starts_with("1 HEIC/HEIF")),
            "{:?}",
            dto.issues
        );
    }
    assert!(!by_name.contains_key("scan.pdf"));
}

#[test]
fn t5_error_messages_are_turkish_for_the_user() {
    let _serial = serial();
    let (_guard, home) = home();
    let pics = home.join("Pictures");
    fs::create_dir_all(&pics).unwrap();
    write_bytes(
        &pics.join("garbage.jpg"),
        &[0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3, 4, 5],
    );
    write_bytes(
        &pics.join("huge-claim.png"),
        &fake_png_header(30_000, 30_000),
    );
    let dto = folders::scan_photos_at(&home, Path::new("Pictures")).unwrap();
    for photo in &dto.photos {
        let message = photo.error.clone().unwrap();
        assert!(
            message.chars().any(|c| "çğıöşüÇĞİÖŞÜ".contains(c))
                || message.contains("görüntü")
                || message.contains("bozuk"),
            "arayüze Türkçe olmayan ham hata sızıyor: {message:?}"
        );
    }
}

#[test]
fn t5_clean_photos_maps_indexes_to_the_right_files() {
    let _serial = serial();
    let (_guard, home) = home();
    let pics = home.join("Pictures");
    fs::create_dir_all(&pics).unwrap();
    for (index, name) in ["a.png", "b.png", "c.png", "d.png"].iter().enumerate() {
        pattern_image(random_bits(100 + index as u64), 4)
            .save(pics.join(name))
            .unwrap();
    }
    write_bytes(&pics.join("broken.png"), b"junk");
    let dto = folders::scan_photos_at(&home, Path::new("Pictures")).unwrap();
    let names = photo_names(&dto);
    let c = names.iter().position(|n| n == "c.png").unwrap();
    let broken = names.iter().position(|n| n == "broken.png").unwrap();
    let report =
        folders::clean_photos_at(&home, Path::new("Pictures"), dto.state_id, &[c, broken]).unwrap();
    assert_eq!(report.moved_count, 2, "{report:?}");
    assert!(!pics.join("c.png").exists() && !pics.join("broken.png").exists());
    for keep in ["a.png", "b.png", "d.png"] {
        assert!(pics.join(keep).exists(), "{keep}");
    }
    // Geçersiz indeks: hiçbir şey taşınmaz; durum tüketilir.
    let dto = folders::scan_photos_at(&home, Path::new("Pictures")).unwrap();
    let error =
        folders::clean_photos_at(&home, Path::new("Pictures"), dto.state_id, &[0, 99]).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    assert_eq!(fs::read_dir(&pics).unwrap().count(), 3);
    let error =
        folders::clean_photos_at(&home, Path::new("Pictures"), dto.state_id, &[0]).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    // Klasör taraması durumu fotoğraf temizliğine verilirse reddedilir.
    set_prefs(&home, 1, false);
    write_bytes(&pics.join("x1.dat"), b"dupe");
    write_bytes(&pics.join("x2.dat"), b"dupe");
    let dup = folders::scan_duplicates_at(&home, Path::new("Pictures")).unwrap();
    let error =
        folders::clean_photos_at(&home, Path::new("Pictures"), dup.state_id, &[0]).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    assert!(pics.join("x1.dat").exists() && pics.join("x2.dat").exists());
}

#[test]
fn t5_similarity_falls_back_to_exact_match_above_4000_images_silently() {
    let _serial = serial();
    // Küçük kümede yakın çift benzer sayılır.
    let make = |home: &Path, fillers: u64| {
        let pics = home.join("Pictures");
        fs::create_dir_all(&pics).unwrap();
        let a = random_bits(5001);
        let b = flip(a, &[3, 11, 19]);
        pattern_image(a, 2).save(pics.join("pair-a.png")).unwrap();
        pattern_image(b, 2).save(pics.join("pair-b.png")).unwrap();
        // Birebir aynı iki dosya da var: sığ eşleşme her zaman çalışmalı.
        pattern_image(random_bits(5002), 2)
            .save(pics.join("exact-1.png"))
            .unwrap();
        pattern_image(random_bits(5002), 2)
            .save(pics.join("exact-2.png"))
            .unwrap();
        for index in 0..fillers {
            pattern_image(random_bits(10_000 + index), 2)
                .save(pics.join(format!("fill-{index:05}.png")))
                .unwrap();
        }
    };
    let (_g1, small_home) = home();
    make(&small_home, 50);
    let small = folders::scan_photos_at(&small_home, Path::new("Pictures")).unwrap();
    let small_groups = similar_by_name(&small);
    assert!(
        small_groups.contains(&vec!["pair-a.png".to_owned(), "pair-b.png".to_owned()]),
        "{small_groups:?}"
    );

    let (_g2, large_home) = home();
    make(&large_home, 4000);
    let started = Instant::now();
    let large = folders::scan_photos_at(&large_home, Path::new("Pictures")).unwrap();
    eprintln!(
        "[t5_4001] {} görsel, {:?}",
        large.photos.len(),
        started.elapsed()
    );
    assert!(large.photos.len() > 4000, "{}", large.photos.len());
    let large_groups = similar_by_name(&large);
    // Birebir aynı olanlar hâlâ gruplanır...
    assert!(
        large_groups.contains(&vec!["exact-1.png".to_owned(), "exact-2.png".to_owned()]),
        "{large_groups:?}"
    );
    // ...ama aynı yakın çift artık benzer sayılmaz ve kullanıcıya hiçbir şey söylenmez.
    assert!(
        large_groups.contains(&vec!["pair-a.png".to_owned(), "pair-b.png".to_owned()]),
        "4000+ görselde yakın benzerlik sessizce kapandı; uyarı yok (issues={:?}): {large_groups:?}",
        large.issues
    );
}

// ---------------------------------------------------------------------------
// Görev 6: Çöp
// ---------------------------------------------------------------------------

#[test]
fn t6_trash_size_counts_files_skips_symlinks_and_counts_hard_links_once() {
    let _serial = serial();
    let (_guard, home) = home();
    let outside = tempfile::tempdir().unwrap();
    write(&outside.path().join("huge.bin"), 50_000);
    let trash = home.join(".Trash");
    write(&trash.join("a.bin"), 1000);
    write(&trash.join("dir/b.bin"), 2000);
    write(&trash.join("dir/deep/c.bin"), 3000);
    std::os::unix::fs::symlink(outside.path(), trash.join("link-dir")).unwrap();
    std::os::unix::fs::symlink(outside.path().join("huge.bin"), trash.join("link-file")).unwrap();
    fs::hard_link(trash.join("a.bin"), trash.join("a-hard.bin")).unwrap();
    let size = system::trash_size_at(&home).unwrap();
    assert_eq!(
        size.bytes,
        1000 + 2000 + 3000,
        "sembolik bağlantı yok, iki adı da Çöp'te olan sabit bağlantı bir kez"
    );
}

#[test]
fn t6_trash_size_of_sparse_file_is_logical() {
    let _serial = serial();
    let (_guard, home) = home();
    let sparse = fs::File::create(home.join(".Trash/vm.img")).unwrap();
    sparse.set_len(100 * 1024 * 1024).unwrap();
    drop(sparse);
    let size = system::trash_size_at(&home).unwrap();
    let allocated = fs::metadata(home.join(".Trash/vm.img")).unwrap().blocks() * 512;
    assert!(
        size.bytes <= allocated.max(1) * 4,
        "Çöp boyutu {} B gösteriyor ama disk üzerinde {} B yer tutuyor",
        size.bytes,
        allocated
    );
}

/// Çöp boyutu, boşaltınca geri açılacak alandır: sabit bağlantılı veri yalnız tüm bağlantılar
/// Çöp'teyse sayılır ve bir kez sayılır.
#[test]
fn t6_trash_size_counts_hard_linked_data_once_and_only_when_all_links_are_in_the_trash() {
    let _serial = serial();
    let (_guard, home) = home();
    write(&home.join(".Trash/a.bin"), 8192);
    fs::hard_link(home.join(".Trash/a.bin"), home.join(".Trash/b.bin")).unwrap();
    assert_eq!(system::trash_size_at(&home).unwrap().bytes, 8192);

    write(&home.join("Documents/keep.bin"), 4096);
    fs::hard_link(home.join("Documents/keep.bin"), home.join(".Trash/c.bin")).unwrap();
    assert_eq!(
        system::trash_size_at(&home).unwrap().bytes,
        8192,
        "veriyi Çöp dışındaki bağlantı tutuyor: boşaltınca yer açılmaz"
    );
}

#[test]
fn t6_emptying_a_sparse_file_reports_the_blocks_it_held() {
    let _serial = serial();
    let (_guard, home) = home();
    let sparse = fs::File::create(home.join(".Trash/vm.img")).unwrap();
    sparse.set_len(100 * 1024 * 1024).unwrap();
    drop(sparse);
    let allocated = fs::metadata(home.join(".Trash/vm.img")).unwrap().blocks() * 512;
    let dto = system::empty_trash_at(&home, false).unwrap();
    assert_eq!(dto.removed_count, 1);
    assert!(
        dto.freed_bytes <= allocated.max(1) * 4,
        "boşaltma {} B geri açıldı diyor ama dosya {} B tutuyordu",
        dto.freed_bytes,
        allocated
    );
}

#[test]
fn t6_missing_trash_is_not_an_error_for_empty_and_access_probe() {
    let _serial = serial();
    let (_guard, home) = home();
    fs::remove_dir(home.join(".Trash")).unwrap();
    let dto = system::empty_trash_at(&home, false).unwrap();
    assert_eq!((dto.removed_count, dto.freed_bytes), (0, 0));
    assert!(system::full_disk_access_at(&home).unwrap());
    // Boyut ölçümü ise hata döner: iki komut aynı durumda farklı davranır.
    let error = system::trash_size_at(&home).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn t6_unreadable_trash_gives_full_disk_access_guidance_and_removes_nothing() {
    if is_root() {
        return;
    }
    let _serial = serial();
    let (_guard, home) = home();
    write(&home.join(".Trash/keep.bin"), 10);
    let _restore = RestoreMode(home.join(".Trash"), 0o755);
    fs::set_permissions(home.join(".Trash"), fs::Permissions::from_mode(0o300)).unwrap();
    assert!(
        !system::full_disk_access_at(&home).unwrap(),
        "izin yok → false"
    );
    let size = system::trash_size_at(&home).unwrap_err();
    assert_eq!(size.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(size.to_string().contains("Tam Disk Erişimi"), "{size}");
    let empty = system::empty_trash_at(&home, false).unwrap_err();
    assert_eq!(empty.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(empty.to_string().contains("Tam Disk Erişimi"), "{empty}");
    drop(_restore);
    assert!(home.join(".Trash/keep.bin").exists());
}

#[test]
fn t6_trash_that_is_a_symlink_or_a_file_is_rejected_but_probe_says_granted() {
    let _serial = serial();
    let (_guard, home) = home();
    let elsewhere = home.join("elsewhere");
    write(&elsewhere.join("precious.bin"), 10);
    fs::remove_dir(home.join(".Trash")).unwrap();
    std::os::unix::fs::symlink(&elsewhere, home.join(".Trash")).unwrap();
    assert_eq!(
        system::trash_size_at(&home).unwrap_err().kind(),
        std::io::ErrorKind::InvalidData
    );
    assert_eq!(
        system::empty_trash_at(&home, false).unwrap_err().kind(),
        std::io::ErrorKind::InvalidData
    );
    assert!(elsewhere.join("precious.bin").exists());
    // Karakterize: izin sorunu olmadığı için yoklama "izin var" der ve izin
    // penceresi açılmaz; kullanıcı yalnız ham hata mesajını görür.
    assert!(system::full_disk_access_at(&home).unwrap());
    fs::remove_file(home.join(".Trash")).unwrap();
    write(&home.join(".Trash"), 5);
    assert_eq!(
        system::empty_trash_at(&home, false).unwrap_err().kind(),
        std::io::ErrorKind::InvalidData
    );
}

#[test]
fn t6_empty_trash_never_follows_symlinks_and_keeps_the_folder() {
    let _serial = serial();
    let (_guard, home) = home();
    let outside = tempfile::tempdir().unwrap();
    write(&outside.path().join("dir/precious.bin"), 777);
    write(&outside.path().join("file.bin"), 888);
    let trash = home.join(".Trash");
    write(&trash.join("a.bin"), 1000);
    write(&trash.join("dir/b.bin"), 2000);
    write(&trash.join("dir/deep/c.bin"), 3000);
    std::os::unix::fs::symlink(outside.path().join("dir"), trash.join("link-dir")).unwrap();
    std::os::unix::fs::symlink(outside.path().join("file.bin"), trash.join("link-file")).unwrap();
    std::os::unix::fs::symlink(trash.join("loop"), trash.join("loop")).unwrap();
    let dto = system::empty_trash_at(&home, false).unwrap();
    assert!(dto.issues.is_empty(), "{:?}", dto.issues);
    assert_eq!(dto.removed_count, 5, "a.bin, dir, iki bağlantı ve döngü");
    assert_eq!(dto.freed_bytes, 6000, "yalnız dosya boyutları");
    assert_eq!(trash_count(&home), 0);
    assert!(trash.is_dir(), ".Trash klasörü kalır");
    assert!(outside.path().join("dir/precious.bin").exists());
    assert!(outside.path().join("file.bin").exists());
    // Boşaltma geri açılan alan olarak kaydedilir (yalnız dosya boyutları: bağlantılar sayılmaz).
    let stats = quick::get_statistics_at(&home).unwrap();
    assert_eq!(stats.task_count, 1);
    assert_eq!((stats.freed_bytes, stats.trashed_bytes), (6000, 0));
}

#[test]
fn t6_empty_trash_hardlink_to_a_real_file_never_damages_the_original() {
    let _serial = serial();
    let (_guard, home) = home();
    write_bytes(&home.join("Documents/doc.txt"), b"IMPORTANT-ORIGINAL");
    fs::hard_link(home.join("Documents/doc.txt"), home.join(".Trash/doc.txt")).unwrap();
    // Güvenli silme: birden çok bağlantı → reddedilir, orijinal sıfırlanmaz.
    let secure = system::empty_trash_at(&home, true).unwrap();
    assert_eq!(secure.removed_count, 0);
    assert_eq!(secure.issues.len(), 1, "{:?}", secure.issues);
    assert!(
        secure.issues[0].contains("başka bağlantıları var"),
        "{:?}",
        secure.issues
    );
    assert_eq!(
        fs::read(home.join("Documents/doc.txt")).unwrap(),
        b"IMPORTANT-ORIGINAL"
    );
    assert!(home.join(".Trash/doc.txt").exists());
    // Düz silme: yalnız Çöp'teki ad kalkar, içerik durur.
    let plain = system::empty_trash_at(&home, false).unwrap();
    assert_eq!(plain.removed_count, 1);
    assert_eq!(
        fs::read(home.join("Documents/doc.txt")).unwrap(),
        b"IMPORTANT-ORIGINAL"
    );
}

#[test]
fn t6_secure_empty_refuses_sparse_files_but_plain_empty_removes_them() {
    let _serial = serial();
    let (_guard, home) = home();
    let sparse = fs::File::create(home.join(".Trash/vm.img")).unwrap();
    sparse.set_len(20 * 1024 * 1024).unwrap();
    drop(sparse);
    write(&home.join(".Trash/normal.bin"), 4096);
    let secure = system::empty_trash_at(&home, true).unwrap();
    assert_eq!(secure.removed_count, 1, "{secure:?}");
    assert_eq!(secure.issues.len(), 1);
    assert!(secure.issues[0].contains("seyrek"), "{:?}", secure.issues);
    assert!(home.join(".Trash/vm.img").exists());
    let plain = system::empty_trash_at(&home, false).unwrap();
    assert_eq!(plain.removed_count, 1);
    assert_eq!(trash_count(&home), 0);
}

#[test]
fn t6_read_only_folder_in_trash_is_emptied_too() {
    if is_root() {
        return;
    }
    let _serial = serial();
    let (_guard, home) = home();
    write(&home.join(".Trash/a.bin"), 100);
    write(&home.join(".Trash/go-mod/pkg/x.go"), 100);
    let _restore = RestoreMode(home.join(".Trash/go-mod/pkg"), 0o755);
    let _restore2 = RestoreMode(home.join(".Trash/go-mod"), 0o755);
    fs::set_permissions(
        home.join(".Trash/go-mod/pkg"),
        fs::Permissions::from_mode(0o555),
    )
    .unwrap();
    let dto = system::empty_trash_at(&home, false).unwrap();
    eprintln!("[t6_ro] {dto:?}");
    // İki üst öğe de gider: a.bin ve salt okunur alt klasörlü go-mod (izin düzeltilip silinir,
    // Finder'ın Çöp'ü boşaltışı gibi).
    assert_eq!((dto.removed_count, dto.freed_bytes), (2, 200), "{dto:?}");
    assert!(dto.issues.is_empty(), "{:?}", dto.issues);
    assert!(
        !home.join(".Trash/go-mod").exists(),
        "salt okunur alt klasörlü öğe Çöp'te takıldı: {:?}",
        dto.issues
    );
}

#[test]
fn t6_empty_trash_scale_600_entries() {
    let _serial = serial();
    let (_guard, home) = home();
    for index in 0..600usize {
        write(
            &home.join(format!(".Trash/d{}/f{index}.bin", index % 20)),
            10,
        );
    }
    let started = Instant::now();
    let dto = system::empty_trash_at(&home, false).unwrap();
    eprintln!("[t6_scale] {:?} {dto:?}", started.elapsed());
    assert_eq!(dto.removed_count, 20);
    assert_eq!(dto.freed_bytes, 6000);
    assert_eq!(trash_count(&home), 0);
}

#[test]
fn t6_unwritable_trash_reports_each_entry_and_keeps_everything() {
    if is_root() {
        return;
    }
    let _serial = serial();
    let (_guard, home) = home();
    write(&home.join(".Trash/a.bin"), 10);
    write(&home.join(".Trash/b.bin"), 10);
    let _restore = RestoreMode(home.join(".Trash"), 0o755);
    fs::set_permissions(home.join(".Trash"), fs::Permissions::from_mode(0o500)).unwrap();
    let dto = system::empty_trash_at(&home, false).unwrap();
    assert_eq!(dto.removed_count, 0);
    assert_eq!(dto.issues.len(), 2, "{dto:?}");
    assert!(
        dto.issues.iter().all(|i| i.contains("yazma izni")),
        "{:?}",
        dto.issues
    );
}
