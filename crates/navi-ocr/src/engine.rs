use image::{DynamicImage, ImageDecoder, ImageReader, Limits};
use rusto_core::{
    CtcDecoder, DetConfig, EngineSession, Mat, Point2f, RecConfig, TextDetector, TextRecognizer,
    geometry::{
        OpRecord, get_rotate_crop_image, map_boxes_to_original, resize_image_within_bounds,
    },
};
use std::{collections::BTreeMap, fs, io::Cursor, path::Path, sync::Mutex};

use crate::{Line, candidate_from_lines};

const DET_MODEL: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../third_party/paddleocr-android/src/main/assets/models/det/inference.onnx"
));
const REC_MODEL: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../third_party/paddleocr-android/src/main/assets/models/rec/inference.onnx"
));
const DICTIONARY: &str = include_str!(concat!(env!("OUT_DIR"), "/dict.txt"));
const MAX_INPUT_BYTES: usize = 25 * 1024 * 1024;
const MAX_PIXELS: u64 = 4_194_304;
const MAX_EDGE: u32 = 4096;
const MAX_SOURCE_EDGE: u32 = 12_000;
const MAX_DECODE_BYTES: u64 = 64 * 1024 * 1024;
const DET_LIMIT: i32 = 736;
const DET_MAX_EDGE: u32 = 4000;
const REC_HEIGHT: u64 = 48;
const REC_MAX_WIDTH: u64 = 3200;
const THREADS: i32 = 2;
const MAX_REGIONS: usize = 32;

// A single recognizer at a time across all background share tasks; this also
// bounds simultaneous decoder/model allocations.
static OCR_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, thiserror::Error)]
pub enum OcrError {
    #[error("image or text region exceeds the local OCR bounds")]
    Size,
    #[error("image could not be decoded for local OCR")]
    Decode,
    #[error("OCR model scratch storage is unavailable")]
    Scratch(#[from] std::io::Error),
    #[error("OCR engine is unavailable: {0}")]
    Engine(String),
    #[error("OCR engine returned invalid text regions")]
    Output,
    #[error("OCR inference interrupted")]
    Interrupted,
}

/// Local OCR of one already-validated image byte buffer. Call off the UI
/// thread. `scratch` is the caller's private, existing share directory; only
/// the public embedded weights are materialized temporarily. Oversized or
/// unsupported images and invalid OCR output are errors, not partial results.
pub fn recognize_lines(bytes: &[u8], scratch: &Path) -> Result<Vec<Line>, OcrError> {
    // Catch an unwind from the external model runtime. A panic poisons the
    // serial gate so the same process cannot retry a potentially invalid
    // inference runtime. Ordinary decoder/model errors do not poison it.
    std::panic::catch_unwind(|| {
        let _guard = OCR_LOCK.lock().map_err(|_| OcrError::Interrupted)?;
        let result = recognize_inner(bytes, scratch);
        rusto_nn::clear_tensor_buffer_pool();
        result
    })
    .unwrap_or(Err(OcrError::Interrupted))
}

/// Normalize a complete receipt candidate; anything uncertain remains an
/// ordinary image share for the caller. Does not parse or save a payment.
pub fn recognize(bytes: &[u8], scratch: &Path) -> Option<String> {
    candidate_from_lines(&recognize_lines(bytes, scratch).ok()?)
}

fn recognize_inner(bytes: &[u8], scratch: &Path) -> Result<Vec<Line>, OcrError> {
    let image = Mat::new(decode(bytes)?);
    // RustO's detector upscales the shorter side to 736 after fitting the
    // original to 4000. Retain that setting for ordinary receipts, but cap
    // the uniform scale for unusually large or elongated images.
    let (scaled, ratio_h, ratio_w) = resize_image_within_bounds(&image, 30.0, DET_MAX_EDGE as f32)
        .map_err(|e| OcrError::Engine(e.to_string()))?;
    let (limit, mode) =
        detector_limit(scaled.cols() as u32, scaled.rows() as u32).ok_or(OcrError::Size)?;

    // Same ONNX models and dictionary used by the legacy Android SDK and
    // the RustO prototype. rusto-core accepts local model files only here.
    let dir = tempfile::Builder::new()
        .prefix("ocr-models-")
        .tempdir_in(scratch)?;
    let det_path = dir.path().join("det.onnx");
    let rec_path = dir.path().join("rec.onnx");
    fs::write(&det_path, DET_MODEL)?;
    fs::write(&rec_path, REC_MODEL)?;

    // Set the pool explicitly before first use, rather than inheriting an
    // unrelated environment thread-count override.
    rusto_nn::par::set_num_threads(THREADS as usize);
    let mut det = DetConfig::ppv6(det_path);
    det.limit_side_len = limit;
    det.limit_type = mode.into();
    det.mean = [0.485, 0.456, 0.406];
    det.std = [0.229, 0.224, 0.225];
    det.thresh = 0.3;
    det.box_thresh = 0.6;
    det.max_candidates = 160;
    det.unclip_ratio = 1.5;
    det.use_dilation = false;
    det.score_mode = "fast".into();
    det.engine_cfg.intra_op_num_threads = THREADS;
    let mut detector = TextDetector::new(det).map_err(|e| OcrError::Engine(e.to_string()))?;
    let output = detector
        .run(&scaled)
        .map_err(|e| OcrError::Engine(e.to_string()))?;
    drop(detector);
    drop(scaled);
    rusto_nn::clear_tensor_buffer_pool();
    let mut boxes = output.boxes.unwrap_or_default();
    if boxes.len() > MAX_REGIONS {
        return Err(OcrError::Size);
    }
    if boxes.is_empty() {
        return Ok(Vec::new());
    }
    // This matches RustO's full pipeline for ordinary receipt dimensions.
    // Accepted shapes never trigger its optional vertical padding (aspect
    // ratio >8 or height <=30), so only the global resize needs mapping back.
    let op_record = OpRecord::from([(
        "preprocess".into(),
        BTreeMap::from([("ratio_h".into(), ratio_h), ("ratio_w".into(), ratio_w)]),
    )]);
    map_boxes_to_original(&mut boxes, &op_record, image.rows(), image.cols());
    sort_boxes(&mut boxes);

    // Use the upstream recognizer but crop/recognize only one box at a time.
    // The generic RustO pipeline retains every crop and does not cap the
    // dynamic recognizer width. Both would defeat the receipt memory budget.
    let mut rec = RecConfig::ppv6(rec_path, None);
    rec.engine_cfg.intra_op_num_threads = THREADS;
    rec.rec_batch_num = 1;
    rec.rec_workers = Some(1);
    rec.max_rec_workers = 1;
    let session =
        EngineSession::from_rec_config(&rec).map_err(|e| OcrError::Engine(e.to_string()))?;
    let mut recognizer =
        TextRecognizer::with_session(rec, session, CtcDecoder::from_string(DICTIONARY));
    let mut lines = Vec::with_capacity(boxes.len());
    for points in &boxes {
        check_crop(points)?;
        let crop =
            get_rotate_crop_image(&image, points).map_err(|e| OcrError::Engine(e.to_string()))?;
        let result = recognizer
            .run(&[crop], false)
            .map_err(|e| OcrError::Engine(e.to_string()))?;
        // A missing, bad or filtered score cannot silently disappear and
        // make the rest of the receipt appear complete.
        let ([text], [confidence]) = (result.txts.as_slice(), result.scores.as_slice()) else {
            return Err(OcrError::Output);
        };
        if !confidence.is_finite() || *confidence < 0.0 || *confidence > 1.0 {
            return Err(OcrError::Output);
        }
        lines.push(Line {
            text: text.clone(),
            confidence: *confidence,
        });
    }
    Ok(lines)
}

fn decode(bytes: &[u8]) -> Result<DynamicImage, OcrError> {
    if bytes.is_empty() || bytes.len() > MAX_INPUT_BYTES {
        return Err(OcrError::Size);
    }
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| OcrError::Decode)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SOURCE_EDGE);
    limits.max_image_height = Some(MAX_SOURCE_EDGE);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    reader.limits(limits);
    let decoder = reader.into_decoder().map_err(|_| OcrError::Decode)?;
    let (width, height) = decoder.dimensions();
    // The old BitmapFactory path selected a power-of-two sample before
    // decoding. image's portable decoders cannot all subsample directly,
    // so first bound the source allocation, then resize to the same sampled
    // dimensions. This preserves high-resolution phone screenshot handling.
    if decoder.total_bytes() > MAX_DECODE_BYTES {
        return Err(OcrError::Size);
    }
    let (sampled_width, sampled_height) =
        sampled_dimensions(width, height).ok_or(OcrError::Size)?;
    let image = DynamicImage::from_decoder(decoder).map_err(|_| OcrError::Decode)?;
    // The prototype uses RustO's imread -> RGB8; the detector and recognition
    // normalize channels in the same order as that validated implementation.
    let rgb = image.into_rgb8();
    let rgb = if (width, height) == (sampled_width, sampled_height) {
        rgb
    } else {
        image::imageops::resize(
            &rgb,
            sampled_width,
            sampled_height,
            image::imageops::FilterType::Triangle,
        )
    };
    Ok(DynamicImage::ImageRgb8(rgb))
}

fn sampled_dimensions(width: u32, height: u32) -> Option<(u32, u32)> {
    let mut sample = 1;
    while width.max(height) / sample > MAX_EDGE
        || u64::from(width / sample) * u64::from(height / sample) > MAX_PIXELS
    {
        sample *= 2;
    }
    let (w, h) = (width / sample, height / sample);
    // Exclude extreme aspect ratios; RustO's generic vertical padding
    // otherwise changes geometry and can inflate a thin strip into a large
    // image. Such shares remain ordinary unsent images.
    (w.min(h) >= 32 && u64::from(w.max(h)) <= u64::from(w.min(h)) * 8).then_some((w, h))
}

fn detector_shape_bounded(width: u32, height: u32, limit: i32, mode: &str) -> bool {
    let ratio = if mode == "min" {
        (limit as f32 / width.min(height) as f32).max(1.0)
    } else {
        (limit as f32 / width.max(height) as f32).min(1.0)
    };
    // Same rounding as RustO DetPreProcess::resize: integer scale then align
    // both dimensions to a multiple of 32.
    let aligned = |length| (((length as f32 * ratio) as i32 as f32 / 32.0).round() * 32.0) as u32;
    let (w, h) = (aligned(width), aligned(height));
    w > 0 && h > 0 && w.max(h) <= DET_MAX_EDGE && u64::from(w) * u64::from(h) <= MAX_PIXELS
}

fn detector_limit(width: u32, height: u32) -> Option<(i32, &'static str)> {
    if width.min(height) < 32 {
        return None;
    }
    if detector_shape_bounded(width, height, DET_LIMIT, "min") {
        return Some((DET_LIMIT, "min"));
    }
    let area = f64::from(width) * f64::from(height);
    let cap = (f64::from(DET_MAX_EDGE) / f64::from(width.max(height)))
        .min((MAX_PIXELS as f64 / area).sqrt());
    // The SDK caps the scale after the min-side upscaling. RustO exposes only
    // min or max constraints separately; choose the corresponding bound and
    // account for its 32px rounding before accepting the tensor shape.
    if cap >= 1.0 {
        let short = width.min(height) as i32;
        let limit = ((f64::from(short) * cap).floor() as i32).min(DET_LIMIT);
        if let Some(limit) = (short..=limit)
            .rev()
            .find(|&limit| detector_shape_bounded(width, height, limit, "min"))
        {
            return Some((limit, "min"));
        }
    }
    // The original sampled dimensions can round up over the pixel budget
    // even when the ideal scale is >=1. In that case shrink in max mode.
    let limit = (f64::from(width.max(height)) * cap.min(1.0)).floor() as i32;
    (32..=limit)
        .rev()
        .find(|&limit| detector_shape_bounded(width, height, limit, "max"))
        .map(|limit| (limit, "max"))
}

fn check_crop(points: &[Point2f; 4]) -> Result<(), OcrError> {
    if points.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
        return Err(OcrError::Output);
    }
    let distance =
        |a: usize, b: usize| (points[a].x - points[b].x).hypot(points[a].y - points[b].y);
    // Dimensions and 90-degree crop rule of get_rotate_crop_image.
    let width = distance(0, 1).max(distance(2, 3)) as u64;
    let height = distance(0, 3).max(distance(1, 2)) as u64;
    if width == 0
        || height == 0
        || width.max(height) > u64::from(MAX_EDGE)
        || width * height > MAX_PIXELS
    {
        return Err(OcrError::Size);
    }
    let (rec_w, rec_h) = if height as f32 / width as f32 >= 1.5 {
        (height, width)
    } else {
        (width, height)
    };
    if rec_w * REC_HEIGHT > rec_h * REC_MAX_WIDTH {
        return Err(OcrError::Size);
    }
    Ok(())
}

// Match PaddleX/Kotlin BoxSorter by first corner, with left-to-right bubble
// ordering inside its 10px row band. Do not group or rewrite recognized lines.
fn sort_boxes(boxes: &mut [[Point2f; 4]]) {
    boxes.sort_by(|a, b| a[0].y.total_cmp(&b[0].y).then(a[0].x.total_cmp(&b[0].x)));
    for i in 1..boxes.len() {
        let mut j = i;
        while j > 0
            && (boxes[j][0].y - boxes[j - 1][0].y).abs() < 10.0
            && boxes[j][0].x < boxes[j - 1][0].x
        {
            boxes.swap(j - 1, j);
            j -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_phone_screenshot_is_sampled_before_inference() {
        assert_eq!(sampled_dimensions(1440, 3200), Some((720, 1600)));
        assert_eq!(sampled_dimensions(1080, 2400), Some((1080, 2400)));
        assert_eq!(sampled_dimensions(1600, 5000), Some((800, 2500)));
        assert_eq!(sampled_dimensions(32, 4096), None);
        assert_eq!(sampled_dimensions(0, 0), None);

        let mut bytes = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(1440, 3200)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let decoded = decode(bytes.get_ref()).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (720, 1600));
    }

    #[test]
    fn detector_scale_stays_bounded_without_changing_the_normal_shape() {
        assert_eq!(detector_limit(736, 860), Some((736, "min")));
        assert_eq!(detector_limit(720, 1600), Some((736, "min")));
        for (width, height) in [(400, 2500), (500, 3500), (2050, 2040), (1000, 4000)] {
            let (limit, mode) = detector_limit(width, height).unwrap();
            assert!(detector_shape_bounded(width, height, limit, mode));
        }
        assert_eq!(detector_limit(1, 4000), None);
    }

    #[test]
    fn rejects_oversized_crops_before_allocating_recognition_tensors() {
        let quad = |w, h| {
            [
                Point2f::new(0.0, 0.0),
                Point2f::new(w, 0.0),
                Point2f::new(w, h),
                Point2f::new(0.0, h),
            ]
        };
        assert!(check_crop(&quad(640.0, 40.0)).is_ok());
        assert!(check_crop(&quad(40.0, 640.0)).is_ok());
        assert!(matches!(
            check_crop(&quad(3600.0, 4.0)),
            Err(OcrError::Size)
        ));
        assert!(matches!(
            check_crop(&quad(4.0, 3600.0)),
            Err(OcrError::Size)
        ));
        assert!(matches!(check_crop(&quad(0.0, 16.0)), Err(OcrError::Size)));
        assert!(matches!(
            check_crop(&quad(f32::NAN, 16.0)),
            Err(OcrError::Output)
        ));
        assert!(matches!(
            check_crop(&quad(4096.0, 4096.0)),
            Err(OcrError::Size)
        ));
    }
}
