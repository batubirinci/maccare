//! Fotoğraflar: sessiz kayıplar. HEIC/HEIF dosyaları söylenmeden atlanmaz, okunamayan görüntü
//! Türkçe nedenle gelir, benzer gruptaki ilk (saklanan) kopya en yüksek çözünürlüklüdür,
//! benzerlik büyük kütüphanede de aynı sonucu verir. Yalnız tempdir kullanır.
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
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use scanner::{photos, selected::SelectedRoot};
use tauri_commands::folders;

fn home() -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    (guard, home)
}

fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

fn write_bytes(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

/// 9x8 blok ızgarası; komşu bloklar arasındaki yön `bits` ile dHash'e birebir yansır.
fn pattern_image(bits: u64, block: u32) -> image::GrayImage {
    let mut grid = [[0u8; 9]; 8];
    for (y, row) in grid.iter_mut().enumerate() {
        let mut value: i32 = 128;
        row[0] = value as u8;
        for x in 0..8 {
            value += if (bits >> (y * 8 + x)) & 1 == 1 {
                -14
            } else {
                14
            };
            row[x + 1] = value as u8;
        }
    }
    image::GrayImage::from_fn(9 * block, 8 * block, |x, y| {
        image::Luma([grid[(y / block) as usize][(x / block) as usize]])
    })
}

/// Yeterince bilgili (en az 12 küme bit) deterministik dHash deseni.
fn random_bits(seed: u64) -> u64 {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for _ in 0..4 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
    }
    state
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

/// Başlığı geçerli, boyutu istenen değerde olan ama pikseli olmayan PNG (kod çözme hiç başlamaz).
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
    // Gerçek bir dosya gibi en az bir IDAT parçası olmadan PNG başlığı okunmuş sayılmaz.
    let mut idat = b"IDAT".to_vec();
    idat.extend([0x78, 0x9C, 0, 0, 0, 0]);
    out.extend(6u32.to_be_bytes());
    out.extend(&idat);
    out.extend(crc32(&idat).to_be_bytes());
    out.extend(0u32.to_be_bytes());
    out.extend(b"IEND");
    out.extend(crc32(b"IEND").to_be_bytes());
    out
}

fn scan(dir: &Path) -> photos::PhotoResult {
    let root = SelectedRoot::open(dir).unwrap();
    photos::scan(root, &AtomicBool::new(false), |_| {})
}

fn name_of(result: &photos::PhotoResult, index: usize) -> String {
    result.images[index]
        .file
        .relative_path
        .to_string_lossy()
        .into_owned()
}

fn error_of(result: &photos::PhotoResult, name: &str) -> String {
    result
        .images
        .iter()
        .find(|image| image.file.relative_path.to_string_lossy() == name)
        .unwrap_or_else(|| panic!("{name} listede yok"))
        .error
        .clone()
        .unwrap_or_else(|| panic!("{name} için hata yok"))
}

// --- P20-B10: HEIC/HEIF ---

#[test]
fn heic_and_heif_files_are_collected_instead_of_silently_skipped() {
    let (_guard, home) = home();
    pattern_image(7, 4).save(home.join("ok.png")).unwrap();
    write_bytes(&home.join("IMG_0001.HEIC"), b"x");
    write_bytes(&home.join("sub/IMG_0002.heif"), b"x");
    write_bytes(&home.join("IMG_0003.hif"), b"x");
    write_bytes(&home.join("scan.pdf"), b"%PDF");

    let result = scan(&home);
    assert_eq!(result.images.len(), 1, "yalnız ok.png çözülür");
    let mut names: Vec<String> = result
        .unsupported
        .iter()
        .map(|file| file.relative_path.to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["IMG_0001.HEIC", "IMG_0003.hif", "sub/IMG_0002.heif"]
    );
}

#[test]
fn the_heic_notice_counts_only_files_the_user_may_see() {
    let (_guard, home) = home();
    write_bytes(&home.join("Pictures/a.HEIC"), b"x");
    // `.ssh` korunan ağaçtır: içindeki dosya ne satır ne de sayıdır.
    write_bytes(&home.join(".ssh/key.heic"), b"x");

    let dto = folders::scan_photos_at(&home, &home).unwrap();
    assert_eq!(dto.photos.len(), 0);
    let notices: Vec<&String> = dto
        .issues
        .iter()
        .filter(|issue| issue.contains("HEIC"))
        .collect();
    assert_eq!(notices.len(), 1, "{:?}", dto.issues);
    assert!(notices[0].starts_with("1 HEIC/HEIF dosyası"), "{notices:?}");
    assert!(notices[0].contains("desteklenmediği"), "{notices:?}");
}

#[test]
fn no_heic_files_means_no_heic_notice() {
    let (_guard, home) = home();
    pattern_image(7, 4).save(home.join("ok.png")).unwrap();
    let dto = folders::scan_photos_at(&home, &home).unwrap();
    assert!(dto.issues.is_empty(), "{:?}", dto.issues);
}

// --- P20-B9: saklanan kopya ---

#[test]
fn the_kept_copy_of_a_similar_group_is_the_highest_resolution_one() {
    let (_guard, home) = home();
    // Aynı görüntü üç çözünürlükte; klasör sırası ne olursa olsun en büyüğü ilk gelir.
    let bits = random_bits(900);
    pattern_image(bits, 2)
        .save(home.join("a-small.png"))
        .unwrap();
    pattern_image(bits, 16)
        .save(home.join("b-big.png"))
        .unwrap();
    pattern_image(bits, 8).save(home.join("c-mid.png")).unwrap();

    let result = scan(&home);
    assert_eq!(result.similar_groups.len(), 1);
    let ordered: Vec<String> = result.similar_groups[0]
        .iter()
        .map(|&index| name_of(&result, index))
        .collect();
    assert_eq!(ordered, ["b-big.png", "c-mid.png", "a-small.png"]);
}

#[test]
fn equal_resolution_copies_keep_the_larger_file() {
    let (_guard, home) = home();
    // Klasör sırası dosya adıyla uyuşmasın diye 12 çift: büyük dosya hep "-b" ya da "-a" değil,
    // adı ne olursa olsun ilk gelmeli.
    for pair in 0..12u64 {
        let plain = home.join(format!("p{pair:02}-plain.png"));
        pattern_image(random_bits(901 + pair), 4)
            .save(&plain)
            .unwrap();
        let mut padded = fs::read(&plain).unwrap();
        padded.extend(vec![0u8; 4096]);
        write_bytes(&home.join(format!("p{pair:02}-padded.png")), &padded);
    }

    let result = scan(&home);
    assert_eq!(result.similar_groups.len(), 12);
    for group in &result.similar_groups {
        let first = name_of(&result, group[0]);
        assert!(
            first.ends_with("-padded.png"),
            "aynı çözünürlükte büyük dosya saklanır: {first}"
        );
    }
}

#[test]
fn group_order_does_not_depend_on_the_folder_listing() {
    let (_guard, home) = home();
    for pair in 0..12u64 {
        let bits = random_bits(3_000 + pair);
        pattern_image(bits, 16)
            .save(home.join(format!("p{pair:02}-hi.png")))
            .unwrap();
        pattern_image(bits, 2)
            .save(home.join(format!("p{pair:02}-lo.png")))
            .unwrap();
    }
    let result = scan(&home);
    assert_eq!(result.similar_groups.len(), 12);
    for group in &result.similar_groups {
        let first = name_of(&result, group[0]);
        assert!(first.ends_with("-hi.png"), "{first}");
    }
}

// --- P20-B4: okunamayan görüntü Türkçe, nedeniyle gelir ---

#[test]
fn unreadable_images_get_turkish_reasons_that_name_the_cause() {
    let (_guard, home) = home();
    write_bytes(
        &home.join("garbage.jpg"),
        &[0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3, 4, 5],
    );
    write_bytes(&home.join("empty.png"), b"");
    write_bytes(&home.join("text.png"), b"this is not an image at all");
    write_bytes(&home.join("huge.png"), &fake_png_header(30_000, 30_000));
    write_bytes(&home.join("alloc.png"), &fake_png_header(15_000, 15_000));
    let big = fs::File::create(home.join("big.tiff")).unwrap();
    big.set_len(129 * 1024 * 1024).unwrap();
    pattern_image(5, 4).save(home.join("good.png")).unwrap();
    let valid = fs::read(home.join("good.png")).unwrap();
    write_bytes(&home.join("truncated.png"), &valid[..valid.len() / 2]);

    let result = scan(&home);
    for name in ["garbage.jpg", "empty.png", "text.png", "truncated.png"] {
        let message = error_of(&result, name);
        assert!(message.contains("bozuk"), "{name}: {message:?}");
    }
    let huge = error_of(&result, "huge.png");
    assert!(
        huge.contains("30000 × 30000") && huge.contains("20000 × 20000") && huge.contains("piksel"),
        "{huge:?}"
    );
    let alloc = error_of(&result, "alloc.png");
    assert!(
        alloc.contains("bellek") && alloc.contains("256 MiB"),
        "{alloc:?}"
    );
    let size = error_of(&result, "big.tiff");
    assert!(size.contains("128 MiB"), "{size:?}");
    for image in &result.images {
        if let Some(message) = &image.error {
            for english in [
                "error",
                "exceeds",
                "Format",
                "could not",
                "Unsupported",
                "limit",
            ] {
                assert!(
                    !message.contains(english),
                    "ham İngilizce sızıyor: {message:?}"
                );
            }
            assert!(
                message.ends_with("taranmadı") || message.contains("bozuk"),
                "{message:?}"
            );
        }
    }
}

#[test]
fn photo_read_errors_and_issues_go_through_the_turkish_layer() {
    if is_root() {
        return;
    }
    let (_guard, home) = home();
    let pics = home.join("Pictures");
    pattern_image(5, 4)
        .save({
            fs::create_dir_all(&pics).unwrap();
            pics.join("locked.png")
        })
        .unwrap();
    let locked = pics.join("locked.png");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    write_bytes(&pics.join("closed/inner.png"), b"x");
    let closed = pics.join("closed");
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();

    let dto = folders::scan_photos_at(&home, Path::new("Pictures"));
    // Temizlik için izinleri her durumda geri ver.
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o644)).unwrap();
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o755)).unwrap();
    let dto = dto.unwrap();

    let photo = dto
        .photos
        .iter()
        .find(|photo| photo.path.ends_with("locked.png"))
        .expect("kilitli dosya listede");
    let message = photo.error.clone().expect("kilitli dosya hata göstermeli");
    assert!(message.contains("izin"), "{message:?}");
    for text in dto.issues.iter().chain(std::iter::once(&message)) {
        assert!(
            !text.contains("os error") && !text.contains("Permission denied"),
            "ham işletim sistemi metni sızıyor: {text:?}"
        );
    }
    assert!(
        dto.issues.iter().any(|issue| issue.contains("closed")),
        "kapalı klasör bildirilmeli: {:?}",
        dto.issues
    );
}
