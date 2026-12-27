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
        .partition(|file| !cfg!(target_os = "macos") && heif(&file.relative_path));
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

/// Apple's HEIC/HEIF (and Sony's `.hif`): decoded read-only via macOS ImageIO
/// (`CGImageSource`) on macOS, or reported as unsupported on non-macOS builds.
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

fn check_dimensions(width: u32, height: u32) -> io::Result<()> {
    if width == 0 || height == 0 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, CORRUPT));
    }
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
    Ok(())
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
    #[cfg(target_os = "macos")]
    if heif(&file.relative_path) {
        return imageio::decode_heif(root, file);
    }
    let header = root.open_file(file)?;
    // Header only: no limits here, so an oversized file reports its real dimensions below.
    let header_reader = ImageReader::new(BufReader::new(header)).with_guessed_format()?;
    let dimensions = header_reader.into_dimensions().map_err(unreadable)?;
    let (width, height) = dimensions;
    check_dimensions(width, height)?;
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

#[cfg(target_os = "macos")]
mod imageio {
    use std::{
        ffi::c_void,
        io::{self, Read},
        ptr,
    };

    use core_foundation_sys::{
        base::{CFGetTypeID, CFIndex, CFRelease, CFTypeRef, kCFAllocatorDefault},
        data::{CFDataCreate, CFDataRef},
        dictionary::{CFDictionaryGetValue, CFDictionaryRef},
        number::{CFNumberGetTypeID, CFNumberGetValue, CFNumberRef, kCFNumberSInt64Type},
        string::CFStringRef,
    };

    use super::super::selected::{SelectedFile, SelectedRoot};
    use super::{CORRUPT, MAX_INPUT_BYTES, MIB, check_dimensions};

    type CGImageSourceRef = *const c_void;
    type CGImageRef = *const c_void;
    type CGColorSpaceRef = *const c_void;
    type CGContextRef = *const c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGSize {
        width: f64,
        height: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGRect {
        origin: CGPoint,
        size: CGSize,
    }

    /// `kCGImageAlphaNoneSkipLast (5) | kCGBitmapByteOrder32Big (4 << 12)`:
    /// bellekte ön-çarpımsız `[R, G, B, X]` sırası üretir; dHash ve parlaklık bozulmaz.
    const BITMAP_INFO_RGBX: u32 = 5 | (4 << 12);

    #[link(name = "ImageIO", kind = "framework")]
    unsafe extern "C" {
        static kCGImagePropertyPixelWidth: CFStringRef;
        static kCGImagePropertyPixelHeight: CFStringRef;
        fn CGImageSourceCreateWithData(
            data: CFDataRef,
            options: CFDictionaryRef,
        ) -> CGImageSourceRef;
        fn CGImageSourceGetCount(isrc: CGImageSourceRef) -> usize;
        fn CGImageSourceCopyPropertiesAtIndex(
            isrc: CGImageSourceRef,
            index: usize,
            options: CFDictionaryRef,
        ) -> CFDictionaryRef;
        fn CGImageSourceCreateImageAtIndex(
            isrc: CGImageSourceRef,
            index: usize,
            options: CFDictionaryRef,
        ) -> CGImageRef;
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGImageGetWidth(image: CGImageRef) -> usize;
        fn CGImageGetHeight(image: CGImageRef) -> usize;
        fn CGColorSpaceCreateDeviceRGB() -> CGColorSpaceRef;
        fn CGBitmapContextCreate(
            data: *mut c_void,
            width: usize,
            height: usize,
            bits_per_component: usize,
            bytes_per_row: usize,
            space: CGColorSpaceRef,
            bitmap_info: u32,
        ) -> CGContextRef;
        fn CGContextDrawImage(c: CGContextRef, rect: CGRect, image: CGImageRef);
    }

    struct CfGuard(CFTypeRef);

    impl Drop for CfGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `CfGuard` yalnız Create/Copy kurallarıyla sahip olunan CF/CG tanıtıcılarını tutar.
                unsafe { CFRelease(self.0) };
            }
        }
    }

    fn dict_u32(dict: CFDictionaryRef, key: CFStringRef) -> Option<u32> {
        // SAFETY: `dict` canlı bir CFDictionaryRef, `key` ImageIO'nun statik CFStringRef anahtarıdır.
        let value = unsafe { CFDictionaryGetValue(dict, key.cast()) };
        if value.is_null() {
            return None;
        }
        // SAFETY: `value` boş olmayan geçerli bir CFTypeRef'tir.
        if unsafe { CFGetTypeID(value) != CFNumberGetTypeID() } {
            return None;
        }
        let mut out: i64 = 0;
        // SAFETY: `value` doğrulanmış bir CFNumberRef'tir ve `out` 64-bit işaretli tam sayıdır.
        let ok = unsafe {
            CFNumberGetValue(
                value as CFNumberRef,
                kCFNumberSInt64Type,
                (&mut out as *mut i64).cast(),
            )
        };
        if !ok || out <= 0 {
            return None;
        }
        u32::try_from(out).ok()
    }

    /// Yetenek-göreli açılmış HEIC/HEIF dosyasını dosya sistemine yol vermeden bellekten çözer.
    pub(super) fn decode_heif(
        root: &SelectedRoot,
        file: &SelectedFile,
    ) -> io::Result<image::DynamicImage> {
        let opened = root.open_file(file)?;
        let capacity = usize::try_from(file.identity.size.min(MAX_INPUT_BYTES)).unwrap_or(0);
        let mut bytes = Vec::with_capacity(capacity);
        opened.take(MAX_INPUT_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_INPUT_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "görüntü dosyası {} MiB sınırını aşıyor, taranmadı",
                    MAX_INPUT_BYTES / MIB
                ),
            ));
        }
        decode_heif_bytes(&bytes)
    }

    fn decode_heif_bytes(bytes: &[u8]) -> io::Result<image::DynamicImage> {
        if bytes.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, CORRUPT));
        }
        let Ok(len) = CFIndex::try_from(bytes.len()) else {
            return Err(io::Error::new(io::ErrorKind::InvalidData, CORRUPT));
        };
        // SAFETY: `bytes` geçerli dilimdir; `CFDataCreate` kendi kopyasını oluşturur.
        let cf_data = unsafe { CFDataCreate(kCFAllocatorDefault, bytes.as_ptr(), len) };
        if cf_data.is_null() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, CORRUPT));
        }
        let _data_guard = CfGuard(cf_data.cast());

        // SAFETY: `cf_data` geçerli CFDataRef'tir; dosya yolu hiç verilmez (salt okunur bellek).
        let source = unsafe { CGImageSourceCreateWithData(cf_data, ptr::null()) };
        if source.is_null() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, CORRUPT));
        }
        let _source_guard = CfGuard(source);

        // SAFETY: `source` geçerli CGImageSourceRef'tir.
        if unsafe { CGImageSourceGetCount(source) } == 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, CORRUPT));
        }

        // SAFETY: `source` geçerlidir; indeks 0 yukarıda doğrulandı.
        let props = unsafe { CGImageSourceCopyPropertiesAtIndex(source, 0, ptr::null()) };
        if props.is_null() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, CORRUPT));
        }
        let _props_guard = CfGuard(props.cast());

        // SAFETY: ImageIO çerçevesinin statik anahtar sabitleri.
        let (width_key, height_key) =
            unsafe { (kCGImagePropertyPixelWidth, kCGImagePropertyPixelHeight) };
        let header_w = dict_u32(props, width_key)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, CORRUPT))?;
        let header_h = dict_u32(props, height_key)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, CORRUPT))?;
        check_dimensions(header_w, header_h)?;

        // SAFETY: boyut ve bellek sınırları piksel çözümlemesinden önce denetlendi.
        let cg_image = unsafe { CGImageSourceCreateImageAtIndex(source, 0, ptr::null()) };
        if cg_image.is_null() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, CORRUPT));
        }
        let _image_guard = CfGuard(cg_image);

        // SAFETY: `cg_image` geçerli CGImageRef'tir.
        let actual_w = u32::try_from(unsafe { CGImageGetWidth(cg_image) })
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, CORRUPT))?;
        let actual_h = u32::try_from(unsafe { CGImageGetHeight(cg_image) })
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, CORRUPT))?;
        check_dimensions(actual_w, actual_h)?;

        let row_bytes = (actual_w as usize)
            .checked_mul(4)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, CORRUPT))?;
        let total_bytes = row_bytes
            .checked_mul(actual_h as usize)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, CORRUPT))?;
        let mut pixels = vec![255u8; total_bytes];

        // SAFETY: standart RGB renk uzayı oluşturur.
        let color_space = unsafe { CGColorSpaceCreateDeviceRGB() };
        if color_space.is_null() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, CORRUPT));
        }
        let _space_guard = CfGuard(color_space);

        // SAFETY: `pixels` arabelleği `actual_h * row_bytes` uzunluğundadır ve `ctx` düşene kadar yaşar.
        let ctx = unsafe {
            CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                actual_w as usize,
                actual_h as usize,
                8,
                row_bytes,
                color_space,
                BITMAP_INFO_RGBX,
            )
        };
        if ctx.is_null() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, CORRUPT));
        }
        let ctx_guard = CfGuard(ctx);

        let rect = CGRect {
            origin: CGPoint { x: 0.0, y: 0.0 },
            size: CGSize {
                width: f64::from(actual_w),
                height: f64::from(actual_h),
            },
        };
        // SAFETY: `ctx` ve `cg_image` geçerlidir; çizim `pixels` sınırları içinde kalır.
        unsafe { CGContextDrawImage(ctx, rect, cg_image) };
        drop(ctx_guard);

        for chunk in pixels.as_chunks_mut::<4>().0 {
            chunk[3] = 255;
        }
        let rgba = image::RgbaImage::from_raw(actual_w, actual_h, pixels)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, CORRUPT))?;
        Ok(image::DynamicImage::ImageRgba8(rgba))
    }
}
