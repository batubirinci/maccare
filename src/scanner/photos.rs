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

#[derive(Clone, Debug)]
pub struct ImageResult {
    pub file: SelectedFile,
    pub dimensions: Option<(u32, u32)>,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct PhotoResult {
    pub root: SelectedRoot,
    pub images: Vec<ImageResult>,
    pub selected: Vec<bool>,
    pub issues: Vec<String>,
    pub inspected: usize,
    pub cancelled: bool,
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
    for file in walked
        .files
        .into_iter()
        .filter(|file| supported(&file.relative_path))
    {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        inspected += 1;
        if inspected.is_multiple_of(64) {
            progress(inspected);
        }
        match decode_image(&root, &file) {
            Ok(dimensions) => images.push(ImageResult {
                file,
                dimensions: Some(dimensions),
                error: None,
            }),
            Err(error) => images.push(ImageResult {
                file,
                dimensions: None,
                error: Some(error.to_string()),
            }),
        }
    }
    let was_cancelled = cancelled.load(Ordering::Relaxed);
    if was_cancelled {
        images.clear();
    }
    let selected = vec![false; images.len()];
    PhotoResult {
        root,
        images,
        selected,
        issues: walked.issues,
        inspected,
        cancelled: was_cancelled,
    }
}

fn supported(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        matches!(
            extension
                .to_str()
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str(),
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tif" | "tiff"
        )
    })
}

fn decode_image(root: &SelectedRoot, file: &SelectedFile) -> io::Result<(u32, u32)> {
    if file.identity.size > MAX_INPUT_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "image input exceeds 128 MiB",
        ));
    }
    let header = root.open_file(file)?;
    let mut header_reader = ImageReader::new(BufReader::new(header))
        .with_guessed_format()
        .map_err(io::Error::other)?;
    header_reader.limits(image_limits());
    let dimensions = header_reader.into_dimensions().map_err(io::Error::other)?;
    if dimensions.0 > MAX_IMAGE_WIDTH || dimensions.1 > MAX_IMAGE_HEIGHT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "image width or height exceeds limit",
        ));
    }
    if u64::from(dimensions.0) * u64::from(dimensions.1) * 4 > MAX_ALLOC_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "image pixel count exceeds 256 MiB decoded limit",
        ));
    }
    let opened = root.open_file(file)?;
    let mut reader = ImageReader::new(BufReader::new(opened))
        .with_guessed_format()
        .map_err(io::Error::other)?;
    reader.limits(image_limits());
    let decoded = reader.decode().map_err(io::Error::other)?;
    if (decoded.width(), decoded.height()) != dimensions {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "image dimensions changed during decode",
        ));
    }
    Ok(dimensions)
}

fn image_limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_WIDTH);
    limits.max_image_height = Some(MAX_IMAGE_HEIGHT);
    limits.max_alloc = Some(MAX_ALLOC_BYTES);
    limits
}
