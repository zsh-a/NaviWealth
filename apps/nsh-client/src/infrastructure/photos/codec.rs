//! Decode untrusted picks once, correct EXIF orientation, bound decoded memory,
//! resize, and encode clean images without source metadata.

use std::io::Cursor;

use image::{
    DynamicImage, ImageDecoder, ImageEncoder, ImageReader, Limits, RgbImage,
    codecs::{
        jpeg::JpegEncoder,
        png::{CompressionType, FilterType as PngFilter, PngEncoder},
    },
    imageops::FilterType,
    metadata::Orientation,
};
use thiserror::Error;

pub const KEEP_EDGE: u32 = 1280;
/// Capture also reads labels and screenshots, whose small text needs more pixels.
pub const CAPTURE_EDGE: u32 = 4096;
pub const CAPTURE_PIXELS: u32 = 4 * 1024 * 1024;
pub const MAX_INPUT_BYTES: usize = 48 * 1024 * 1024;
pub const MAX_PHOTO_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PhotoError {
    #[error("The photo size is outside the allowed range")]
    Size,
    #[error("The photo cannot be decoded safely")]
    Decode,
    #[error("The photo cannot be encoded")]
    Encode,
}

/// A dense photograph benefits from resampling; small strokes, barcodes and
/// long screen captures need pixels. Never classify a low-colour graphic as
/// a photograph just because its source happened to be JPEG.
fn photographic(rgb: &RgbImage) -> bool {
    let (w, h) = rgb.dimensions();
    if w.max(h) * 9 > w.min(h) * 16 || w.min(h) < 320 {
        return false;
    }
    let mut flat = 0;
    let mut edges = 0;
    let mut samples = 0;
    for y in (0..h).step_by(13) {
        for x in (1..w).step_by(13) {
            let a = rgb.get_pixel(x, y).0;
            let b = rgb.get_pixel(x - 1, y).0;
            let contrast = a
                .into_iter()
                .zip(b)
                .map(|(a, b)| a.abs_diff(b))
                .max()
                .unwrap();
            flat += usize::from(contrast < 3);
            edges += usize::from(contrast > 75);
            samples += 1;
        }
    }
    flat * 100 < samples * 55 && edges * 100 < samples * 3
}

pub fn compact(bytes: &[u8]) -> Result<Vec<u8>, PhotoError> {
    let image = decode(bytes)?;
    let bytes = encode(&fit(&image, KEEP_EDGE), 82)?;
    if bytes.len() > MAX_PHOTO_BYTES {
        return Err(PhotoError::Size);
    }
    Ok(bytes)
}

/// Optimize existing photographs only once. Text, already-sized pictures
/// and savings below 10% are deliberately left alone.
pub(crate) fn reduced(bytes: &[u8], preview: bool) -> Option<Vec<u8>> {
    let image = decode(bytes).ok()?;
    reduce(&image, bytes.len(), preview)
}

/// Decode once, skipping disabled or already cached variants.
pub(crate) fn savings(bytes: &[u8], needed: [bool; 2]) -> Result<[Option<u64>; 2], PhotoError> {
    let image = decode(bytes)?;
    Ok(std::array::from_fn(|i| {
        needed[i].then(|| {
            reduce(&image, bytes.len(), i == 1).map_or(0, |out| (bytes.len() - out.len()) as u64)
        })
    }))
}

fn reduce(image: &DynamicImage, len: usize, preview: bool) -> Option<Vec<u8>> {
    if !preview
        && (image.width().max(image.height()) <= KEEP_EDGE || !photographic(&image.to_rgb8()))
    {
        return None;
    }
    let (edge, quality) = if preview { (480, 76) } else { (KEEP_EDGE, 82) };
    let encoded = encode(&fit(image, edge), quality).ok()?;
    (encoded.len() * 10 < len * 9).then_some(encoded)
}

pub fn capture(bytes: &[u8], detailed: bool) -> Result<Vec<u8>, PhotoError> {
    let image = decode(bytes)?;
    let scale = (CAPTURE_EDGE as f64 / image.width().max(image.height()) as f64)
        .min((CAPTURE_PIXELS as f64 / (image.width() as f64 * image.height() as f64)).sqrt())
        .min(1.0);
    let mut image = if scale < 1.0 {
        image.resize(
            ((image.width() as f64 * scale).floor() as u32).max(1),
            ((image.height() as f64 * scale).floor() as u32).max(1),
            FilterType::Lanczos3,
        )
    } else {
        image
    };
    loop {
        let rgb = image.to_rgb8();
        if !detailed && photographic(&rgb) {
            let jpeg = encode(&fit(&image, KEEP_EDGE), 82)?;
            if jpeg.len() <= MAX_PHOTO_BYTES {
                return Ok(jpeg);
            }
        }
        let mut png = encode_png(&rgb, CompressionType::Default)?;
        if png.len() > MAX_PHOTO_BYTES {
            // PNG filters and compression levels can rank differently on
            // some images. Keep the previous lossless option before JPEG.
            png = encode_png(&rgb, CompressionType::Fast)?;
        }
        if png.len() <= MAX_PHOTO_BYTES {
            return Ok(png);
        }
        let jpeg = encode(&image, 95)?;
        if jpeg.len() <= MAX_PHOTO_BYTES {
            return Ok(jpeg);
        }
        if image.width().max(image.height()) <= 960 {
            return Err(PhotoError::Size);
        }
        image = image.resize(
            (image.width() * 4 / 5).max(1),
            (image.height() * 4 / 5).max(1),
            FilterType::Lanczos3,
        );
    }
}

/// Pixels for a native display resource. The persisted original is not
/// re-encoded or modified. Each requested display tier has both an edge and
/// a pixel budget, so a text-bearing attachment cannot allocate a giant
/// bitmap when it is only shown as a thumbnail.
pub fn display_pixels(
    bytes: &[u8],
    edge: u32,
    max_pixels: u32,
) -> Result<image::RgbaImage, PhotoError> {
    if edge == 0 || max_pixels == 0 {
        return Err(PhotoError::Size);
    }
    let image = decode(bytes)?;
    let scale = (edge as f64 / image.width().max(image.height()) as f64)
        .min((max_pixels as f64 / (image.width() as f64 * image.height() as f64)).sqrt())
        .min(1.0);
    let image = if scale < 1.0 {
        image.resize(
            ((image.width() as f64 * scale).floor() as u32).max(1),
            ((image.height() as f64 * scale).floor() as u32).max(1),
            FilterType::Triangle,
        )
    } else {
        image
    };
    Ok(image.into_rgba8())
}

fn encode_png(image: &RgbImage, compression: CompressionType) -> Result<Vec<u8>, PhotoError> {
    let mut bytes = Vec::new();
    PngEncoder::new_with_quality(&mut bytes, compression, PngFilter::Adaptive)
        .write_image(
            image,
            image.width(),
            image.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|_| PhotoError::Encode)?;
    Ok(bytes)
}

fn decode(bytes: &[u8]) -> Result<DynamicImage, PhotoError> {
    if bytes.is_empty() || bytes.len() > MAX_INPUT_BYTES {
        return Err(PhotoError::Size);
    }
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| PhotoError::Decode)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(12_000);
    limits.max_image_height = Some(12_000);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| PhotoError::Decode)?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| PhotoError::Decode)?;
    image.apply_orientation(orientation);
    Ok(image)
}

fn fit(image: &DynamicImage, edge: u32) -> DynamicImage {
    if image.width().max(image.height()) <= edge {
        image.clone()
    } else {
        image.resize(edge, edge, FilterType::Triangle)
    }
}

fn encode(image: &DynamicImage, quality: u8) -> Result<Vec<u8>, PhotoError> {
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, quality)
        .encode_image(&image.to_rgb8())
        .map_err(|_| PhotoError::Encode)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prepare_capture(bytes: &[u8]) -> Result<Vec<u8>, PhotoError> {
        capture(bytes, false)
    }

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(width, height)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }

    #[test]
    fn preparation_resizes_and_strips_metadata() {
        let upload = compact(&png(2000, 1500)).unwrap();
        assert_eq!(&upload[..2], &[0xff, 0xd8]);
        let upload_image = image::load_from_memory(&upload).unwrap();
        assert_eq!((upload_image.width(), upload_image.height()), (1280, 960));
        assert!(!upload.windows(6).any(|part| part == b"Exif\0\0"));
    }

    #[test]
    fn display_tiers_bound_pixels_and_never_upscale_or_change_the_original() {
        let bytes = png(1600, 900);
        let tile = display_pixels(&bytes, 256, 256 * 256).unwrap();
        assert_eq!(tile.dimensions(), (256, 144));
        let limited = display_pixels(&bytes, 1280, 100_000).unwrap();
        assert!(limited.width() * limited.height() <= 100_000);
        let original = display_pixels(&bytes, CAPTURE_EDGE, CAPTURE_PIXELS).unwrap();
        assert_eq!(original.dimensions(), (1600, 900));
        assert_eq!(image::load_from_memory(&bytes).unwrap().width(), 1600);
        assert!(display_pixels(&bytes, 0, 1).is_err());
    }

    #[test]
    fn capture_preserves_long_screenshot_pixels_and_small_text_strokes() {
        let screenshot = image::RgbImage::from_fn(1080, 3200, |x, y| {
            // One-pixel strokes representing fine text survive lossless encoding.
            if (x % 11 == 0 || y % 17 == 0) && y % 40 < 15 {
                image::Rgb([0, 0, 0])
            } else {
                image::Rgb([255, 255, 255])
            }
        });
        let mut input = Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(screenshot.clone())
            .write_to(&mut input, image::ImageFormat::Png)
            .unwrap();
        let upload = prepare_capture(input.get_ref()).unwrap();
        assert!(upload.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(upload.len() < input.get_ref().len());
        assert_eq!(
            image::load_from_memory(&upload).unwrap().to_rgb8(),
            screenshot
        );
        assert!(upload.len() <= MAX_PHOTO_BYTES);
    }

    #[test]
    fn receipt_strokes_and_barcode_stay_pixel_exact_in_a_smaller_png() {
        let receipt = RgbImage::from_fn(800, 2200, |x, y| {
            let barcode = (1880..2000).contains(&y) && (70..720).contains(&x) && x % 11 < 5;
            let letters = (60..740).contains(&x)
                && (120..1750).contains(&y)
                && y % 30 < 14
                && x % 13 < 9
                && (y % 11 == 0 || (x + y / 30) % 9 < 2);
            let shade = if barcode || letters {
                26
            } else {
                250 - (x / 40) as u8
            };
            image::Rgb([shade, shade, shade])
        });
        let baseline = encode_png(&receipt, CompressionType::Fast).unwrap();
        let prepared = prepare_capture(&baseline).unwrap();
        assert!(prepared.len() < baseline.len());
        assert_eq!(
            image::load_from_memory(&prepared).unwrap().to_rgb8(),
            receipt
        );
    }

    #[test]
    fn ordinary_widescreen_photos_shrink_once_unless_detail_is_requested() {
        let mut seed = 17_u32;
        let photo = RgbImage::from_fn(1600, 900, |_, _| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let grain = (seed >> 26) as u8;
            image::Rgb([grain + 90, grain + 110, grain + 125])
        });
        let input = encode_png(&photo, CompressionType::Fast).unwrap();
        let regular = capture(&input, false).unwrap();
        assert!(regular.starts_with(&[0xff, 0xd8]));
        assert_eq!(
            image::load_from_memory(&regular).unwrap().width(),
            KEEP_EDGE
        );
        assert!(reduced(&regular, false).is_none());
        let detailed = capture(&input, true).unwrap();
        assert_eq!(image::load_from_memory(&detailed).unwrap().width(), 1600);
        let optimized = reduced(&detailed, false).unwrap();
        assert!(optimized.len() * 10 < detailed.len() * 9);
    }

    #[test]
    fn capture_noise_falls_back_to_jpeg_within_the_byte_budget() {
        let mut seed = 7_u32;
        let noisy = image::RgbImage::from_fn(1000, 750, |_, _| {
            let mut rgb = [0; 3];
            for channel in &mut rgb {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                *channel = seed as u8;
            }
            image::Rgb(rgb)
        });
        let mut input = Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(noisy)
            .write_to(&mut input, image::ImageFormat::Png)
            .unwrap();
        assert!(input.get_ref().len() > MAX_PHOTO_BYTES);
        let upload = prepare_capture(input.get_ref()).unwrap();
        assert!(
            upload.starts_with(&[0xff, 0xd8]),
            "input {} output {} prefix {:?}",
            input.get_ref().len(),
            upload.len(),
            &upload[..8]
        );
        assert!(upload.len() <= MAX_PHOTO_BYTES);
        let output = image::load_from_memory(&upload).unwrap();
        assert_eq!((output.width(), output.height()), (1000, 750));
    }

    #[test]
    fn capture_bounds_dimensions_pixels_and_rejects_bad_input() {
        let upload = prepare_capture(&png(1600, 6000)).unwrap();
        let output = image::load_from_memory(&upload).unwrap();
        assert!(output.width().max(output.height()) <= CAPTURE_EDGE);
        assert!(
            u64::from(output.width()) * u64::from(output.height()) <= u64::from(CAPTURE_PIXELS)
        );
        assert!(upload.len() <= MAX_PHOTO_BYTES);
        assert_eq!(prepare_capture(b"not an image"), Err(PhotoError::Decode));
        assert_eq!(prepare_capture(&[]), Err(PhotoError::Size));
    }

    #[test]
    fn invalid_input_is_rejected() {
        assert_eq!(compact(b"not an image"), Err(PhotoError::Decode));
        assert_eq!(compact(&[]), Err(PhotoError::Size));
    }

    #[test]
    fn orientation_is_applied_before_source_metadata_is_dropped() {
        let mut original = Vec::new();
        JpegEncoder::new(&mut original)
            .encode_image(&DynamicImage::new_rgb8(8, 4))
            .unwrap();
        // APP1 with a little-endian TIFF Orientation=6 (90 degrees clockwise).
        let exif: &[u8] =
            b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
        let mut tagged = vec![0xff, 0xd8, 0xff, 0xe1];
        tagged.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        tagged.extend_from_slice(exif);
        tagged.extend_from_slice(&original[2..]);
        let upload = compact(&tagged).unwrap();
        let upright = image::load_from_memory(&upload).unwrap();
        assert_eq!((upright.width(), upright.height()), (4, 8));
        assert!(!upload.windows(6).any(|part| part == b"Exif\0\0"));
        let capture = prepare_capture(&tagged).unwrap();
        let upright = image::load_from_memory(&capture).unwrap();
        assert_eq!((upright.width(), upright.height()), (4, 8));
        assert!(!capture.windows(6).any(|part| part == b"Exif\0\0"));
    }
}
