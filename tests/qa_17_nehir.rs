//! Persona 17 (Nehir): veri güvenliği ve sınır durumu testleri.
//!
//! Yalnız `*_at` / `*_with_mode` dikişleri ve saf modüller; her test kendi
//! `tempfile::tempdir()` sahte evinde çalışır. Gerçek `HOME`, gerçek Çöp,
//! `launchctl`, `osascript` ve yardımcı (helper) yoktur. Kalıcı silme yalnız
//! tempdir içindedir. Küresel durumlar (`LAST_SCAN`, Disk Haritası, klasör
//! durum haritası, tarayıcı önbelleği) için tüm testler tek kilit altında koşar.
//!
//! Hata gösteren testler `#[ignore = "BUG P17-B<k>: ..."]` ile işaretlidir ve
//! `cargo test --test qa_17_nehir -- --ignored <ad>` ile kırmızı görülür.
#![allow(dead_code)]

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

use std::{
    cell::Cell,
    ffi::{CString, OsStr, OsString},
    fs, io,
    os::unix::{
        ffi::{OsStrExt, OsStringExt},
        fs::{MetadataExt, PermissionsExt, symlink},
    },
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError, atomic::AtomicBool},
    time::{Duration, SystemTime},
};

use model::DisposalMode;
use tauri_commands::{
    apps as apps_cmd, browser as browser_cmd, disk_map as dm, folders as fo, quick as qk,
};

// ---------------------------------------------------------------------------
// Ortak yardımcılar
// ---------------------------------------------------------------------------

fn serial() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Sandbox {
    _guard: tempfile::TempDir,
    root: PathBuf,
    home: PathBuf,
    outside: PathBuf,
}

/// `root/home` sahte ev, `root/outside` evin DIŞINDA kalan "kurban" klasör.
fn sandbox() -> Sandbox {
    let guard = tempfile::tempdir().unwrap();
    let root = guard.path().canonicalize().unwrap();
    let home = root.join("home");
    let outside = root.join("outside");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&outside).unwrap();
    Sandbox {
        _guard: guard,
        root,
        home,
        outside,
    }
}

fn make_trash(home: &Path) {
    fs::create_dir_all(home.join(".Trash")).unwrap();
}

fn trash_names(home: &Path) -> Vec<String> {
    match fs::read_dir(home.join(".Trash")) {
        Ok(entries) => entries
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect(),
        Err(_) => Vec::new(),
    }
}

fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn age(path: &Path, days: u64) {
    set_mtime(path, SystemTime::now() - Duration::from_secs(days * 86_400));
}

fn set_mtime(path: &Path, time: SystemTime) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(time)
        .unwrap();
}

fn mtime(path: &Path) -> SystemTime {
    fs::symlink_metadata(path).unwrap().modified().unwrap()
}

/// `Library/Caches/<rel>` altına `days` gün yaşında dosya yazar.
fn cache(home: &Path, rel: &str, bytes: &[u8], days: u64) -> PathBuf {
    let path = home.join("Library/Caches").join(rel);
    write(&path, bytes);
    age(&path, days);
    support::own_cache_of(&path);
    path
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|meta| meta.file_type().is_symlink())
        .unwrap_or(false)
}

fn present(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// Sürücüde izin değişikliğini test sonunda geri alır (tempdir silinebilsin).
struct Chmod {
    path: PathBuf,
    restore: u32,
}

impl Drop for Chmod {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(self.restore));
    }
}

fn chmod(path: &Path, mode: u32, restore: u32) -> Chmod {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    Chmod {
        path: path.to_path_buf(),
        restore,
    }
}

fn chflags(path: &Path, flags: u32) -> io::Result<()> {
    let c_path = CString::new(path.as_os_str().as_bytes()).unwrap();
    // SAFETY: NUL ile biten geçerli yol; yalnız tempdir içindeki dosya.
    let result = unsafe { libc::chflags(c_path.as_ptr(), flags as libc::c_uint) };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// `uchg` (değişmez bayrak) test sonunda kalkar.
struct Immutable(PathBuf);

impl Drop for Immutable {
    fn drop(&mut self) {
        let _ = chflags(&self.0, 0);
    }
}

fn candidates(home: &Path) -> Vec<scanner::FileCandidate> {
    scanner::scan(
        &scanner::ScanConfig::for_home(
            home.to_path_buf(),
            Duration::from_secs(7 * 86_400),
            SystemTime::now(),
        ),
        &AtomicBool::new(false),
        |_| {},
    )
    .candidates
}

fn find_candidate(home: &Path, relative: &str) -> scanner::FileCandidate {
    candidates(home)
        .into_iter()
        .find(|candidate| candidate.relative_path == Path::new(relative))
        .unwrap_or_else(|| panic!("aday bulunamadı: {relative}"))
}

fn disk_scan(home: &Path, folder: &str) -> dm::DiskMapScanDto {
    dm::scan_disk_map_at(home, Path::new(folder), &AtomicBool::new(false), |_| {}).unwrap()
}

fn seg(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| (*part).to_owned()).collect()
}

fn child_names(dto: &dm::DiskNodeDto) -> Vec<String> {
    let mut names: Vec<String> = dto
        .children
        .iter()
        .filter(|child| child.kind != scanner::disk_map::NodeKind::Folded)
        .map(|child| child.name.clone())
        .collect();
    names.sort();
    names
}

fn dup_scan(home: &Path, folder: &str) -> fo::DuplicateScanDto {
    fo::scan_duplicates_at(home, Path::new(folder)).unwrap()
}

fn select_all_but(
    scan: &fo::DuplicateScanDto,
    group: usize,
    keep_suffix: &str,
) -> fo::DuplicateCleanSelection {
    let files = &scan.groups[group].files;
    let keep_index = files
        .iter()
        .position(|file| file.path.ends_with(keep_suffix))
        .unwrap_or_else(|| panic!("saklanacak kopya yok: {keep_suffix}"));
    fo::DuplicateCleanSelection {
        group_index: group,
        keep_index,
        remove_indexes: (0..files.len())
            .filter(|index| *index != keep_index)
            .collect(),
    }
}

fn operations(home: &Path) -> u64 {
    qk::get_statistics_at(home).unwrap().task_count
}

const DUP_SIZE: usize = 1_100_000;

// ---------------------------------------------------------------------------
// Görev 1: sembolik bağlantılar
// ---------------------------------------------------------------------------

#[test]
fn n01_quick_scan_and_clean_never_follow_symlinks() {
    let _s = serial();
    let sb = sandbox();
    let caches = sb.home.join("Library/Caches");
    cache(&sb.home, "com.ornek.app/real.bin", &[1; 64], 30);
    write(&sb.outside.join("secret.bin"), b"SECRET-DATA");
    age(&sb.outside.join("secret.bin"), 30);
    write(&sb.outside.join("dir/big.bin"), &[2; 4096]);
    age(&sb.outside.join("dir/big.bin"), 30);
    symlink(
        sb.outside.join("secret.bin"),
        caches.join("com.ornek.app/link_file.bin"),
    )
    .unwrap();
    symlink(sb.outside.join("dir"), caches.join("link_dir")).unwrap();
    symlink("real.bin", caches.join("com.ornek.app/rel_link.bin")).unwrap();
    symlink("/nonexistent/maccare-qa-target", caches.join("dangling")).unwrap();

    let scan = qk::start_quick_scan_at(&sb.home).unwrap();
    assert_eq!(scan.total_items, 1, "yalnız gerçek dosya aday: {scan:?}");
    assert_eq!(scan.total_bytes, 64);

    let report =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Delete)).unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
    assert_eq!(report.failed_count, 0, "{report:?}");
    assert!(!present(&caches.join("com.ornek.app/real.bin")));
    assert_eq!(
        fs::read(sb.outside.join("secret.bin")).unwrap(),
        b"SECRET-DATA"
    );
    assert!(sb.outside.join("dir/big.bin").is_file());
    for link in [
        "com.ornek.app/link_file.bin",
        "link_dir",
        "com.ornek.app/rel_link.bin",
        "dangling",
    ] {
        assert!(
            is_symlink(&caches.join(link)),
            "{link} bağlantısı değişmemeli"
        );
    }
}

#[test]
fn n02_symlinked_scan_roots_are_refused_and_targets_untouched() {
    let _s = serial();
    // (a) Library/Caches bir symlink.
    let sb = sandbox();
    write(&sb.outside.join("caches/old.bin"), &[7; 128]);
    age(&sb.outside.join("caches/old.bin"), 30);
    fs::create_dir_all(sb.home.join("Library")).unwrap();
    symlink(sb.outside.join("caches"), sb.home.join("Library/Caches")).unwrap();
    let scan = qk::start_quick_scan_at(&sb.home).unwrap();
    assert_eq!(scan.total_items, 0, "{scan:?}");
    assert!(
        scan.issues
            .iter()
            .any(|issue| issue.contains("Önbellekler")),
        "reddedilen kök sessiz kalmamalı: {:?}",
        scan.issues
    );
    let report =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Delete)).unwrap();
    assert_eq!(report.moved_count, 0);
    assert!(sb.outside.join("caches/old.bin").is_file());

    // (b) `Library` bir symlink.
    let sb = sandbox();
    write(&sb.outside.join("lib/Caches/old.bin"), &[7; 128]);
    age(&sb.outside.join("lib/Caches/old.bin"), 30);
    symlink(sb.outside.join("lib"), sb.home.join("Library")).unwrap();
    let scan = qk::start_quick_scan_at(&sb.home).unwrap();
    assert_eq!(scan.total_items, 0, "{scan:?}");
    assert!(sb.outside.join("lib/Caches/old.bin").is_file());
}

#[test]
fn n03_directory_or_file_swapped_for_symlink_after_scan_is_refused() {
    let _s = serial();
    let sb = sandbox();
    let caches = sb.home.join("Library/Caches");
    let a = cache(&sb.home, "sub_in/file.bin", &[3; 32], 30);
    cache(&sb.home, "sub_out/file.bin", &[4; 32], 30);
    let c = cache(&sb.home, "com.ornek.app/plain.bin", &[5; 32], 30);
    write(&sb.outside.join("sub_out/file.bin"), &[4; 32]);
    write(&sb.outside.join("victim.bin"), &[5; 32]);
    age(&sb.outside.join("victim.bin"), 30);

    let scan = qk::start_quick_scan_at(&sb.home).unwrap();
    assert_eq!(scan.total_items, 3);

    // (a) klasör sandbox İÇİNDE bir symlink olur (cap-std izler, MacCare reddeder).
    fs::rename(caches.join("sub_in"), caches.join("sub_in_real")).unwrap();
    symlink("sub_in_real", caches.join("sub_in")).unwrap();
    // (b) klasör evin DIŞINA işaret eden symlink olur.
    fs::remove_dir_all(caches.join("sub_out")).unwrap();
    symlink(sb.outside.join("sub_out"), caches.join("sub_out")).unwrap();
    // (c) dosyanın kendisi dışarıdaki bir dosyaya symlink olur.
    fs::remove_file(&c).unwrap();
    symlink(sb.outside.join("victim.bin"), &c).unwrap();

    let report =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Delete)).unwrap();
    assert_eq!(report.moved_count, 0, "{report:?}");
    assert_eq!(report.failed_count, 3, "{report:?}");
    assert_eq!(report.freed_bytes, 0);
    assert!(caches.join("sub_in_real/file.bin").is_file(), "{a:?}");
    assert!(sb.outside.join("sub_out/file.bin").is_file());
    assert!(sb.outside.join("victim.bin").is_file());
    assert!(is_symlink(&c));
}

#[test]
fn n04_duplicates_skip_symlinks_and_reject_symlinked_roots() {
    let _s = serial();
    let sb = sandbox();
    let data = vec![9u8; DUP_SIZE];
    write(&sb.home.join("Downloads/a.bin"), &data);
    write(&sb.home.join("Downloads/b.bin"), &data);
    symlink(
        sb.home.join("Downloads/a.bin"),
        sb.home.join("Downloads/link_a.bin"),
    )
    .unwrap();
    write(&sb.outside.join("copy/c.bin"), &data);
    symlink(sb.outside.join("copy"), sb.home.join("Downloads/linkdir")).unwrap();

    let scan = dup_scan(&sb.home, "Downloads");
    assert_eq!(scan.groups.len(), 1, "{scan:?}");
    let paths: Vec<&str> = scan.groups[0]
        .files
        .iter()
        .map(|f| f.path.as_str())
        .collect();
    assert_eq!(paths.len(), 2, "symlink kopya sayılmamalı: {paths:?}");
    assert!(paths.iter().all(|path| !path.contains("link")), "{paths:?}");

    let selection = select_all_but(&scan, 0, "a.bin");
    let report = fo::clean_duplicates_with_mode(
        &sb.home,
        &sb.home,
        scan.state_id,
        &[selection],
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
    assert!(sb.home.join("Downloads/a.bin").is_file());
    assert!(!present(&sb.home.join("Downloads/b.bin")));
    assert!(sb.outside.join("copy/c.bin").is_file());
    assert!(is_symlink(&sb.home.join("Downloads/link_a.bin")));

    // Kök symlink / aradaki bileşen symlink: tarama reddedilir.
    symlink(sb.home.join("Downloads"), sb.home.join("alias")).unwrap();
    assert!(fo::scan_duplicates_at(&sb.home, &sb.home.join("alias")).is_err());
    fs::create_dir_all(sb.home.join("Downloads/sub")).unwrap();
    assert!(fo::scan_duplicates_at(&sb.home, &sb.home.join("alias/sub")).is_err());
    assert!(fo::scan_photos_at(&sb.home, &sb.home.join("alias")).is_err());
    assert!(
        dm::scan_disk_map_at(
            &sb.home,
            &sb.home.join("alias"),
            &AtomicBool::new(false),
            |_| {}
        )
        .is_err()
    );
}

#[test]
fn n05_disk_map_skips_symlinks_and_refuses_swapped_directories() {
    let _s = serial();
    for mode in [DisposalMode::Trash, DisposalMode::Delete] {
        let sb = sandbox();
        make_trash(&sb.home);
        write(&sb.home.join("Downloads/real/x.bin"), &[1; 100]);
        write(&sb.home.join("Downloads/p/q/f.bin"), &[2; 100]);
        write(&sb.outside.join("big/huge.bin"), &[3; 100_000]);
        write(&sb.outside.join("swap/x.bin"), &[1; 100]);
        write(&sb.outside.join("pq/q/f.bin"), &[2; 100]);
        symlink(sb.outside.join("big"), sb.home.join("Downloads/link")).unwrap();
        symlink(
            sb.outside.join("big/huge.bin"),
            sb.home.join("Downloads/flink"),
        )
        .unwrap();

        let scan = disk_scan(&sb.home, "Downloads");
        assert_eq!(child_names(&scan.root), vec!["p", "real"], "{mode:?}");
        assert_eq!(scan.root.files, 2, "symlink hedefi sayılmamalı");
        assert_eq!(scan.root.logical, 200);

        // Ağaçta olmayan symlink adı hedefe ulaşamaz.
        let report = dm::trash_disk_map_items_with_mode(
            &sb.home,
            scan.scan_id,
            &[seg(&["link"]), seg(&["flink"]), seg(&["link", "huge.bin"])],
            mode,
        )
        .unwrap();
        assert_eq!(report.moved_count, 0, "{report:?}");
        assert_eq!(report.issues.len(), 3, "{report:?}");
        assert!(sb.outside.join("big/huge.bin").is_file());

        // Tarama sonrası: `real` klasörü symlink ile değişir; `p` bir üst bileşen olarak.
        fs::rename(
            sb.home.join("Downloads/real"),
            sb.home.join("Downloads/real_moved"),
        )
        .unwrap();
        symlink(sb.outside.join("swap"), sb.home.join("Downloads/real")).unwrap();
        fs::rename(
            sb.home.join("Downloads/p"),
            sb.home.join("Downloads/p_moved"),
        )
        .unwrap();
        symlink(sb.outside.join("pq"), sb.home.join("Downloads/p")).unwrap();
        let report = dm::trash_disk_map_items_with_mode(
            &sb.home,
            scan.scan_id,
            &[seg(&["real"]), seg(&["p", "q", "f.bin"]), seg(&["p", "q"])],
            mode,
        )
        .unwrap();
        assert_eq!(report.moved_count, 0, "{mode:?}: {report:?}");
        assert!(sb.outside.join("swap/x.bin").is_file(), "{mode:?}");
        assert!(sb.outside.join("pq/q/f.bin").is_file(), "{mode:?}");
        assert!(sb.home.join("Downloads/real_moved/x.bin").is_file());
        assert!(sb.home.join("Downloads/p_moved/q/f.bin").is_file());
        assert!(is_symlink(&sb.home.join("Downloads/real")));
        assert!(
            trash_names(&sb.home).is_empty(),
            "{mode:?}: Çöp'e bir şey girmemeli"
        );
    }
    // Kök symlink ise tarama reddedilir.
    let sb = sandbox();
    write(&sb.outside.join("x.bin"), &[1; 10]);
    symlink(&sb.outside, sb.home.join("Downloads")).unwrap();
    assert!(
        dm::scan_disk_map_at(
            &sb.home,
            Path::new("Downloads"),
            &AtomicBool::new(false),
            |_| {}
        )
        .is_err()
    );
}

// ---------------------------------------------------------------------------
// Görev 2: hard link
// ---------------------------------------------------------------------------

#[test]
fn n06_hard_linked_cache_file_is_never_zeroed_by_secure_delete() {
    let _s = serial();
    let sb = sandbox();
    let x = cache(
        &sb.home,
        "com.ornek.a/x.bin",
        b"HARD-LINKED-USER-DOCUMENT",
        30,
    );
    let keep = sb.home.join("Documents/keep.bin");
    fs::create_dir_all(keep.parent().unwrap()).unwrap();
    fs::hard_link(&x, &keep).unwrap();

    let scan = qk::start_quick_scan_at(&sb.home).unwrap();
    assert_eq!(scan.total_items, 1);
    let report =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::SecureDelete))
            .unwrap();
    assert_eq!(report.moved_count, 0, "{report:?}");
    assert_eq!(report.failed_count, 1, "{report:?}");
    assert!(
        report.issues[0].contains("başka bağlantıları var")
            && report.issues[0].contains("hiçbir şey silinmedi"),
        "{:?}",
        report.issues
    );
    assert_eq!(fs::read(&keep).unwrap(), b"HARD-LINKED-USER-DOCUMENT");
    assert!(x.is_file());
    assert_eq!(fs::metadata(&x).unwrap().nlink(), 2);

    // Düz silme yalnız önbellek bağlantısını kaldırır; belge sağlam kalır.
    qk::start_quick_scan_at(&sb.home).unwrap();
    let report =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Delete)).unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
    assert!(!present(&x));
    assert_eq!(fs::read(&keep).unwrap(), b"HARD-LINKED-USER-DOCUMENT");
}

#[test]
fn n07_quick_scan_counts_a_hard_linked_file_once() {
    let _s = serial();
    let sb = sandbox();
    let x = cache(&sb.home, "com.ornek.p/x.bin", &[5; 4096], 30);
    let y = sb.home.join("Library/Caches/com.ornek.q/y.bin");
    support::own_cache_of(&y);
    fs::create_dir_all(y.parent().unwrap()).unwrap();
    fs::hard_link(&x, y).unwrap();
    let scan = qk::start_quick_scan_at(&sb.home).unwrap();
    // Disk Haritası aynı dosyayı tek sayar (n09); aynı veri 4096 bayttır, 8192 değil.
    assert_eq!(scan.total_bytes, 4096, "{scan:?}");
}

/// Sabit bağlantılı iki yol tek veridir: Hızlı Tarama toplamı da, o ikisini temizleyince geri
/// gelen alan da 4096 bayttır (ilk bağlantı 0, son bağlantı tamamını geri açar).
#[test]
fn n07b_hard_links_are_counted_once_in_the_scan_and_free_the_data_once() {
    let _s = serial();
    let sb = sandbox();
    let x = cache(&sb.home, "com.ornek.p/x.bin", &[5; 4096], 30);
    let y = sb.home.join("Library/Caches/com.ornek.q/y.bin");
    support::own_cache_of(&y);
    fs::create_dir_all(y.parent().unwrap()).unwrap();
    fs::hard_link(&x, y).unwrap();
    let scan = qk::start_quick_scan_at(&sb.home).unwrap();
    assert_eq!(scan.total_items, 2, "iki yol iki aday");
    let caches = scan
        .categories
        .iter()
        .find(|c| c.category == "Caches")
        .unwrap();
    assert_eq!(
        (caches.item_count, caches.total_bytes),
        (2, 4096),
        "{scan:?}"
    );

    let report =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Delete)).unwrap();
    assert_eq!(report.moved_count, 2, "{report:?}");
    assert_eq!(report.freed_bytes, 4096, "{report:?}");
}

#[test]
fn n08_duplicates_do_not_report_hard_links_of_one_inode_as_duplicates() {
    let _s = serial();
    let sb = sandbox();
    let data = vec![6u8; DUP_SIZE];
    write(&sb.home.join("Downloads/orig.bin"), &data);
    fs::hard_link(
        sb.home.join("Downloads/orig.bin"),
        sb.home.join("Downloads/link.bin"),
    )
    .unwrap();
    let scan = dup_scan(&sb.home, "Downloads");
    assert!(
        scan.groups.is_empty(),
        "aynı inode çift sayılmamalı: {:?}",
        scan.groups
    );
}

#[test]
fn n08b_hard_linked_duplicate_pair_is_refused_by_secure_delete_and_data_survives() {
    let _s = serial();
    let sb = sandbox();
    let data = vec![6u8; DUP_SIZE];
    write(&sb.home.join("Downloads/orig.bin"), &data);
    fs::hard_link(
        sb.home.join("Downloads/orig.bin"),
        sb.home.join("Downloads/link.bin"),
    )
    .unwrap();
    // Gerçek (ayrı inode) bir kopya da olsun: grup üç dosya.
    write(&sb.home.join("Downloads/real_copy.bin"), &data);
    let scan = dup_scan(&sb.home, "Downloads");
    assert_eq!(scan.groups.len(), 1);
    let selection = select_all_but(&scan, 0, "real_copy.bin");
    let report = fo::clean_duplicates_with_mode(
        &sb.home,
        &sb.home,
        scan.state_id,
        &[selection],
        DisposalMode::SecureDelete,
    )
    .unwrap();
    // Aynı inode'a giden iki yol tek kayıt sayılır (P17-B2): grup {link.bin, real_copy.bin}.
    assert_eq!(report.moved_count, 0, "{report:?}");
    assert_eq!(report.issues.len(), 1, "{report:?}");
    assert!(
        report
            .issues
            .iter()
            .all(|i| i.contains("başka bağlantıları var")),
        "{report:?}"
    );
    assert_eq!(fs::read(sb.home.join("Downloads/orig.bin")).unwrap(), data);
    assert_eq!(fs::read(sb.home.join("Downloads/link.bin")).unwrap(), data);
    assert_eq!(report.freed_bytes, 0);
}

#[test]
fn n09_disk_map_counts_a_hard_link_once_and_delete_keeps_the_other_link() {
    let _s = serial();
    let sb = sandbox();
    write(&sb.home.join("Downloads/a/x.bin"), &[8; 4096]);
    fs::create_dir_all(sb.home.join("Downloads/b")).unwrap();
    fs::hard_link(
        sb.home.join("Downloads/a/x.bin"),
        sb.home.join("Downloads/b/y.bin"),
    )
    .unwrap();
    let scan = disk_scan(&sb.home, "Downloads");
    assert_eq!(scan.root.files, 1, "{scan:?}");
    assert_eq!(scan.root.logical, 4096);
    assert_eq!(scan.kinds.iter().map(|k| k.count).sum::<u64>(), 1);

    // Ağaçta görünen tek yol silinir; öteki bağlantı ve veri kalır.
    let visible: Vec<String> = {
        let top = &scan.top_files;
        assert_eq!(top.len(), 1);
        top[0].path.clone()
    };
    let report = dm::trash_disk_map_items_with_mode(
        &sb.home,
        scan.scan_id,
        std::slice::from_ref(&visible),
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
    let survivors = [
        sb.home.join("Downloads/a/x.bin"),
        sb.home.join("Downloads/b/y.bin"),
    ];
    assert_eq!(survivors.iter().filter(|p| present(p)).count(), 1);
    let survivor = survivors.iter().find(|p| present(p)).unwrap();
    assert_eq!(fs::read(survivor).unwrap(), vec![8u8; 4096]);
    assert_eq!(fs::metadata(survivor).unwrap().nlink(), 1);
}

#[test]
fn n09b_freed_bytes_do_not_claim_space_that_a_surviving_hard_link_still_holds() {
    let _s = serial();
    let sb = sandbox();
    write(&sb.home.join("Downloads/a/x.bin"), &[8; 4096]);
    fs::create_dir_all(sb.home.join("Downloads/b")).unwrap();
    fs::hard_link(
        sb.home.join("Downloads/a/x.bin"),
        sb.home.join("Downloads/b/y.bin"),
    )
    .unwrap();
    let scan = disk_scan(&sb.home, "Downloads");
    let visible = scan.top_files[0].path.clone();
    let report = dm::trash_disk_map_items_with_mode(
        &sb.home,
        scan.scan_id,
        &[visible],
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 1);
    assert_eq!(
        report.freed_bytes, 0,
        "veri ikinci bağlantıda duruyor: {report:?}"
    );
}

#[test]
fn n09c_quick_clean_does_not_claim_space_that_a_surviving_hard_link_holds() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    let path = cache(&sb.home, "com.ornek.a/x.bin", &[1; 4096], 30);
    fs::create_dir_all(sb.home.join("Documents")).unwrap();
    fs::hard_link(&path, sb.home.join("Documents/keep.bin")).unwrap();
    qk::start_quick_scan_at(&sb.home).unwrap();
    let report =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Delete)).unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
    assert_eq!(
        report.freed_bytes, 0,
        "veri öteki bağlantıda duruyor: {report:?}"
    );
    assert!(sb.home.join("Documents/keep.bin").is_file());
}

// ---------------------------------------------------------------------------
// Görev 3: Unicode ve sınır adları
// ---------------------------------------------------------------------------

fn tricky_names() -> Vec<(&'static str, String)> {
    vec![
        ("nfc-tr", "Çalışma Ğüşöç İI ığ.bin".to_owned()),
        (
            "nfd-tr",
            "C\u{327}alıs\u{327}ma g\u{306}u\u{308}.bin".to_owned(),
        ),
        ("emoji", "👩‍💻 rapor 😀🇹🇷.bin".to_owned()),
        ("spaces", "  önce ve sonra  .bin".to_owned()),
        ("newline", "satır\nsonu.bin".to_owned()),
        ("tab", "sekme\tadı.bin".to_owned()),
        ("dots", "...".to_owned()),
        ("dash", "-rf".to_owned()),
        ("shell", "tırnak\"'`$(rm -rf x);.bin".to_owned()),
        ("percent", "%2e%2e%2f.bin".to_owned()),
        ("backslash", "a\\b.bin".to_owned()),
        ("rtl-bidi", "dosya\u{202E}nib.exe".to_owned()),
    ]
}

fn create_named(dir: &Path, names: &[(&'static str, String)], bytes: &[u8]) -> Vec<String> {
    fs::create_dir_all(dir).unwrap();
    let mut created = Vec::new();
    for (label, name) in names {
        match fs::write(dir.join(name), bytes) {
            Ok(()) => created.push(name.clone()),
            Err(error) => eprintln!("[n10] {label}: oluşturulamadı ({error})"),
        }
    }
    created
}

#[test]
fn n10_tricky_names_scan_clean_and_round_trip_through_dtos() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    let names = tricky_names();
    let dir = sb.home.join("Library/Caches/unicode");
    let created = create_named(&dir, &names, &[1; 64]);
    assert!(
        created.len() >= 10,
        "çoğu ad oluşturulabilmeli: {}",
        created.len()
    );
    for name in &created {
        age(&dir.join(name), 30);
    }
    support::own_cache_of(&dir.join(&created[0]));
    let scan = qk::start_quick_scan_at(&sb.home).unwrap();
    assert_eq!(scan.total_items, created.len(), "{scan:?}");
    assert!(scan.issues.is_empty(), "{:?}", scan.issues);

    let report =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.moved_count, created.len(), "{report:?}");
    assert_eq!(report.failed_count, 0, "{report:?}");
    for name in &created {
        assert!(!present(&dir.join(name)), "{name:?} taşınmalı");
    }
    assert_eq!(trash_names(&sb.home).len(), created.len());
}

#[test]
fn n10b_deep_scan_review_items_keep_exact_names_through_json() {
    let _s = serial();
    let sb = sandbox();
    let names = tricky_names();
    let dir = sb.home.join("Downloads");
    let created = create_named(&dir, &names, &[1; 64]);
    for name in &created {
        age(&dir.join(name), 45);
    }
    let result = qk::start_deep_scan_at(
        &sb.home,
        &qk::DeepScanOptions {
            downloads: true,
            large_files: false,
        },
    )
    .unwrap();
    // Kişisel köklerde nokta ile başlayan adlar bilerek listelenmez.
    let visible: Vec<&String> = created
        .iter()
        .filter(|name| !name.starts_with('.'))
        .collect();
    assert_eq!(result.items.len(), visible.len(), "{result:?}");
    let json = serde_json::to_string(&result).unwrap();
    let back: qk::QuickScanResultDto = serde_json::from_str(&json).unwrap();
    for name in visible {
        let expected = format!("~/Downloads/{name}");
        assert!(
            back.items.iter().any(|item| item.path == expected),
            "{expected:?} DTO'da birebir olmalı"
        );
    }
}

#[test]
fn n10c_disk_map_names_round_trip_and_clean_by_exact_name() {
    let _s = serial();
    for mode in [DisposalMode::Trash, DisposalMode::Delete] {
        let sb = sandbox();
        make_trash(&sb.home);
        let names = tricky_names();
        let dir = sb.home.join("Downloads");
        let created = create_named(&dir, &names, &[1; 64]);
        let scan = disk_scan(&sb.home, "Downloads");
        let mut want = created.clone();
        want.sort();
        assert_eq!(child_names(&scan.root), want, "{mode:?}");
        let json = serde_json::to_string(&scan).unwrap();
        let back: dm::DiskMapScanDto = serde_json::from_str(&json).unwrap();
        let paths: Vec<Vec<String>> = back
            .root
            .children
            .iter()
            .map(|c| vec![c.name.clone()])
            .collect();
        let report =
            dm::trash_disk_map_items_with_mode(&sb.home, scan.scan_id, &paths, mode).unwrap();
        assert_eq!(report.moved_count, created.len(), "{mode:?}: {report:?}");
        for name in &created {
            assert!(!present(&dir.join(name)), "{mode:?}: {name:?}");
        }
    }
}

#[test]
fn n10d_apfs_normalization_and_invalid_utf8_names_are_handled_without_panic() {
    let _s = serial();
    let sb = sandbox();
    let dir = sb.home.join("Downloads");
    fs::create_dir_all(&dir).unwrap();
    let nfc = "Çalışma.bin";
    let nfd = "C\u{327}alıs\u{327}ma.bin";
    fs::write(dir.join(nfd), [1u8; 10]).unwrap();
    let insensitive = dir.join(nfc).exists();
    let listed: Vec<OsString> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    eprintln!(
        "[n10d] NFD oluşturuldu; NFC ile erişilebilir={insensitive}; readdir adı NFD mi={}",
        listed[0] == OsStr::new(nfd)
    );
    let scan = disk_scan(&sb.home, "Downloads");
    assert_eq!(scan.root.children.len(), 1);
    // DTO'daki ad geri gönderilince bulunur (arayüz adı olduğu gibi yankılar).
    let echoed = scan.root.children[0].name.clone();
    let report = dm::trash_disk_map_items_with_mode(
        &sb.home,
        scan.scan_id,
        &[vec![echoed]],
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");

    // Geçersiz UTF-8 ad: APFS bunu zaten reddeder (EILSEQ); reddetmezse lossy ad güvenli başarısız olmalı.
    let bad = OsString::from_vec(vec![b'b', 0xFF, b'd', b'.', b'b', b'i', b'n']);
    match fs::write(dir.join(&bad), [2u8; 10]) {
        Err(error) => eprintln!("[n10d] geçersiz UTF-8 ad oluşturulamadı: {error}"),
        Ok(()) => {
            let scan = disk_scan(&sb.home, "Downloads");
            let name = scan.root.children[0].name.clone();
            let report = dm::trash_disk_map_items_with_mode(
                &sb.home,
                scan.scan_id,
                &[vec![name]],
                DisposalMode::Delete,
            )
            .unwrap();
            eprintln!("[n10d] geçersiz UTF-8 adlı öğe: {report:?}");
            assert!(report.moved_count == 0 || !present(&dir.join(&bad)));
        }
    }
}

/// Çöp adı `maccare-<pid>-<n>-<ad>`: 255 baytlık ad sınırı aşılmasın diye ad kesilir, uzantı kalır.
#[test]
fn n10e_255_byte_name_moves_to_trash_with_a_cut_name_that_keeps_its_extension() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    let long = format!("{}.bin", "m".repeat(251));
    assert_eq!(long.len(), 255);
    let path = cache(&sb.home, &format!("com.ornek.c/{long}"), &[1; 64], 30);
    qk::start_quick_scan_at(&sb.home).unwrap();
    let report =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
    assert!(!present(&path));
    let names = trash_names(&sb.home);
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(names[0].len() <= 255, "{} bayt", names[0].len());
    assert!(
        names[0].starts_with("maccare-") && names[0].ends_with(".bin"),
        "{}",
        names[0]
    );
}

/// Kesme UTF-8 karakter sınırında yapılır: çok baytlı adlar geçersiz ada dönüşmez.
#[test]
fn n10g_multibyte_long_names_are_cut_on_a_character_boundary() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    // 3 baytlık karakterler: 83 x 3 + ".bin" = 253 bayt (kaynak ad geçerli), Çöp öneki 255'i aşar.
    let long = format!("{}.bin", "\u{20AC}".repeat(83));
    assert_eq!(long.len(), 253);
    cache(&sb.home, &format!("com.ornek.c/{long}"), &[1; 64], 30);
    qk::start_quick_scan_at(&sb.home).unwrap();
    let report =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
    let raw: Vec<_> = fs::read_dir(sb.home.join(".Trash"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(raw.len(), 1);
    let name = raw[0].to_str().expect("Çöp adı geçerli UTF-8 olmalı");
    assert!(name.len() <= 255, "{} bayt", name.len());
    assert!(name.ends_with(".bin"), "{name}");
}

#[test]
fn n10f_long_file_names_up_to_255_bytes_move_to_trash() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    let long = format!("{}.bin", "m".repeat(251));
    let medium = format!("{}.bin", "n".repeat(245));
    cache(&sb.home, &format!("com.ornek.c/{long}"), &[1; 64], 30);
    cache(&sb.home, &format!("com.ornek.c/{medium}"), &[2; 64], 30);
    qk::start_quick_scan_at(&sb.home).unwrap();
    let report =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.moved_count, 2, "{report:?}");
}

// ---------------------------------------------------------------------------
// Görev 4: tarama ile temizlik arası değişim (TOCTOU)
// ---------------------------------------------------------------------------

/// `target` yoluna, aynı boyut ve mtime'a sahip FARKLI inode'lu dosya koyar.
fn replace_with_lookalike(root: &Path, target: &Path, bytes: &[u8], time: SystemTime) {
    let temp = root.join("lookalike.tmp");
    fs::write(&temp, bytes).unwrap();
    set_mtime(&temp, time);
    fs::rename(&temp, target).unwrap();
}

#[test]
fn n11_file_replaced_by_same_size_same_mtime_lookalike_is_refused() {
    let _s = serial();
    for mode in [DisposalMode::Delete, DisposalMode::SecureDelete] {
        let sb = sandbox();
        let path = cache(&sb.home, "com.ornek.a/doc.bin", b"ORIGINAL-ORIGINAL", 30);
        let time = mtime(&path);
        let old_ino = fs::metadata(&path).unwrap().ino();
        qk::start_quick_scan_at(&sb.home).unwrap();
        replace_with_lookalike(&sb.root, &path, b"IMPORTANT-NEW-DOC", time);
        assert_ne!(fs::metadata(&path).unwrap().ino(), old_ino);
        let report = qk::perform_quick_clean_at(&["Caches".to_owned()], Some(mode)).unwrap();
        assert_eq!(report.moved_count, 0, "{mode:?}: {report:?}");
        assert_eq!(report.failed_count, 1, "{mode:?}: {report:?}");
        assert_eq!(fs::read(&path).unwrap(), b"IMPORTANT-NEW-DOC", "{mode:?}");
    }
}

#[test]
fn n11b_edited_or_touched_file_after_scan_is_refused() {
    let _s = serial();
    let sb = sandbox();
    let grew = cache(&sb.home, "com.ornek.app/grew.bin", &[1; 32], 30);
    let touched = cache(&sb.home, "com.ornek.app/touched.bin", &[2; 32], 30);
    let same = cache(&sb.home, "com.ornek.app/same.bin", &[3; 32], 30);
    qk::start_quick_scan_at(&sb.home).unwrap();
    fs::write(&grew, [1u8; 64]).unwrap();
    set_mtime(&touched, SystemTime::now());
    let report =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Delete)).unwrap();
    assert_eq!(
        report.moved_count, 1,
        "yalnız dokunulmayan dosya: {report:?}"
    );
    assert_eq!(report.failed_count, 2, "{report:?}");
    assert!(grew.is_file() && touched.is_file());
    assert!(!present(&same));
}

#[test]
fn n12_trash_hooks_swap_after_revalidation_is_refused_and_new_file_stays() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    let path = cache(&sb.home, "com.ornek.a/doc.bin", b"ORIGINAL-ORIGINAL", 30);
    let time = mtime(&path);
    let candidate = find_candidate(&sb.home, "com.ornek.a/doc.bin");
    let dir = scanner::open_verified_home(&sb.home).unwrap();
    let mut trash = cleanup::SystemTrash::default();
    let error = trash
        .move_to_trash_with_hooks(
            &dir,
            &candidate,
            || replace_with_lookalike(&sb.root, &path, b"IMPORTANT-NEW-DOC", time),
            || {},
        )
        .unwrap_err();
    eprintln!("[n12] {error}");
    assert_eq!(fs::read(&path).unwrap(), b"IMPORTANT-NEW-DOC");
    assert!(
        trash_names(&sb.home).is_empty(),
        "{:?}",
        trash_names(&sb.home)
    );
}

#[test]
fn n12b_trash_hooks_swap_between_lstat_and_rename_is_rolled_back() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    let path = cache(&sb.home, "com.ornek.a/doc.bin", b"ORIGINAL-ORIGINAL", 30);
    let time = mtime(&path);
    let candidate = find_candidate(&sb.home, "com.ornek.a/doc.bin");
    let dir = scanner::open_verified_home(&sb.home).unwrap();
    let swapped = Cell::new(false);
    let mut trash = cleanup::SystemTrash::default();
    let error = trash
        .move_to_trash_with_hooks(
            &dir,
            &candidate,
            || {},
            || {
                if !swapped.replace(true) {
                    replace_with_lookalike(&sb.root, &path, b"IMPORTANT-NEW-DOC", time);
                }
            },
        )
        .unwrap_err();
    eprintln!("[n12b] {error}");
    assert!(error.to_string().contains("restored to source"), "{error}");
    assert_eq!(
        fs::read(&path).unwrap(),
        b"IMPORTANT-NEW-DOC",
        "araya giren dosya kaynağına geri konmalı"
    );
    assert!(
        trash_names(&sb.home).is_empty(),
        "{:?}",
        trash_names(&sb.home)
    );
}

#[test]
fn n12c_trash_hooks_file_swapped_for_symlink_before_rename_is_rolled_back() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    let path = cache(&sb.home, "com.ornek.a/doc.bin", b"ORIGINAL-ORIGINAL", 30);
    write(&sb.outside.join("victim.bin"), b"VICTIM");
    let candidate = find_candidate(&sb.home, "com.ornek.a/doc.bin");
    let dir = scanner::open_verified_home(&sb.home).unwrap();
    let swapped = Cell::new(false);
    let mut trash = cleanup::SystemTrash::default();
    let error = trash
        .move_to_trash_with_hooks(
            &dir,
            &candidate,
            || {},
            || {
                if !swapped.replace(true) {
                    fs::remove_file(&path).unwrap();
                    symlink(sb.outside.join("victim.bin"), &path).unwrap();
                }
            },
        )
        .unwrap_err();
    eprintln!("[n12c] {error}");
    assert!(is_symlink(&path), "symlink kaynağına geri konmalı");
    assert_eq!(fs::read(sb.outside.join("victim.bin")).unwrap(), b"VICTIM");
    assert!(
        trash_names(&sb.home).is_empty(),
        "{:?}",
        trash_names(&sb.home)
    );
}

#[test]
fn n12d_trash_folder_swapped_for_symlink_during_move_is_rolled_back() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    let path = cache(&sb.home, "com.ornek.a/doc.bin", b"ORIGINAL-ORIGINAL", 30);
    fs::create_dir_all(sb.outside.join("evil_trash")).unwrap();
    let candidate = find_candidate(&sb.home, "com.ornek.a/doc.bin");
    let dir = scanner::open_verified_home(&sb.home).unwrap();
    let swapped = Cell::new(false);
    let mut trash = cleanup::SystemTrash::default();
    let error = trash
        .move_to_trash_with_hooks(
            &dir,
            &candidate,
            || {},
            || {
                if !swapped.replace(true) {
                    fs::remove_dir(sb.home.join(".Trash")).unwrap();
                    symlink(sb.outside.join("evil_trash"), sb.home.join(".Trash")).unwrap();
                }
            },
        )
        .unwrap_err();
    eprintln!("[n12d] {error}");
    assert!(
        error.to_string().contains("Trash changed during move"),
        "{error}"
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        b"ORIGINAL-ORIGINAL",
        "dosya kaynağında kalmalı"
    );
    assert_eq!(
        fs::read_dir(sb.outside.join("evil_trash")).unwrap().count(),
        0,
        "dosya evin dışına sızmamalı"
    );
}

#[test]
fn n12e_delete_mode_hooks_swap_for_file_dir_or_symlink_is_refused() {
    let _s = serial();
    for mode in [DisposalMode::Delete, DisposalMode::SecureDelete] {
        let sb = sandbox();
        let path = cache(&sb.home, "com.ornek.a/doc.bin", b"ORIGINAL-ORIGINAL", 30);
        write(&sb.outside.join("victim.bin"), b"VICTIM");
        let candidate = find_candidate(&sb.home, "com.ornek.a/doc.bin");
        let dir = scanner::open_verified_home(&sb.home).unwrap();
        // (a) dizin ile değişim
        let mut trash = cleanup::SystemTrash::with_mode(mode);
        let error = trash
            .move_to_trash_with_hooks(
                &dir,
                &candidate,
                || {
                    fs::remove_file(&path).unwrap();
                    write(&path.join("child.txt"), b"CHILD");
                },
                || {},
            )
            .unwrap_err();
        assert!(path.join("child.txt").is_file(), "{mode:?}: {error}");
        // (b) symlink ile değişim
        fs::remove_dir_all(&path).unwrap();
        write(&path, b"ORIGINAL-ORIGINAL");
        age(&path, 30);
        let candidate = find_candidate(&sb.home, "com.ornek.a/doc.bin");
        let mut trash = cleanup::SystemTrash::with_mode(mode);
        let error = trash
            .move_to_trash_with_hooks(
                &dir,
                &candidate,
                || {},
                || {
                    fs::remove_file(&path).unwrap();
                    symlink(sb.outside.join("victim.bin"), &path).unwrap();
                },
            )
            .unwrap_err();
        assert!(is_symlink(&path), "{mode:?}: {error}");
        assert_eq!(fs::read(sb.outside.join("victim.bin")).unwrap(), b"VICTIM");
    }
}

#[test]
fn n13_duplicate_target_or_keeper_changed_after_scan_blocks_the_removal() {
    let _s = serial();
    let sb = sandbox();
    let data = vec![4u8; DUP_SIZE];
    write(&sb.home.join("Downloads/keep.bin"), &data);
    write(&sb.home.join("Downloads/drop.bin"), &data);
    let scan = dup_scan(&sb.home, "Downloads");
    let selection = select_all_but(&scan, 0, "keep.bin");
    // Silinecek kopya, aynı boyutta ama farklı içerikli yeni dosya ile değişir (mtime geri alınır).
    let drop_path = sb.home.join("Downloads/drop.bin");
    let time = mtime(&drop_path);
    replace_with_lookalike(&sb.root, &drop_path, &vec![5u8; DUP_SIZE], time);
    let report = fo::clean_duplicates_with_mode(
        &sb.home,
        &sb.home,
        scan.state_id,
        &[selection],
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 0, "{report:?}");
    assert_eq!(fs::read(&drop_path).unwrap(), vec![5u8; DUP_SIZE]);
    assert_eq!(fs::read(sb.home.join("Downloads/keep.bin")).unwrap(), data);

    // Saklanacak kopya düzenlenirse (mtime değişir) grup silinmez.
    let sb = sandbox();
    write(&sb.home.join("Downloads/keep.bin"), &data);
    write(&sb.home.join("Downloads/drop.bin"), &data);
    let scan = dup_scan(&sb.home, "Downloads");
    let selection = select_all_but(&scan, 0, "keep.bin");
    let mut edited = data.clone();
    edited[0] = 99;
    fs::write(sb.home.join("Downloads/keep.bin"), &edited).unwrap();
    set_mtime(
        &sb.home.join("Downloads/keep.bin"),
        SystemTime::now() + Duration::from_secs(5),
    );
    let report = fo::clean_duplicates_with_mode(
        &sb.home,
        &sb.home,
        scan.state_id,
        &[selection],
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 0, "{report:?}");
    assert!(sb.home.join("Downloads/drop.bin").is_file());
}

#[test]
fn n14_disk_map_directory_replaced_after_scan_is_refused_in_every_mode() {
    let _s = serial();
    for mode in [
        DisposalMode::Trash,
        DisposalMode::Delete,
        DisposalMode::SecureDelete,
    ] {
        let sb = sandbox();
        make_trash(&sb.home);
        write(&sb.home.join("Downloads/proj/a.txt"), b"OLD");
        write(&sb.home.join("Downloads/file.bin"), b"OLD-FILE");
        let scan = disk_scan(&sb.home, "Downloads");
        // `proj` klasörü ve `file.bin` aynı adla ama başka inode ile yeniden yaratılır.
        fs::remove_dir_all(sb.home.join("Downloads/proj")).unwrap();
        write(
            &sb.home.join("Downloads/proj/precious.txt"),
            b"NEW-PRECIOUS",
        );
        let file_time = mtime(&sb.home.join("Downloads/file.bin"));
        replace_with_lookalike(
            &sb.root,
            &sb.home.join("Downloads/file.bin"),
            b"NEW-FILE",
            file_time,
        );
        let report = dm::trash_disk_map_items_with_mode(
            &sb.home,
            scan.scan_id,
            &[seg(&["proj"]), seg(&["file.bin"])],
            mode,
        )
        .unwrap();
        assert_eq!(report.moved_count, 0, "{mode:?}: {report:?}");
        assert_eq!(
            fs::read(sb.home.join("Downloads/proj/precious.txt")).unwrap(),
            b"NEW-PRECIOUS",
            "{mode:?}"
        );
        assert!(sb.home.join("Downloads/file.bin").is_file(), "{mode:?}");
    }
}

#[test]
fn n14b_files_added_to_a_scanned_folder_after_the_scan_go_with_it_in_delete_mode() {
    // Sınır (kod yorumu `cleanup.rs:161-164`): klasör kimliği yalnız kökte sabitlenir.
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    write(&sb.home.join("Downloads/proj/a.txt"), b"OLD");
    let scan = disk_scan(&sb.home, "Downloads");
    write(
        &sb.home.join("Downloads/proj/late_arrival.txt"),
        b"ADDED-AFTER-SCAN",
    );
    let report = dm::trash_disk_map_items_with_mode(
        &sb.home,
        scan.scan_id,
        &[seg(&["proj"])],
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
    assert!(!present(&sb.home.join("Downloads/proj")));
    assert_eq!(
        report.freed_bytes, 3,
        "rapor yalnız taranan boyutu bilir; sonradan gelen 16 bayt görünmez: {report:?}"
    );
}

// ---------------------------------------------------------------------------
// Görev 5: eraser ön denetimi
// ---------------------------------------------------------------------------

fn make_project(home: &Path) {
    write(&home.join("Downloads/proj/a.txt"), b"AAAA");
    write(&home.join("Downloads/proj/sub/b.txt"), b"BBBB");
    write(&home.join("Downloads/proj/sub/locked/c.txt"), b"CCCC");
    write(&home.join("Downloads/proj/z.txt"), b"ZZZZ");
}

fn project_intact(home: &Path) -> bool {
    ["a.txt", "sub/b.txt", "sub/locked/c.txt", "z.txt"]
        .iter()
        .all(|f| home.join("Downloads/proj").join(f).is_file())
}

#[test]
fn n15_disk_map_delete_with_one_unwritable_subfolder_rejects_the_whole_item() {
    let _s = serial();
    for (mode_bits, label) in [(0o555, "salt okunur"), (0o000, "erişimsiz")] {
        for disposal in [DisposalMode::Delete, DisposalMode::SecureDelete] {
            let sb = sandbox();
            make_project(&sb.home);
            write(&sb.home.join("Downloads/other/ok.txt"), b"OK");
            let scan = disk_scan(&sb.home, "Downloads");
            let _lock = chmod(&sb.home.join("Downloads/proj/sub/locked"), mode_bits, 0o755);
            let report = dm::trash_disk_map_items_with_mode(
                &sb.home,
                scan.scan_id,
                &[seg(&["proj"]), seg(&["other"])],
                disposal,
            )
            .unwrap();
            eprintln!("[n15 {label} {disposal:?}] {:?}", report.issues);
            assert_eq!(report.moved_count, 1, "{label} {disposal:?}: {report:?}");
            assert!(
                !present(&sb.home.join("Downloads/other")),
                "yanındaki sağlam öğe silinmeli"
            );
            let _restore = chmod(&sb.home.join("Downloads/proj/sub/locked"), 0o755, 0o755);
            assert!(
                project_intact(&sb.home),
                "{label} {disposal:?}: hiçbir şey silinmemiş olmalı"
            );
            assert_eq!(report.issues.len(), 1, "{report:?}");
            assert!(
                report.issues[0].contains("hiçbir şey silinmedi"),
                "{}",
                report.issues[0]
            );
            let tree = report.root.as_ref().unwrap();
            assert_eq!(
                child_names(tree),
                vec!["proj"],
                "ağaçta yalnız silinemeyen kalmalı"
            );
        }
    }
}

#[test]
fn n15b_unwritable_parent_blocks_quick_clean_in_every_mode_with_a_clear_message() {
    let _s = serial();
    for mode in [
        DisposalMode::Trash,
        DisposalMode::Delete,
        DisposalMode::SecureDelete,
    ] {
        let sb = sandbox();
        make_trash(&sb.home);
        let ro = cache(&sb.home, "com.ornek.ro/x.bin", &[1; 64], 30);
        cache(&sb.home, "com.ornek.ok/y.bin", &[2; 64], 30);
        qk::start_quick_scan_at(&sb.home).unwrap();
        let _lock = chmod(ro.parent().unwrap(), 0o555, 0o755);
        let report = qk::perform_quick_clean_at(&["Caches".to_owned()], Some(mode)).unwrap();
        eprintln!("[n15b {mode:?}] {:?}", report.issues);
        assert_eq!(report.moved_count, 1, "{mode:?}: {report:?}");
        assert_eq!(report.failed_count, 1, "{mode:?}: {report:?}");
        assert_eq!(
            report.freed_bytes, 64,
            "yalnız taşınan sayılmalı: {report:?}"
        );
        assert!(ro.is_file());
        assert_eq!(operations(&sb.home), 1, "yalnız başarı istatistiğe yazılır");
    }
}

#[test]
fn n15c_secure_delete_rejects_a_read_only_file_in_the_tree_before_zeroing_anything() {
    let _s = serial();
    let sb = sandbox();
    make_project(&sb.home);
    let ro_file = sb.home.join("Downloads/proj/sub/b.txt");
    let _lock = chmod(&ro_file, 0o444, 0o644);
    let scan = disk_scan(&sb.home, "Downloads");
    let report = dm::trash_disk_map_items_with_mode(
        &sb.home,
        scan.scan_id,
        &[seg(&["proj"])],
        DisposalMode::SecureDelete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 0, "{report:?}");
    assert!(
        report.issues[0].contains("hiçbir şey silinmedi"),
        "{report:?}"
    );
    for (f, content) in [
        ("a.txt", "AAAA"),
        ("sub/b.txt", "BBBB"),
        ("sub/locked/c.txt", "CCCC"),
        ("z.txt", "ZZZZ"),
    ] {
        assert_eq!(
            fs::read_to_string(sb.home.join("Downloads/proj").join(f)).unwrap(),
            content,
            "{f} sıfırlanmamalı"
        );
    }
}

#[test]
fn n15d_immutable_flag_in_tree_rejects_the_whole_item_before_deleting() {
    let _s = serial();
    let sb = sandbox();
    for index in 0..24 {
        write(
            &sb.home.join(format!("Downloads/proj/f{index:02}.txt")),
            b"data",
        );
    }
    let sticky = sb.home.join("Downloads/proj/f12.txt");
    chflags(&sticky, 0x2).unwrap();
    let _immutable = Immutable(sticky.clone());
    let scan = disk_scan(&sb.home, "Downloads");
    let report = dm::trash_disk_map_items_with_mode(
        &sb.home,
        scan.scan_id,
        &[seg(&["proj"])],
        DisposalMode::Delete,
    )
    .unwrap();
    let remaining = fs::read_dir(sb.home.join("Downloads/proj"))
        .unwrap()
        .count();
    eprintln!("[n15d] kalan={remaining}/24 rapor={report:?}");
    assert_eq!(report.moved_count, 0, "{report:?}");
    assert_eq!(
        remaining, 24,
        "'hiçbir şey silinmedi' sözü: ön denetim uchg'yi görmeli, hiçbir dosya silinmemeli"
    );
}

#[test]
fn n15e_eraser_rejects_hostile_item_names_and_leaves_siblings_alone() {
    let _s = serial();
    let sb = sandbox();
    write(&sb.home.join("Downloads/target/inside.txt"), b"inside");
    write(&sb.home.join("sibling.txt"), b"sibling");
    let parent =
        cap_std::fs::Dir::open_ambient_dir(sb.home.join("Downloads"), cap_std::ambient_authority())
            .unwrap();
    let device = fs::metadata(sb.home.join("Downloads")).unwrap().dev();
    let verify = |dir: &cap_std::fs::Dir, name: &OsStr| dir.symlink_metadata(name);
    for hostile in [
        OsString::from(""),
        OsString::from("."),
        OsString::from(".."),
        OsString::from("../sibling.txt"),
        OsString::from("target/inside.txt"),
        OsString::from("target/"),
        OsString::from("/etc/hosts"),
        OsString::from_vec(b"target\0x".to_vec()),
    ] {
        for secure in [false, true] {
            let result = eraser::erase(&parent, &hostile, device, secure, verify);
            assert!(result.is_err(), "{hostile:?} reddedilmeli");
        }
    }
    assert!(sb.home.join("Downloads/target/inside.txt").is_file());
    assert!(sb.home.join("sibling.txt").is_file());
}

// ---------------------------------------------------------------------------
// Görev 6: korunan ağaçlar
// ---------------------------------------------------------------------------

#[test]
fn n16_protection_table_covers_trees_dot_entries_ancestors_and_letter_case() {
    use scanner::disk_map::is_protected;
    let protected: &[&[&str]] = &[
        &[],
        &["Library"],
        &["library"],
        &["LIBRARY"],
        &["Library", "Keychains"],
        &["Library", "Keychains", "login.keychain-db"],
        &["library", "KEYCHAINS", "x"],
        &["Library", "Application Support"],
        &["Library", "Application Support", "MacCare"],
        &[
            "Library",
            "Application Support",
            "MacCare",
            "statistics.toml",
        ],
        &["LIBRARY", "application support", "MACCARE", "x"],
        &["Library", "Mobile Documents"],
        &[
            "Library",
            "Mobile Documents",
            "com~apple~CloudDocs",
            "Belge.pages",
        ],
        &[".Trash"],
        &[".trash"],
        &[".Trash", "eski.bin"],
        &[".ssh"],
        &[".SSH", "id_ed25519"],
        &[".gnupg", "private-keys-v1.d"],
        &[".zshrc"],
        &[".config"],
        &[".DS_Store"],
    ];
    for path in protected {
        let owned = seg(path);
        assert!(is_protected(true, &owned), "korunmalı: {path:?}");
    }
    let open: &[&[&str]] = &[
        &["Documents"],
        &["Documents", ".ssh"],
        &["Library", "Caches"],
        &["Library", "Caches", "x.bin"],
        &["Library", "Application Support", "Google"],
        &[".config", "app"],
        &[".cargo", "registry"],
        &["Library", "Keychains2"],
        &["Library", "Application Support", "MacCare2"],
        &["Downloads", ".hidden"],
    ];
    for path in open {
        let owned = seg(path);
        assert!(!is_protected(true, &owned), "korunmamalı: {path:?}");
    }
    // Ev dışındaki kökte yalnız kökün kendisi korunur.
    assert!(is_protected(false, &[]));
    assert!(!is_protected(false, &seg(&[".ssh"])));
    assert!(!is_protected(false, &seg(&["Library", "Keychains"])));
}

#[test]
fn n16b_home_root_protected_paths_are_refused_in_every_mode_and_nothing_moves() {
    let _s = serial();
    for mode in [
        DisposalMode::Trash,
        DisposalMode::Delete,
        DisposalMode::SecureDelete,
    ] {
        let sb = sandbox();
        make_trash(&sb.home);
        write(&sb.home.join(".ssh/id_ed25519"), b"KEY");
        write(&sb.home.join(".gnupg/pubring.kbx"), b"GPG");
        write(&sb.home.join("Library/Keychains/login.keychain-db"), b"KC");
        write(
            &sb.home
                .join("Library/Application Support/MacCare/preferences.toml"),
            b"P",
        );
        write(
            &sb.home
                .join("Library/Mobile Documents/com~apple~CloudDocs/doc.pages"),
            b"D",
        );
        write(&sb.home.join(".Trash/old.bin"), b"T");
        write(&sb.home.join(".zshrc"), b"Z");
        write(&sb.home.join("library/KEYCHAINS/lower.db"), b"L");
        write(&sb.home.join("Documents/ok.txt"), b"OK");
        write(&sb.home.join(".config/app/cache.bin"), b"C");
        let scan = disk_scan(&sb.home, "");
        assert!(scan.root_is_home && scan.writable);
        let targets = [
            seg(&[".ssh"]),
            seg(&[".ssh", "id_ed25519"]),
            seg(&[".gnupg"]),
            seg(&["Library"]),
            seg(&["Library", "Keychains"]),
            seg(&["Library", "Keychains", "login.keychain-db"]),
            seg(&["Library", "Application Support"]),
            seg(&["Library", "Application Support", "MacCare"]),
            seg(&["Library", "Mobile Documents"]),
            seg(&["Library", "Mobile Documents", "com~apple~CloudDocs"]),
            seg(&[".Trash"]),
            seg(&[".Trash", "old.bin"]),
            seg(&[".zshrc"]),
            seg(&[".config"]),
            seg(&[]),
        ];
        let report =
            dm::trash_disk_map_items_with_mode(&sb.home, scan.scan_id, &targets, mode).unwrap();
        assert_eq!(report.moved_count, 0, "{mode:?}: {report:?}");
        assert_eq!(
            report.issues.len(),
            targets.len(),
            "{mode:?}: {:?}",
            report.issues
        );
        for kept in [
            ".ssh/id_ed25519",
            ".gnupg/pubring.kbx",
            "Library/Keychains/login.keychain-db",
            "Library/Application Support/MacCare/preferences.toml",
            "Library/Mobile Documents/com~apple~CloudDocs/doc.pages",
            ".Trash/old.bin",
            ".zshrc",
            "library/KEYCHAINS/lower.db",
        ] {
            assert!(sb.home.join(kept).is_file(), "{mode:?}: {kept}");
        }
        write(&sb.home.join("Library/Caches/c.bin"), b"CACHE");
        let allowed = [
            seg(&["Documents", "ok.txt"]),
            seg(&[".config", "app"]),
            seg(&["Library", "Caches", "c.bin"]),
        ];
        let allowed_bytes: &[(&str, &[u8])] = &[
            ("Documents/ok.txt", b"OK"),
            (".config/app/cache.bin", b"C"),
            ("Library/Caches/c.bin", b"CACHE"),
        ];
        let prefs_file = sb
            .home
            .join("Library/Application Support/MacCare/preferences.toml");
        let state_dir = prefs_file.parent().unwrap();
        let protected_bytes: &[(&str, &[u8])] = &[
            (".ssh/id_ed25519", b"KEY"),
            (".gnupg/pubring.kbx", b"GPG"),
            ("Library/Keychains/login.keychain-db", b"KC"),
            (
                "Library/Mobile Documents/com~apple~CloudDocs/doc.pages",
                b"D",
            ),
            (".Trash/old.bin", b"T"),
            (".zshrc", b"Z"),
            ("library/KEYCHAINS/lower.db", b"L"),
        ];

        // Bozuk TOML, eski bir beyaz listeyi sessizce boş sayamaz.
        let scan = disk_scan(&sb.home, "");
        let report =
            dm::trash_disk_map_items_with_mode(&sb.home, scan.scan_id, &allowed, mode).unwrap();
        assert_eq!(report.moved_count, 0, "{mode:?}: {report:?}");
        assert_eq!(report.issues.len(), allowed.len(), "{mode:?}: {report:?}");
        assert!(
            report
                .issues
                .iter()
                .all(|issue| issue.contains("Hariç tutma listesi okunamadı")),
            "{mode:?}: {:?}",
            report.issues
        );
        assert_eq!(trash_names(&sb.home), vec!["old.bin"]);
        for (kept, bytes) in allowed_bytes.iter().chain(protected_bytes) {
            assert_eq!(
                fs::read(sb.home.join(kept)).unwrap().as_slice(),
                *bytes,
                "{mode:?}: {kept}"
            );
        }
        assert_eq!(fs::read(&prefs_file).unwrap(), b"P");
        assert!(!state_dir.join("statistics.toml").exists());

        // Açık ayar onarımı sonrası sabit koruma kuralları hâlâ geçerlidir.
        let store = persistence::LocalStore::for_home(&sb.home).unwrap();
        store
            .save_preferences(&persistence::Preferences::default())
            .unwrap();
        assert!(store.load_preferences().issue.is_none());
        let repaired_prefs = fs::read(&prefs_file).unwrap();
        let backup = fs::read_dir(state_dir)
            .unwrap()
            .map(|entry| entry.unwrap())
            .find(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("preferences.toml.bozuk-")
            })
            .expect("bozuk ayarların özgün kopyası");
        assert_eq!(fs::read(backup.path()).unwrap(), b"P");

        let scan = disk_scan(&sb.home, "");
        let report =
            dm::trash_disk_map_items_with_mode(&sb.home, scan.scan_id, &targets, mode).unwrap();
        assert_eq!(report.moved_count, 0, "{mode:?}: {report:?}");
        assert_eq!(report.issues.len(), targets.len(), "{mode:?}: {report:?}");
        assert!(
            report
                .issues
                .iter()
                .all(|issue| issue.contains("korunan konum")),
            "{mode:?}: {:?}",
            report.issues
        );
        assert_eq!(trash_names(&sb.home), vec!["old.bin"]);
        assert!(!state_dir.join("statistics.toml").exists());

        // Korunmayanlar, geçerli ayar ve yeni tarama ile temizlenebilir kalır.
        let scan = disk_scan(&sb.home, "");
        let report =
            dm::trash_disk_map_items_with_mode(&sb.home, scan.scan_id, &allowed, mode).unwrap();
        assert_eq!(report.moved_count, 3, "{mode:?}: {report:?}");
        assert!(report.issues.is_empty(), "{mode:?}: {:?}", report.issues);
        for (path, _) in allowed_bytes {
            assert!(!present(&sb.home.join(path)), "{mode:?}: {path}");
        }
        for (kept, bytes) in protected_bytes {
            assert_eq!(
                fs::read(sb.home.join(kept)).unwrap().as_slice(),
                *bytes,
                "{mode:?}: {kept}"
            );
        }
        assert_eq!(fs::read(&prefs_file).unwrap(), repaired_prefs);
        assert_eq!(fs::read(backup.path()).unwrap(), b"P");
        let ledger = store.load_statistics();
        assert!(ledger.issue.is_none());
        assert_eq!(ledger.value.operations, 1);
        assert_eq!(ledger.value.history.len(), 1);
        assert_eq!(ledger.value.history[0].disposal, mode);

        let names = trash_names(&sb.home);
        if mode == DisposalMode::Trash {
            assert_eq!(names.len(), 4);
            for (path, bytes) in allowed_bytes {
                let leaf = if path.starts_with(".config/") {
                    "app"
                } else {
                    path.rsplit('/').next().unwrap()
                };
                let name = names
                    .iter()
                    .find(|name| name.ends_with(&format!("-{leaf}")))
                    .unwrap();
                let mut moved = sb.home.join(".Trash").join(name);
                if leaf == "app" {
                    moved = moved.join("cache.bin");
                }
                assert_eq!(
                    fs::read(moved).unwrap().as_slice(),
                    *bytes,
                    "{mode:?}: {path}"
                );
            }
        } else {
            assert_eq!(names, vec!["old.bin"]);
        }
    }
}

#[test]
fn n16c_roots_inside_protected_trees_and_roots_above_home_stay_protected() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    write(&sb.home.join(".ssh/id_ed25519"), b"KEY");
    write(&sb.home.join(".ssh/config"), b"CFG");
    write(&sb.home.join("Library/Keychains/k.db"), b"KC");
    write(
        &sb.home.join("Library/Application Support/MacCare/p.toml"),
        b"P",
    );
    write(
        &sb.home.join("Library/Application Support/Other/x.bin"),
        b"O",
    );
    write(&sb.outside.join("free.bin"), b"FREE");
    for (folder, targets) in [
        (".ssh", vec![seg(&["id_ed25519"]), seg(&["config"])]),
        ("Library/Keychains", vec![seg(&["k.db"])]),
        (
            "Library/Application Support/MacCare",
            vec![seg(&["p.toml"])],
        ),
        (
            "Library",
            vec![
                seg(&["Keychains"]),
                seg(&["Application Support", "MacCare"]),
            ],
        ),
    ] {
        let scan = disk_scan(&sb.home, folder);
        let report = dm::trash_disk_map_items_with_mode(
            &sb.home,
            scan.scan_id,
            &targets,
            DisposalMode::Delete,
        )
        .unwrap();
        assert_eq!(report.moved_count, 0, "{folder}: {report:?}");
    }
    assert!(sb.home.join(".ssh/id_ed25519").is_file());
    // Evin üstündeki kök: ev, zinciri ve korunan ağaçları kapsar; kardeş klasör serbest.
    let root_str = sb.root.to_str().unwrap();
    let scan = dm::scan_disk_map_at(&sb.home, &sb.root, &AtomicBool::new(false), |_| {}).unwrap();
    assert!(!scan.root_is_home);
    let report = dm::trash_disk_map_items_with_mode(
        &sb.home,
        scan.scan_id,
        &[
            seg(&["home"]),
            seg(&["home", ".ssh"]),
            seg(&["home", "Library"]),
            seg(&["home", "Library", "Keychains"]),
            seg(&["home", "Library", "Application Support"]),
        ],
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 0, "{root_str}: {report:?}");
    let report = dm::trash_disk_map_items_with_mode(
        &sb.home,
        scan.scan_id,
        &[seg(&["outside", "free.bin"])],
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
}

#[test]
fn n17_duplicates_never_offer_files_from_protected_home_trees() {
    let _s = serial();
    let sb = sandbox();
    let data = vec![7u8; DUP_SIZE];
    write(&sb.home.join(".ssh/key_a"), &data);
    write(&sb.home.join(".ssh/key_b"), &data);
    write(&sb.home.join("Library/Keychains/k1.db"), &data);
    write(&sb.home.join("Library/Keychains/k2.db"), &data);
    write(
        &sb.home.join("Library/Application Support/MacCare/s1.toml"),
        &data,
    );
    write(
        &sb.home.join("Library/Application Support/MacCare/s2.toml"),
        &data,
    );
    let scan = fo::scan_duplicates_at(&sb.home, &sb.home).unwrap();
    let offered: Vec<&str> = scan
        .groups
        .iter()
        .flat_map(|g| g.files.iter().map(|f| f.path.as_str()))
        .collect();
    assert!(
        offered.iter().all(|p| !p.contains("/.ssh/")
            && !p.contains("/Library/Keychains/")
            && !p.contains("/MacCare/")),
        "korunan ağaçtaki dosyalar kopya olarak sunuluyor: {offered:?}"
    );
}

#[test]
fn n17b_duplicates_in_protected_trees_are_never_offered_or_deleted() {
    // Eskiden bu test kusurun kanıtıydı (BUG P17-B6): ev seçilince `.ssh` içindeki
    // özdeş dosyalar listelenir ve Delete ile silinirdi. Artık listelenmez; korunan
    // ağaçtaki kopya ile korunmayan kopya aynı grupta olsa bile grup oluşmaz.
    let _s = serial();
    let sb = sandbox();
    let data = vec![7u8; DUP_SIZE];
    write(&sb.home.join(".ssh/key_a"), &data);
    write(&sb.home.join(".ssh/key_b"), &data);
    write(&sb.home.join("Documents/key_backup"), &data);
    let scan = fo::scan_duplicates_at(&sb.home, &sb.home).unwrap();
    assert!(scan.groups.is_empty(), "{scan:?}");
    assert!(sb.home.join(".ssh/key_a").is_file());
    assert!(sb.home.join(".ssh/key_b").is_file());
    assert!(sb.home.join("Documents/key_backup").is_file());
}

#[test]
fn n17c_photos_never_offer_files_from_protected_home_trees() {
    // Fotoğraflar aynı SelectedRoot yolunu kullanır: iCloud Drive (`Mobile Documents`)
    // ve anahtarlık gibi korunan ağaçlar listelenmez, normal klasörler listelenir.
    let _s = serial();
    let sb = sandbox();
    let save = |relative: &str, seed: u32| {
        let path = sb.home.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        image::GrayImage::from_fn(64, 64, |x, y| {
            image::Luma([((x * 7 + y * 13 + seed * 31) % 251) as u8])
        })
        .save(&path)
        .unwrap();
    };
    save("Pictures/ok.png", 1);
    save("Library/Mobile Documents/com~apple~CloudDocs/icloud.png", 2);
    save("Library/Keychains/key.png", 3);
    save(".ssh/scan.png", 4);
    let dto = fo::scan_photos_at(&sb.home, &sb.home).unwrap();
    let paths: Vec<&str> = dto.photos.iter().map(|p| p.path.as_str()).collect();
    assert!(
        paths.iter().any(|p| p.ends_with("/Pictures/ok.png")),
        "normal klasör listelenmeli: {paths:?}"
    );
    assert!(
        paths.iter().all(|p| !p.contains("/.ssh/")
            && !p.contains("/Library/Keychains/")
            && !p.contains("/Library/Mobile Documents/")),
        "korunan ağaçtaki fotoğraflar sunuluyor: {paths:?}"
    );
}

// ---------------------------------------------------------------------------
// Görev 7: kötü niyetli girdi
// ---------------------------------------------------------------------------

#[test]
fn n18_quick_clean_unknown_or_hostile_category_names_select_nothing() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    let path = cache(&sb.home, "com.ornek.a/x.bin", &[1; 64], 30);
    qk::start_quick_scan_at(&sb.home).unwrap();
    let hostile: Vec<String> = [
        "",
        " ",
        "../../etc",
        "/",
        "Caches/../Logs",
        "Caches\0",
        "\0",
        "Cac hes",
        " Caches",
        "Caches ",
        "CACHES\n",
        "*",
        "%",
        "Önbellek",
        "all",
        "..",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    for mode in [
        DisposalMode::Trash,
        DisposalMode::Delete,
        DisposalMode::SecureDelete,
    ] {
        let report = qk::perform_quick_clean_at(&hostile, Some(mode)).unwrap();
        assert_eq!(
            report.moved_count + report.failed_count,
            0,
            "{mode:?}: {report:?}"
        );
        assert!(path.is_file());
    }
    assert_eq!(operations(&sb.home), 0);
    // Durum tüketilmedi: geçerli ad hâlâ temizler; karışık listede yalnız geçerli ad işler.
    let mixed = vec!["../../etc".to_owned(), "caches".to_owned(), "\0".to_owned()];
    let report = qk::perform_quick_clean_at(&mixed, Some(DisposalMode::Delete)).unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
    assert!(!present(&path));
}

#[test]
fn n18b_empty_selection_returns_ok_with_zero_counts_without_error() {
    // Davranış kaydı: seçimsiz temizlik hata DEĞİL, 0/0 başarılı yanıttır.
    let _s = serial();
    let sb = sandbox();
    qk::start_quick_scan_at(&sb.home).unwrap();
    let report = qk::perform_quick_clean_at(&[], Some(DisposalMode::Delete)).unwrap();
    assert_eq!(
        (
            report.moved_count,
            report.failed_count,
            report.cancelled_count,
            report.freed_bytes
        ),
        (0, 0, 0, 0)
    );
    assert!(report.issues.is_empty());
}

#[test]
fn n19_duplicate_and_photo_selections_with_hostile_indexes_move_nothing() {
    let _s = serial();
    let sb = sandbox();
    let data = vec![3u8; DUP_SIZE];
    write(&sb.home.join("Downloads/a.bin"), &data);
    write(&sb.home.join("Downloads/b.bin"), &data);
    let hostile =
        |group_index: usize, keep_index: usize, remove: Vec<usize>| fo::DuplicateCleanSelection {
            group_index,
            keep_index,
            remove_indexes: remove,
        };
    let cases = vec![
        vec![hostile(usize::MAX, 0, vec![1])],
        vec![hostile(0, usize::MAX, vec![1])],
        vec![hostile(0, 0, vec![usize::MAX])],
        vec![hostile(0, 0, vec![0, 1])],
        vec![hostile(0, 0, vec![0])],
        vec![hostile(1, 0, vec![1])],
        vec![hostile(0, 2, vec![0, 1])],
    ];
    for (n, selection) in cases.into_iter().enumerate() {
        let scan = dup_scan(&sb.home, "Downloads");
        let result = fo::clean_duplicates_with_mode(
            &sb.home,
            &sb.home,
            scan.state_id,
            &selection,
            DisposalMode::Delete,
        );
        assert!(result.is_err(), "durum {n}: {result:?}");
        assert!(
            sb.home.join("Downloads/a.bin").is_file() && sb.home.join("Downloads/b.bin").is_file(),
            "durum {n}"
        );
        // Bozuk istek durumu da tüketir: aynı kimlik artık bulunamaz (belgelenen davranış).
        let replay = fo::clean_duplicates_with_mode(
            &sb.home,
            &sb.home,
            scan.state_id,
            &[],
            DisposalMode::Delete,
        );
        assert!(
            replay.is_err(),
            "durum {n}: tüketilmiş kimlik yeniden kullanılamaz"
        );
    }
    // Geçerli seçim bozuk isteklerden sonra da çalışır.
    let scan = dup_scan(&sb.home, "Downloads");
    let ok = select_all_but(&scan, 0, "a.bin");
    let report = fo::clean_duplicates_with_mode(
        &sb.home,
        &sb.home,
        scan.state_id,
        &[ok],
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");

    // Fotoğraf: aralık dışı ve yinelenen indeks.
    write(&sb.home.join("Pictures/p1.png"), b"not-an-image-but-listed");
    let scan = fo::scan_photos_at(&sb.home, Path::new("Pictures")).unwrap();
    if scan.photos.len() == 1 {
        let error = fo::clean_photos_with_mode(
            &sb.home,
            &sb.home,
            scan.state_id,
            &[0, usize::MAX],
            DisposalMode::Delete,
        );
        assert!(error.is_err());
        assert!(sb.home.join("Pictures/p1.png").is_file());
        let scan = fo::scan_photos_at(&sb.home, Path::new("Pictures")).unwrap();
        let report = fo::clean_photos_with_mode(
            &sb.home,
            &sb.home,
            scan.state_id,
            &[0, 0],
            DisposalMode::Delete,
        )
        .unwrap();
        eprintln!("[n19] yinelenen indeks [0,0]: {report:?}");
        assert_eq!(report.moved_count, 1, "{report:?}");
        assert_eq!(
            report.issues.len(),
            1,
            "ikinci indeks hata olarak görünür: {report:?}"
        );
        assert_eq!(operations(&sb.home), 2, "ikinci kez sayılmamalı");
    } else {
        eprintln!(
            "[n19] fotoğraf taraması bozuk PNG'yi listelemedi: {}",
            scan.photos.len()
        );
    }
}

#[test]
fn n20_disk_map_hostile_paths_and_ids_resolve_to_nothing() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    write(&sb.home.join("Downloads/ok.txt"), b"OK");
    write(&sb.home.join("sibling.txt"), b"SIBLING");
    write(&sb.outside.join("secret.txt"), b"SECRET");
    let scan = disk_scan(&sb.home, "Downloads");
    let hostile: Vec<Vec<String>> = vec![
        seg(&[""]),
        seg(&["", "ok.txt"]),
        seg(&[".."]),
        seg(&["..", "sibling.txt"]),
        seg(&["..", "..", "outside", "secret.txt"]),
        seg(&["."]),
        seg(&["./ok.txt"]),
        seg(&["ok.txt/"]),
        seg(&["/ok.txt"]),
        seg(&["/etc/hosts"]),
        seg(&["../sibling.txt"]),
        seg(&["ok.txt\0"]),
        seg(&["\0"]),
        seg(&["ok.txt", "x"]),
        seg(&["ok.txt", ".."]),
        seg(&["OK.TXT"]),
        vec![],
    ];
    for mode in [
        DisposalMode::Trash,
        DisposalMode::Delete,
        DisposalMode::SecureDelete,
    ] {
        let report =
            dm::trash_disk_map_items_with_mode(&sb.home, scan.scan_id, &hostile, mode).unwrap();
        assert_eq!(report.moved_count, 0, "{mode:?}: {report:?}");
        assert_eq!(
            report.issues.len(),
            hostile.len(),
            "{mode:?}: {:?}",
            report.issues
        );
    }
    assert!(sb.home.join("Downloads/ok.txt").is_file());
    assert!(sb.home.join("sibling.txt").is_file());
    assert!(sb.outside.join("secret.txt").is_file());
    // Kimlik ve çocuk sorguları.
    for id in [0u64, u64::MAX, u64::MAX - 1] {
        assert!(
            dm::trash_disk_map_items_with_mode(
                &sb.home,
                id,
                &[seg(&["ok.txt"])],
                DisposalMode::Delete
            )
            .is_err(),
            "{id}"
        );
        assert!(dm::get_disk_map_children_at(id, &[], 1, 10).is_err());
    }
    assert!(
        dm::get_disk_map_children_at(scan.scan_id, &seg(&["..", "x"]), 255, usize::MAX).is_err()
    );
    let all = dm::get_disk_map_children_at(scan.scan_id, &[], 255, usize::MAX).unwrap();
    assert_eq!(all.children.len(), 1);
    assert!(sb.home.join("Downloads/ok.txt").is_file());
}

#[test]
fn n20b_scan_folder_inputs_never_escape_via_dotdot_nul_or_symlinks() {
    let _s = serial();
    let sb = sandbox();
    write(&sb.home.join("Downloads/a.bin"), b"A");
    let nul = OsString::from_vec(b"Downloads\0evil".to_vec());
    let long = "x".repeat(5000);
    for folder in [
        "..",
        "../outside",
        "Downloads/..",
        "Downloads/../..",
        "Downloads/./../..",
        "./..",
        "~/..",
        "nonexistent",
        "Downloads/a.bin",
        &long,
    ] {
        assert!(
            dm::scan_disk_map_at(&sb.home, Path::new(folder), &AtomicBool::new(false), |_| {})
                .is_err(),
            "{folder:?}"
        );
        let _ = fo::scan_duplicates_at(&sb.home, Path::new(folder));
        let _ = fo::scan_photos_at(&sb.home, Path::new(folder));
    }
    assert!(
        dm::scan_disk_map_at(&sb.home, Path::new(&nul), &AtomicBool::new(false), |_| {}).is_err()
    );
    assert!(fo::scan_duplicates_at(&sb.home, Path::new(&nul)).is_err());
    assert!(fo::scan_duplicates_at(&sb.home, &sb.outside.join("..").join("home")).is_err());
}

#[test]
fn n21_browser_and_app_selections_with_hostile_strings_match_nothing() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    let history = "Library/Application Support/Google/Chrome/Default/History";
    write(&sb.home.join(history), &[7u8; 512]);
    write(&sb.outside.join("loot.txt"), b"LOOT");
    let scan = browser_cmd::scan_browser_at(&sb.home).unwrap();
    let entry = scan.entries[0].clone();
    let forged = |browser: &str, profile: &str, category: &str, path: &str| {
        browser_cmd::BrowserSelectionDto {
            browser: browser.to_owned(),
            profile: profile.to_owned(),
            category: category.to_owned(),
            path: path.to_owned(),
        }
    };
    let selection = vec![
        forged(
            &entry.browser,
            &entry.profile,
            &entry.category,
            "../../outside/loot.txt",
        ),
        forged(
            &entry.browser,
            &entry.profile,
            &entry.category,
            &format!("{}\0", entry.path),
        ),
        forged(&entry.browser, &entry.profile, &entry.category, ""),
        forged("", "", "", ""),
        forged(&entry.browser, &entry.profile, "Passwords", &entry.path),
        forged(&entry.browser, "..", &entry.category, &entry.path),
    ];
    for mode in [
        DisposalMode::Trash,
        DisposalMode::Delete,
        DisposalMode::SecureDelete,
    ] {
        let report = browser_cmd::clean_browser_with_mode(&sb.home, &selection, mode).unwrap();
        assert_eq!(report.moved_count, 0, "{mode:?}: {report:?}");
        assert_eq!(report.failed_count, selection.len(), "{mode:?}: {report:?}");
    }
    assert!(sb.home.join(history).is_file());
    assert!(sb.outside.join("loot.txt").is_file());

    // Uygulama kaldırma: dizgi tam eşleşmedikçe hiçbir şey seçilmez.
    let apps = sb.root.join("Applications");
    write(&apps.join("Fake.app/Contents/Info.plist"), b"<plist/>");
    let roots = [apps_cmd::AppScanRoot {
        path: apps.clone(),
        source: "Shared",
    }];
    let root = apps.display().to_string();
    let wrong = vec![
        format!("{root}/Fake.app/"),
        format!("{root}/./Fake.app"),
        format!("{root}/../Applications/Fake.app"),
        format!("{root}/Fake.app/Contents"),
        format!("{root}/fake.app"),
        format!("{root}/Fake.app\0"),
        "/Applications/Safari.app".to_owned(),
        String::new(),
        "..".to_owned(),
    ];
    let error = apps_cmd::uninstall_apps_with_mode(&sb.home, &roots, &wrong, DisposalMode::Delete);
    assert!(error.is_err(), "{error:?}");
    assert!(apps.join("Fake.app/Contents/Info.plist").is_file());
}

// ---------------------------------------------------------------------------
// Görev 8: tekrar oynatma ve eski kimlik
// ---------------------------------------------------------------------------

#[test]
fn n22_quick_clean_replay_and_rescan_never_double_count() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    let cache_file = cache(&sb.home, "com.ornek.a/x.bin", &[1; 64], 30);
    let log_file = sb.home.join("Library/Logs/l.log");
    write(&log_file, &[2; 32]);
    age(&log_file, 30);
    qk::start_quick_scan_at(&sb.home).unwrap();

    let first =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(first.moved_count, 1);
    // Aynı seçimle ikinci çağrı: artık aday yok.
    let second =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(second.moved_count + second.failed_count, 0, "{second:?}");
    assert_eq!(operations(&sb.home), 1);
    assert!(log_file.is_file(), "seçilmeyen Günlükler korunur");
    // Günlükler hâlâ temizlenebilir (durum yalnız seçilen kategoriyi tüketti).
    let logs = qk::perform_quick_clean_at(&["Logs".to_owned()], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(logs.moved_count, 1, "{logs:?}");
    assert_eq!(operations(&sb.home), 2);
    // Her şey tüketildikten sonra: açık hata.
    let gone = qk::perform_quick_clean_at(
        &["Caches".to_owned(), "Logs".to_owned()],
        Some(DisposalMode::Trash),
    );
    assert!(gone.is_err(), "{gone:?}");
    assert!(!present(&cache_file));
    assert_eq!(trash_names(&sb.home).len(), 2);
    assert_eq!(operations(&sb.home), 2);
    assert_eq!(qk::get_statistics_at(&sb.home).unwrap().history.len(), 2);
}

#[test]
fn n22b_trash_failure_keeps_the_scan_so_the_user_can_retry() {
    let _s = serial();
    let sb = sandbox();
    let path = cache(&sb.home, "com.ornek.a/x.bin", &[1; 64], 30);
    qk::start_quick_scan_at(&sb.home).unwrap();
    // `.Trash` yok: Trash biçimi hata verir, tarama durumu tüketilmez.
    let error = qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Trash));
    assert!(error.is_err(), "{error:?}");
    eprintln!("[n22b] .Trash yokken kullanıcıya giden ileti: {error:?}");
    assert!(path.is_file());
    make_trash(&sb.home);
    let report =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
}

#[test]
fn n22c_two_cleans_with_same_leaf_name_never_clobber_each_other_in_trash() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    cache(&sb.home, "com.ornek.a/x.bin", b"FIRST", 30);
    qk::start_quick_scan_at(&sb.home).unwrap();
    qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Trash)).unwrap();
    cache(&sb.home, "com.ornek.b/x.bin", b"SECOND", 30);
    qk::start_quick_scan_at(&sb.home).unwrap();
    let report =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
    let mut contents: Vec<Vec<u8>> = trash_names(&sb.home)
        .iter()
        .map(|n| fs::read(sb.home.join(".Trash").join(n)).unwrap())
        .collect();
    contents.sort();
    assert_eq!(contents, vec![b"FIRST".to_vec(), b"SECOND".to_vec()]);
}

#[test]
fn n22d_exhausted_trash_names_fail_safely_with_source_intact() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    let path = cache(&sb.home, "com.ornek.a/x.bin", b"KEEP", 30);
    let pid = std::process::id();
    for n in 0..128 {
        write(
            &sb.home.join(format!(".Trash/maccare-{pid}-{n}-x.bin")),
            b"OLD",
        );
    }
    qk::start_quick_scan_at(&sb.home).unwrap();
    let report =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.moved_count, 0, "{report:?}");
    assert_eq!(report.failed_count, 1, "{report:?}");
    assert_eq!(fs::read(&path).unwrap(), b"KEEP");
    for n in 0..128 {
        assert_eq!(
            fs::read(sb.home.join(format!(".Trash/maccare-{pid}-{n}-x.bin"))).unwrap(),
            b"OLD"
        );
    }
}

#[test]
fn n23_folder_state_replays_stale_ids_and_cross_type_ids_are_defined_errors() {
    let _s = serial();
    let sb = sandbox();
    let data = vec![2u8; DUP_SIZE];
    write(&sb.home.join("Downloads/a.bin"), &data);
    write(&sb.home.join("Downloads/b.bin"), &data);
    // İki canlı tarama; ikisiyle aynı seçim.
    let first = dup_scan(&sb.home, "Downloads");
    let second = dup_scan(&sb.home, "Downloads");
    assert_ne!(first.state_id, second.state_id);
    let select = |scan: &fo::DuplicateScanDto| select_all_but(scan, 0, "a.bin");
    let one = fo::clean_duplicates_with_mode(
        &sb.home,
        &sb.home,
        first.state_id,
        &[select(&first)],
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(one.moved_count, 1, "{one:?}");
    // Eski ikinci durum: dosya zaten gitti → hata olarak raporlanır, çift istatistik yok.
    let two = fo::clean_duplicates_with_mode(
        &sb.home,
        &sb.home,
        second.state_id,
        &[select(&second)],
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(two.moved_count, 0, "{two:?}");
    assert_eq!(two.freed_bytes, 0);
    assert_eq!(two.issues.len(), 1, "{two:?}");
    assert_eq!(operations(&sb.home), 1);
    // Tüketilmiş ve uydurma kimlikler.
    for id in [first.state_id, second.state_id, 0, u64::MAX] {
        assert!(
            fo::clean_duplicates_with_mode(&sb.home, &sb.home, id, &[], DisposalMode::Delete)
                .is_err(),
            "{id}"
        );
        assert!(
            fo::clean_photos_with_mode(&sb.home, &sb.home, id, &[], DisposalMode::Delete).is_err(),
            "{id}"
        );
    }
    // Fotoğraf kimliğiyle kopya temizliği: tanımlı hata.
    write(&sb.home.join("Pictures/x.png"), b"png?");
    let photo = fo::scan_photos_at(&sb.home, Path::new("Pictures")).unwrap();
    let error = fo::clean_duplicates_with_mode(
        &sb.home,
        &sb.home,
        photo.state_id,
        &[],
        DisposalMode::Delete,
    );
    assert!(error.is_err());
    // Yanlış türdeki çağrı fotoğraf durumunu da tüketti mi? (davranış kaydı)
    let after = fo::clean_photos_with_mode(
        &sb.home,
        &sb.home,
        photo.state_id,
        &[],
        DisposalMode::Delete,
    );
    eprintln!("[n23] yanlış tür çağrısından sonra fotoğraf durumu: {after:?}");
}

#[test]
fn n24_disk_map_replay_and_second_live_scan_do_not_double_apply() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    write(&sb.home.join("Downloads/f.bin"), &[1; 300]);
    write(&sb.home.join("Downloads/g.bin"), &[2; 100]);
    let scan_a = disk_scan(&sb.home, "Downloads");
    let scan_b = disk_scan(&sb.home, "Downloads");
    assert_ne!(scan_a.scan_id, scan_b.scan_id);
    let first = dm::trash_disk_map_items_with_mode(
        &sb.home,
        scan_a.scan_id,
        &[seg(&["f.bin"])],
        DisposalMode::Trash,
    )
    .unwrap();
    assert_eq!(first.moved_count, 1);
    assert_eq!(first.freed_bytes, 300);
    // Aynı tarama: ağaçtan düşmüş.
    let replay = dm::trash_disk_map_items_with_mode(
        &sb.home,
        scan_a.scan_id,
        &[seg(&["f.bin"])],
        DisposalMode::Trash,
    )
    .unwrap();
    assert_eq!(replay.moved_count, 0, "{replay:?}");
    // Öteki canlı tarama aynı yolu hâlâ görüyor ama dosya yok: kimlik doğrulaması reddeder.
    let other = dm::trash_disk_map_items_with_mode(
        &sb.home,
        scan_b.scan_id,
        &[seg(&["f.bin"])],
        DisposalMode::Trash,
    )
    .unwrap();
    assert_eq!(other.moved_count, 0, "{other:?}");
    assert_eq!(other.freed_bytes, 0);
    assert_eq!(operations(&sb.home), 1);
    // Aynı adla yeniden yaratılan FARKLI dosya, eski tarama kimliğiyle taşınamaz.
    write(&sb.home.join("Downloads/f.bin"), &[9; 300]);
    let stale = dm::trash_disk_map_items_with_mode(
        &sb.home,
        scan_b.scan_id,
        &[seg(&["f.bin"])],
        DisposalMode::Trash,
    )
    .unwrap();
    assert_eq!(stale.moved_count, 0, "{stale:?}");
    assert_eq!(
        fs::read(sb.home.join("Downloads/f.bin")).unwrap(),
        vec![9u8; 300]
    );
    // KEEP_STATES = 2: üçüncü tarama en eskiyi düşürür.
    let _scan_c = disk_scan(&sb.home, "Downloads");
    assert!(
        dm::trash_disk_map_items_with_mode(
            &sb.home,
            scan_a.scan_id,
            &[seg(&["g.bin"])],
            DisposalMode::Trash
        )
        .is_err()
    );
}

#[test]
fn n25_browser_cache_is_not_consumed_but_replay_cannot_double_count() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    let history = "Library/Application Support/Google/Chrome/Default/History";
    write(&sb.home.join(history), &[7u8; 512]);
    let scan = browser_cmd::scan_browser_at(&sb.home).unwrap();
    let entry = &scan.entries[0];
    let selection = vec![browser_cmd::BrowserSelectionDto {
        browser: entry.browser.clone(),
        profile: entry.profile.clone(),
        category: entry.category.clone(),
        path: entry.path.clone(),
    }];
    let first =
        browser_cmd::clean_browser_with_mode(&sb.home, &selection, DisposalMode::Trash).unwrap();
    assert_eq!(first.moved_count, 1, "{first:?}");
    let replay =
        browser_cmd::clean_browser_with_mode(&sb.home, &selection, DisposalMode::Trash).unwrap();
    assert_eq!(replay.moved_count, 0, "{replay:?}");
    assert_eq!(replay.failed_count, 1, "{replay:?}");
    assert_eq!(operations(&sb.home), 1);
    // Aynı adla yeni dosya (farklı inode): eski önbellek kimliğiyle taşınmaz.
    write(&sb.home.join(history), &[8u8; 512]);
    let stale =
        browser_cmd::clean_browser_with_mode(&sb.home, &selection, DisposalMode::Trash).unwrap();
    assert_eq!(stale.moved_count, 0, "{stale:?}");
    assert!(sb.home.join(history).is_file());
}

// ---------------------------------------------------------------------------
// Görev 9: yarım kalan temizlik
// ---------------------------------------------------------------------------

#[test]
fn n26_partial_duplicate_cleanup_reports_errors_and_records_only_successes() {
    let _s = serial();
    for mode in [DisposalMode::Trash, DisposalMode::Delete] {
        let sb = sandbox();
        make_trash(&sb.home);
        let data = vec![6u8; DUP_SIZE];
        write(&sb.home.join("Downloads/keep.bin"), &data);
        write(&sb.home.join("Downloads/ok/copy1.bin"), &data);
        write(&sb.home.join("Downloads/ro/copy2.bin"), &data);
        let scan = dup_scan(&sb.home, "Downloads");
        let selection = select_all_but(&scan, 0, "keep.bin");
        let _lock = chmod(&sb.home.join("Downloads/ro"), 0o555, 0o755);
        let report =
            fo::clean_duplicates_with_mode(&sb.home, &sb.home, scan.state_id, &[selection], mode)
                .unwrap();
        eprintln!("[n26 {mode:?}] {report:?}");
        assert_eq!(report.moved_count, 1, "{mode:?}: {report:?}");
        assert_eq!(report.issues.len(), 1, "{mode:?}: {report:?}");
        assert_eq!(report.freed_bytes, DUP_SIZE as u64);
        assert!(sb.home.join("Downloads/ro/copy2.bin").is_file());
        assert!(sb.home.join("Downloads/keep.bin").is_file());
        assert!(!present(&sb.home.join("Downloads/ok/copy1.bin")));
        let stats = qk::get_statistics_at(&sb.home).unwrap();
        assert_eq!(stats.task_count, 1);
        assert_eq!(stats.history[0].bytes, DUP_SIZE as u64);
    }
}

#[test]
fn n26b_partial_disk_map_cleanup_updates_the_tree_only_for_moved_items() {
    let _s = serial();
    let sb = sandbox();
    write(&sb.home.join("Downloads/a/x.bin"), &[1; 500]);
    write(&sb.home.join("Downloads/b/y.bin"), &[2; 200]);
    write(&sb.home.join("Downloads/c.bin"), &[3; 100]);
    let scan = disk_scan(&sb.home, "Downloads");
    // `b` salt okunur: içindeki dosya silinemez; `a` silinebilir.
    let _lock = chmod(&sb.home.join("Downloads/b"), 0o555, 0o755);
    let report = dm::trash_disk_map_items_with_mode(
        &sb.home,
        scan.scan_id,
        &[seg(&["a"]), seg(&["b", "y.bin"]), seg(&["c.bin"])],
        DisposalMode::Delete,
    )
    .unwrap();
    eprintln!("[n26b] {report:?}");
    assert_eq!(report.moved_count, 2, "{report:?}");
    assert_eq!(report.issues.len(), 1, "{report:?}");
    assert_eq!(report.freed_bytes, 600);
    let tree = report.root.as_ref().unwrap();
    assert_eq!(child_names(tree), vec!["b"]);
    assert_eq!(tree.logical, 200, "ağaç yalnız taşınanları düşmeli");
    assert!(sb.home.join("Downloads/b/y.bin").is_file());
    assert_eq!(operations(&sb.home), 1);
}

#[test]
fn n26c_privacy_off_cleanup_still_reports_but_writes_no_statistics() {
    let _s = serial();
    let sb = sandbox();
    let prefs = persistence::Preferences {
        keep_local_statistics: false,
        ..Default::default()
    };
    persistence::LocalStore::for_home(&sb.home)
        .unwrap()
        .save_preferences(&prefs)
        .unwrap();
    cache(&sb.home, "com.ornek.a/x.bin", &[1; 64], 30);
    qk::start_quick_scan_at(&sb.home).unwrap();
    let report =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Delete)).unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    assert_eq!(operations(&sb.home), 0);
}

// ---------------------------------------------------------------------------
// Ek sınır durumları (sonradan eklenenler)
// ---------------------------------------------------------------------------

#[test]
fn n15f_secure_delete_sees_an_immutable_file_and_rejects_the_whole_folder() {
    // `uchg` yalnız düz Delete ön denetiminde görünmez (n15d); güvenli silmede
    // `faccessat(W_OK)` EPERM verir ve öğeye hiç dokunulmaz.
    let _s = serial();
    let sb = sandbox();
    for index in 0..24 {
        write(
            &sb.home.join(format!("Downloads/proj/f{index:02}.txt")),
            b"data",
        );
    }
    let sticky = sb.home.join("Downloads/proj/f12.txt");
    chflags(&sticky, 0x2).unwrap();
    let _immutable = Immutable(sticky);
    let scan = disk_scan(&sb.home, "Downloads");
    let report = dm::trash_disk_map_items_with_mode(
        &sb.home,
        scan.scan_id,
        &[seg(&["proj"])],
        DisposalMode::SecureDelete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 0, "{report:?}");
    assert!(
        report.issues[0].contains("hiçbir şey silinmedi"),
        "{report:?}"
    );
    assert_eq!(
        fs::read_dir(sb.home.join("Downloads/proj"))
            .unwrap()
            .count(),
        24
    );
}

#[test]
fn n16d_library_subtrees_outside_the_fixed_list_are_deletable_by_design() {
    // Davranış kaydı (AGENTS.md: `Library` yalnız bütün olarak korunur): Mail, Messages,
    // CloudStorage gibi kullanıcı verisi taşıyan alt ağaçlar korunmuyor.
    use scanner::disk_map::is_protected;
    for tree in [
        "Messages",
        "Mail",
        "CloudStorage",
        "Safari",
        "Containers",
        "Group Containers",
        "Preferences",
        "Photos",
        "Calendars",
    ] {
        assert!(
            !is_protected(true, &seg(&["Library", tree])),
            "Library/{tree}"
        );
    }
    let _s = serial();
    let sb = sandbox();
    write(&sb.home.join("Library/Messages/chat.db"), b"MESSAGES");
    write(
        &sb.home.join("Library/CloudStorage/Dropbox/belge.txt"),
        b"CLOUD",
    );
    let scan = disk_scan(&sb.home, "");
    let report = dm::trash_disk_map_items_with_mode(
        &sb.home,
        scan.scan_id,
        &[
            seg(&["Library", "Messages"]),
            seg(&["Library", "CloudStorage", "Dropbox"]),
        ],
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 2, "{report:?}");
    assert!(!present(&sb.home.join("Library/Messages")));
}

#[test]
fn n27_statistics_write_failure_is_not_counted_as_a_failed_file() {
    let _s = serial();
    let sb = sandbox();
    let data = vec![6u8; DUP_SIZE];
    write(&sb.home.join("Downloads/keep.bin"), &data);
    write(&sb.home.join("Downloads/drop.bin"), &data);
    // İstatistik dosyası bozuk: kayıt başarısız olur, temizlik yine de yapılır.
    write(
        &sb.home
            .join("Library/Application Support/MacCare/statistics.toml"),
        b"this is { not toml",
    );
    let scan = dup_scan(&sb.home, "Downloads");
    let selection = select_all_but(&scan, 0, "keep.bin");
    let report = fo::clean_duplicates_with_mode(
        &sb.home,
        &sb.home,
        scan.state_id,
        &[selection],
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
    // Arayüz `failed = issues.length` varsayar (ui/app.js readCleanReport): dosya hatası yokken boş olmalı.
    assert!(
        report.issues.is_empty(),
        "tüm dosyalar taşındı, `issues` yalnız istatistik uyarısı içeriyor: {:?}",
        report.issues
    );
}

#[test]
fn n27b_statistics_write_failure_still_completes_the_clean_and_names_the_cause() {
    let _s = serial();
    let sb = sandbox();
    let data = vec![6u8; DUP_SIZE];
    write(&sb.home.join("Downloads/keep.bin"), &data);
    write(&sb.home.join("Downloads/drop.bin"), &data);
    write(
        &sb.home
            .join("Library/Application Support/MacCare/statistics.toml"),
        b"this is { not toml",
    );
    let scan = dup_scan(&sb.home, "Downloads");
    let selection = select_all_but(&scan, 0, "keep.bin");
    let report = fo::clean_duplicates_with_mode(
        &sb.home,
        &sb.home,
        scan.state_id,
        &[selection],
        DisposalMode::Delete,
    )
    .unwrap();
    assert_eq!(report.moved_count, 1);
    assert!(!present(&sb.home.join("Downloads/drop.bin")));
    // Neden adlandırılır ama dosya hatası değildir: `notes`ta durur, `issues` boş kalır (P17-B7).
    assert!(report.issues.is_empty(), "{report:?}");
    assert_eq!(report.notes.len(), 1, "{report:?}");
    assert!(
        report.notes[0].starts_with("İstatistik kaydı yapılamadı"),
        "{report:?}"
    );
    // Bozuk dosya olduğu gibi kalır (üzerine yazılmaz).
    assert_eq!(
        fs::read(
            sb.home
                .join("Library/Application Support/MacCare/statistics.toml")
        )
        .unwrap(),
        b"this is { not toml"
    );
}

#[test]
fn n28_quick_scan_treats_an_upper_case_app_bundle_as_a_package() {
    let _s = serial();
    let sb = sandbox();
    cache(
        &sb.home,
        "com.ornek.x/Lower.app/Contents/a.bin",
        &[1; 64],
        30,
    );
    cache(
        &sb.home,
        "com.ornek.x/Upper.APP/Contents/b.bin",
        &[2; 64],
        30,
    );
    let scan = qk::start_quick_scan_at(&sb.home).unwrap();
    assert_eq!(
        scan.total_items, 0,
        "paket içi dosyalar aday olmamalı: {scan:?}"
    );
}

#[test]
fn n28b_quick_scan_skips_a_lower_case_app_bundle() {
    let _s = serial();
    let sb = sandbox();
    cache(
        &sb.home,
        "com.ornek.x/Lower.app/Contents/a.bin",
        &[1; 64],
        30,
    );
    cache(&sb.home, "com.ornek.x/plain/c.bin", &[3; 64], 30);
    let scan = qk::start_quick_scan_at(&sb.home).unwrap();
    assert_eq!(scan.total_items, 1, "{scan:?}");
}

#[test]
fn n29_trash_mode_without_a_trash_folder_fails_before_consuming_any_state_in_every_flow() {
    let _s = serial();
    let sb = sandbox();
    let data = vec![1u8; DUP_SIZE];
    write(&sb.home.join("Downloads/a.bin"), &data);
    write(&sb.home.join("Downloads/b.bin"), &data);
    write(&sb.home.join("Pictures/p.png"), b"png?");
    let dups = dup_scan(&sb.home, "Downloads");
    let sel = select_all_but(&dups, 0, "a.bin");
    let error = fo::clean_duplicates_with_mode(
        &sb.home,
        &sb.home,
        dups.state_id,
        std::slice::from_ref(&sel),
        DisposalMode::Trash,
    )
    .unwrap_err();
    eprintln!("[n29] duplicates: {error}");
    // Durum tüketilmedi: Çöp oluşturulunca aynı kimlikle sürer.
    make_trash(&sb.home);
    let report = fo::clean_duplicates_with_mode(
        &sb.home,
        &sb.home,
        dups.state_id,
        &[sel],
        DisposalMode::Trash,
    )
    .unwrap();
    assert_eq!(report.moved_count, 1, "{report:?}");
    fs::remove_dir(sb.home.join(".Trash")).ok();
    for entry in fs::read_dir(&sb.home).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name() == ".Trash" {
            fs::remove_dir_all(entry.path()).unwrap();
        }
    }
    write(&sb.home.join("Downloads/q.bin"), b"q");
    let scan = disk_scan(&sb.home, "Downloads");
    let error = dm::trash_disk_map_items_with_mode(
        &sb.home,
        scan.scan_id,
        &[seg(&["q.bin"])],
        DisposalMode::Trash,
    )
    .unwrap_err();
    eprintln!("[n29] disk map: {error}");
    assert!(sb.home.join("Downloads/q.bin").is_file());
}

#[test]
fn n30_missing_trash_folder_gives_turkish_guidance() {
    let _s = serial();
    let sb = sandbox();
    cache(&sb.home, "com.ornek.a/x.bin", &[1; 64], 30);
    qk::start_quick_scan_at(&sb.home).unwrap();
    let error =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Trash)).unwrap_err();
    assert!(
        error.contains("Çöp"),
        "ileti Çöp Sepeti'ni anmalı ve ne yapılacağını söylemeli: {error:?}"
    );
}

#[test]
fn n30b_trash_mode_permission_failure_is_reported_in_turkish() {
    let _s = serial();
    let sb = sandbox();
    make_trash(&sb.home);
    let ro = cache(&sb.home, "com.ornek.ro/x.bin", &[1; 64], 30);
    qk::start_quick_scan_at(&sb.home).unwrap();
    let _lock = chmod(ro.parent().unwrap(), 0o555, 0o755);
    let report =
        qk::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Trash)).unwrap();
    assert_eq!(report.failed_count, 1, "{report:?}");
    assert!(
        !report.issues[0].contains("os error"),
        "ham işletim sistemi iletisi: {:?}",
        report.issues[0]
    );
}
