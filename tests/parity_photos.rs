use std::sync::atomic::AtomicBool;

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
#[path = "../src/theme.rs"]
mod theme;

use scanner::photos::{ImageResult, dhash_value, hamming, quality_flags};

fn canonical(guard: &tempfile::TempDir) -> std::path::PathBuf {
    guard.path().canonicalize().unwrap()
}

/// Smooth vertical gradient — low detail, mean brightness ~128.
fn gradient_image(size: u32) -> image::DynamicImage {
    image::DynamicImage::ImageLuma8(image::ImageBuffer::from_fn(size, size, |x, _| {
        image::Luma([(x * 255 / size.max(1)) as u8])
    }))
}

/// Hard checkerboard — sharp edges, high Laplacian variance.
fn checker_image(size: u32, block: u32, invert: bool) -> image::DynamicImage {
    image::DynamicImage::ImageLuma8(image::ImageBuffer::from_fn(size, size, |x, y| {
        let on = ((x / block) + (y / block)).is_multiple_of(2);
        let value = if on { 230u8 } else { 20u8 };
        image::Luma([if invert { 255 - value } else { value }])
    }))
}

/// Box blur a luma image by averaging a `radius` neighbourhood.
fn blurred(image: &image::DynamicImage, radius: u32) -> image::DynamicImage {
    let source = image.to_luma8();
    let (width, height) = source.dimensions();
    let mut out = image::ImageBuffer::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let mut sum = 0u64;
            let mut count = 0u64;
            for dy in -(radius as i64)..=(radius as i64) {
                for dx in -(radius as i64)..=(radius as i64) {
                    let nx = (x as i64 + dx).clamp(0, width as i64 - 1) as u32;
                    let ny = (y as i64 + dy).clamp(0, height as i64 - 1) as u32;
                    sum += source.get_pixel(nx, ny).0[0] as u64;
                    count += 1;
                }
            }
            out.put_pixel(x, y, image::Luma([(sum / count) as u8]));
        }
    }
    image::DynamicImage::ImageLuma8(out)
}

#[test]
fn identical_and_scaled_copies_share_dhash() {
    let image = checker_image(256, 16, false);
    let scaled = image.resize_exact(512, 512, image::imageops::FilterType::Nearest);
    let hash = dhash_value(&image);
    let scaled_hash = dhash_value(&scaled);
    assert_eq!(hamming(hash, scaled_hash), 0);
}

#[test]
fn inverted_image_has_distant_hash() {
    let image = gradient_image(256);
    let inverted =
        image::DynamicImage::ImageLuma8(image::ImageBuffer::from_fn(256, 256, |x, _| {
            image::Luma([(255 - (x * 255 / 256)) as u8])
        }));
    assert!(hamming(dhash_value(&image), dhash_value(&inverted)) >= 32);
}

#[test]
fn detail_free_gradient_is_flagged_blurry_but_sharp_checker_is_not() {
    let sharp = checker_image(256, 16, false);
    let smooth = blurred(&gradient_image(256), 4);
    assert!(!quality_flags(&sharp).blurry);
    assert!(quality_flags(&smooth).blurry);
}

#[test]
fn dark_image_is_flagged_dark() {
    let dark =
        image::DynamicImage::ImageLuma8(image::ImageBuffer::from_pixel(64, 64, image::Luma([16])));
    assert!(quality_flags(&dark).dark);
    let bright =
        image::DynamicImage::ImageLuma8(image::ImageBuffer::from_pixel(64, 64, image::Luma([200])));
    assert!(!quality_flags(&bright).dark);
}

#[test]
fn scan_reports_similarity_groups_and_quality() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let image = checker_image(128, 16, false);
    let different = gradient_image(128);

    image
        .save_with_format(home.join("a.png"), image::ImageFormat::Png)
        .unwrap();
    image
        .save_with_format(home.join("a-kopya.png"), image::ImageFormat::Png)
        .unwrap();
    different
        .save_with_format(home.join("farkli.png"), image::ImageFormat::Png)
        .unwrap();
    std::fs::write(home.join("bozuk.png"), b"bu bir resim degil").unwrap();

    let root = scanner::selected::SelectedRoot::open(&home).unwrap();
    let result = scanner::photos::scan(root, &AtomicBool::new(false), |_| {});

    assert_eq!(result.images.len(), 4);
    let broken = result
        .images
        .iter()
        .find(|image| image.file.relative_path.to_string_lossy().contains("bozuk"))
        .expect("broken file kept in results");
    assert!(broken.error.is_some());
    assert!(broken.dhash.is_none());
    assert!(broken.quality.is_none());

    let a_hash = result
        .images
        .iter()
        .find(|image| {
            image
                .file
                .relative_path
                .to_string_lossy()
                .ends_with("a.png")
        })
        .unwrap()
        .dhash
        .expect("decoded image hashed");
    let copy_hash = result
        .images
        .iter()
        .find(|image| {
            image
                .file
                .relative_path
                .to_string_lossy()
                .contains("a-kopya")
        })
        .unwrap()
        .dhash
        .unwrap();
    assert_eq!(hamming(a_hash, copy_hash), 0);

    let group = result
        .similar_groups
        .iter()
        .find(|group| group.len() > 1)
        .expect("identical copies grouped");
    assert_eq!(group.len(), 2);
}

#[test]
fn image_result_defaults_keep_old_fields() {
    // Struct grows new optional fields without breaking existing construction sites.
    let entry = ImageResult {
        file: scanner::selected::SelectedFile {
            relative_path: "x.png".into(),
            identity: scanner::FileIdentity {
                size: 1,
                modified: std::time::UNIX_EPOCH,
                device: 1,
                inode: 1,
            },
        },
        dimensions: Some((8, 8)),
        error: None,
        dhash: Some(7),
        quality: None,
    };
    assert_eq!(entry.dhash, Some(7));
}

#[test]
fn sparse_hashes_are_not_comparable_but_structured_ones_are() {
    use scanner::photos::{MIN_INFORMATIVE_BITS, SIMILAR_HAMMING, is_comparable};
    // Neden: uzaklık <= bit sayıları toplamı; 4+4 bitlik iki seyrek hash içerikten
    // bağımsız olarak "benzer" çıkardı.
    let (first, second) = (0b1111_u64, 0b1111_u64 << 8);
    assert!(hamming(first, second) <= SIMILAR_HAMMING);
    assert!(!is_comparable(first) && !is_comparable(second));
    assert!(!is_comparable(0), "düz görüntü (dHash 0)");
    assert!(!is_comparable((1 << (MIN_INFORMATIVE_BITS - 1)) - 1));
    assert!(is_comparable((1 << MIN_INFORMATIVE_BITS) - 1));
    assert!(
        is_comparable(0x5555_5555_5555_5555),
        "doğal fotoğraf ~32 bit"
    );
    assert!(
        is_comparable(u64::MAX),
        "yoğun gradyan hâlâ karşılaştırılır"
    );
}
