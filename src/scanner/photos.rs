use std::{
    io,
    io::BufReader,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use image::{ImageReader, Limits};

use super::selected::{SelectedFile, SelectedRoot, walk};

const MAX_INPUT_BYTES: u64 = 128 * 1024 * 1024;
const MAX_IMAGE_WIDTH: u32 = 20_000;
const MAX_IMAGE_HEIGHT: u32 = 20_000;
const MAX_ALLOC_BYTES: u64 = 256 * 1024 * 1024;
const MIB: u64 = 1024 * 1024;
const CORRUPT: &str = "görüntü bozuk ya da biçimi tanınmıyor";

/// Quality hints computed locally from a downscaled grayscale copy.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct QualityFlags {
    pub blurry: bool,
    pub dark: bool,
}

#[derive(Clone, Debug)]
pub struct ImageResult {
    pub file: SelectedFile,
    pub dimensions: Option<(u32, u32)>,
    pub error: Option<String>,
    /// 8x8 difference hash; `None` when decoding failed.
    pub dhash: Option<u64>,
    pub quality: Option<QualityFlags>,
}

#[derive(Clone, Debug)]
pub struct PhotoResult {
    pub root: SelectedRoot,
    pub images: Vec<ImageResult>,
    pub selected: Vec<bool>,
    /// Indices of visually similar photos (Hamming distance over dHash).
    pub similar_groups: Vec<Vec<usize>>,
    pub issues: Vec<String>,
    /// HEIC/HEIF files: listed instead of silently skipped, never decoded here.
    // Only `tauri_commands::folders` reads it; test crates that include the scanner alone do not.
    #[allow(dead_code)]
    pub unsupported: Vec<SelectedFile>,
    pub inspected: usize,
    pub cancelled: bool,
}

/// 8x8 difference hash of a decoded image (CCleaner-style similarity).
pub fn dhash_value(image: &image::DynamicImage) -> u64 {
    let thumb = image.thumbnail_exact(9, 8).to_luma8();
    let mut bits = 0_u64;
    for y in 0..8 {
        for x in 0..8 {
            let left = thumb.get_pixel(x, y).0[0];
            let right = thumb.get_pixel(x + 1, y).0[0];
            if left > right {
                bits |= 1 << (y * 8 + x);
            }
        }
    }
    bits
}

pub fn hamming(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

/// Blur and darkness hints from a 64x64 grayscale copy. Fixed thresholds live
/// here only: Laplacian variance < 100.0 → blurry; mean < 40/255 → dark.
pub fn quality_flags(image: &image::DynamicImage) -> QualityFlags {
    let gray = image.thumbnail_exact(64, 64).to_luma8();
    let mut responses = Vec::with_capacity(62 * 62);
    for y in 1..63 {
        for x in 1..63 {
            let center = i32::from(gray.get_pixel(x, y).0[0]);
            let north = i32::from(gray.get_pixel(x, y - 1).0[0]);
            let south = i32::from(gray.get_pixel(x, y + 1).0[0]);
            let west = i32::from(gray.get_pixel(x - 1, y).0[0]);
            let east = i32::from(gray.get_pixel(x + 1, y).0[0]);
            responses.push(north + south + west + east - 4 * center);
        }
    }
    let mean = responses.iter().sum::<i32>() as f32 / responses.len() as f32;
    let variance = responses
        .iter()
        .map(|response| {
            let delta = *response as f32 - mean;
            delta * delta
        })
        .sum::<f32>()
        / responses.len() as f32;
    let brightness = gray
        .pixels()
        .map(|pixel| f32::from(pixel.0[0]) / 255.0)
        .sum::<f32>()
        / (64.0 * 64.0);
    QualityFlags {
        blurry: variance < 100.0,
        dark: brightness < 40.0 / 255.0,
    }
}

/// Group images whose dHash values are within `SIMILAR_HAMMING` bits.
pub const SIMILAR_HAMMING: u32 = 8;

/// A dHash needs at least this many set bits to tell images apart. Hamming
/// distance is at most `popcount(a) + popcount(b)`, so two flat or near-flat
/// images (a blank page, a plain screenshot, a scan with one small mark) would
/// always be "similar" whatever they show. Natural photos set roughly 20 to 45
/// of the 64 bits.
pub const MIN_INFORMATIVE_BITS: u32 = 12;

/// False for hashes too sparse to compare (flat, or a single faint edge).
pub fn is_comparable(hash: u64) -> bool {
    hash.count_ones() >= MIN_INFORMATIVE_BITS
}

/// Groups chained by `SIMILAR_HAMMING`; inside a group the copy to keep comes first: the
/// highest resolution, then the larger file, then the earlier index. The UI keeps `group[0]`
/// and offers the rest, so the order must not depend on the folder listing.
fn similar_groups(images: &[ImageResult]) -> Vec<Vec<usize>> {
    let hashed: Vec<(usize, u64)> = images
        .iter()
        .enumerate()
        .filter_map(|(index, result)| {
            result
                .dhash
                .filter(|&hash| is_comparable(hash))
                .map(|hash| (index, hash))
        })
        .collect();
    if hashed.is_empty() {
        return Vec::new();
    }
    let mut parent: Vec<usize> = (0..hashed.len()).collect();
    fn find(parent: &mut [usize], mut node: usize) -> usize {
        while parent[node] != node {
            parent[node] = parent[parent[node]];
            node = parent[node];
        }
        node
    }
    // ponytail: all pairs, no size cap. Decoding each image costs milliseconds, a pair
    // comparison nanoseconds, so this stays below the decode time up to ~100k photos; a
    // 9-chunk pigeonhole index is the upgrade if that ever changes.
    for a in 0..hashed.len() {
        for b in (a + 1)..hashed.len() {
            if hamming(hashed[a].1, hashed[b].1) <= SIMILAR_HAMMING {
                let root_a = find(&mut parent, a);
                let root_b = find(&mut parent, b);
                if root_a != root_b {
                    parent[root_b] = root_a;
                }
            }
        }
    }
    let mut groups: Vec<Vec<usize>> = vec![Vec::new(); hashed.len()];
    for (position, (index, _)) in hashed.iter().enumerate() {
        groups[find(&mut parent, position)].push(*index);
    }
    let mut groups: Vec<Vec<usize>> = groups.into_iter().filter(|group| group.len() > 1).collect();
    for group in &mut groups {
        group.sort_by_key(|&index| {
            let pixels = images[index]
                .dimensions
                .map_or(0, |(width, height)| u64::from(width) * u64::from(height));
            (
                std::cmp::Reverse(pixels),
                std::cmp::Reverse(images[index].file.identity.size),
                index,
            )
        });
    }
    groups
}

/// Decode supported images individually with input, dimension and allocation limits.
pub fn scan(
    root: SelectedRoot,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(usize),
) -> PhotoResult {
    let walked = walk(&root, cancelled, &mut progress);
    let mut images = Vec::new();
    let mut inspected = walked.inspected;
    let (mut unsupported, files): (Vec<_>, Vec<_>) = walked
        .files
        .into_iter()
        .filter(|file| supported(&file.relative_path) || heif(&file.relative_path))
        .partition(|file| heif(&file.relative_path));
    for file in files {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        inspected += 1;
        if inspected.is_multiple_of(64) {
            progress(inspected);
        }
        match decode_image(&root, &file) {
            Ok(decoded) => {
                let dhash = dhash_value(&decoded);
                let quality = quality_flags(&decoded);
                images.push(ImageResult {
                    dimensions: Some((decoded.width(), decoded.height())),
                    file,
                    error: None,
                    dhash: Some(dhash),
                    quality: Some(quality),
                });
            }
            Err(error) => images.push(ImageResult {
                file,
                dimensions: None,
                error: Some(error.to_string()),
                dhash: None,
                quality: None,
            }),
        }
    }
    let was_cancelled = cancelled.load(Ordering::Relaxed);
    let similar = if was_cancelled {
        Vec::new()
    } else {
        similar_groups(&images)
    };
    if was_cancelled {
        images.clear();
        unsupported.clear();
    }
    let selected = vec![false; images.len()];
    PhotoResult {
        root,
        images,
        selected,
        similar_groups: similar,
        issues: walked.issues,
        unsupported,
        inspected,
        cancelled: was_cancelled,
    }
}

fn extension_is(path: &Path, names: &[&str]) -> bool {
    path.extension().is_some_and(|extension| {
        names.contains(
            &extension
                .to_str()
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str(),
        )
    })
}

fn supported(path: &Path) -> bool {
    extension_is(
        path,
        &["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff"],
    )
}

/// Apple's HEIC/HEIF (and Sony's `.hif`): the `image` crate has no decoder for them, so they
/// are reported to the user instead of being dropped without a word.
fn heif(path: &Path) -> bool {
    extension_is(path, &["heic", "heif", "hif"])
}

/// A decoder failure as a Turkish sentence. OS errors keep their errno so the command layer
/// can translate them; everything else the decoder says is a damaged or unknown file.
fn unreadable(error: image::ImageError) -> io::Error {
    match error {
        image::ImageError::IoError(inner) if inner.raw_os_error().is_some() => inner,
        image::ImageError::Limits(_) => io::Error::new(
            io::ErrorKind::InvalidData,
            "görüntü bellek ya da boyut sınırını aşıyor, taranmadı",
        ),
        _ => io::Error::new(io::ErrorKind::InvalidData, CORRUPT),
    }
}

fn decode_image(root: &SelectedRoot, file: &SelectedFile) -> io::Result<image::DynamicImage> {
    if file.identity.size > MAX_INPUT_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "görüntü dosyası {} MiB sınırını aşıyor, taranmadı",
                MAX_INPUT_BYTES / MIB
            ),
        ));
    }
    let header = root.open_file(file)?;
    // Header only: no limits here, so an oversized file reports its real dimensions below.
    let header_reader = ImageReader::new(BufReader::new(header)).with_guessed_format()?;
    let dimensions = header_reader.into_dimensions().map_err(unreadable)?;
    let (width, height) = dimensions;
    if width > MAX_IMAGE_WIDTH || height > MAX_IMAGE_HEIGHT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "görüntü boyutları ({width} × {height} piksel) en fazla {MAX_IMAGE_WIDTH} × {MAX_IMAGE_HEIGHT} pikseli aşıyor, taranmadı"
            ),
        ));
    }
    if u64::from(width) * u64::from(height) * 4 > MAX_ALLOC_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "görüntü çözülünce {} MiB bellek sınırını aşardı ({width} × {height} piksel), taranmadı",
                MAX_ALLOC_BYTES / MIB
            ),
        ));
    }
    let opened = root.open_file(file)?;
    let mut reader = ImageReader::new(BufReader::new(opened)).with_guessed_format()?;
    reader.limits(image_limits());
    let decoded = reader.decode().map_err(unreadable)?;
    if (decoded.width(), decoded.height()) != dimensions {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "görüntü okunurken değişti, taranmadı",
        ));
    }
    Ok(decoded)
}

fn image_limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_WIDTH);
    limits.max_image_height = Some(MAX_IMAGE_HEIGHT);
    limits.max_alloc = Some(MAX_ALLOC_BYTES);
    limits
}
