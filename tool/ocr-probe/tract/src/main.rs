use pure_onnx_ocr::{DetLimitType, OcrEngineBuilder, OcrResult};
use serde_json::json;
use std::{env, error::Error, fs, path::PathBuf, time::Instant};

/// Match the Android host's `PaddleOCRConfig`; the model-specific detection
/// YAML is not needed because these are explicit pipeline settings.
const DET_CONFIG: &str = "PostProcess:\n  max_candidates: 160\n";

fn elapsed_ms(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1000.0
}

/// The current Android OCR host sorts the quadrilateral's first corner by
/// y/x, then bubbles left-to-right inside a 10px row band. Tract returns
/// detector contour order, so apply the same adapter before receipt review.
fn sort_in_reading_order(results: &mut [OcrResult]) {
    fn top_left(result: &OcrResult) -> (f64, f64) {
        // OcrResult's detector supplies a closed four-corner ring, starting at tl.
        let point = result.bounding_box.exterior().0[0];
        (point.y, point.x)
    }

    results.sort_by(|a, b| {
        let (ay, ax) = top_left(a);
        let (by, bx) = top_left(b);
        ay.total_cmp(&by).then_with(|| ax.total_cmp(&bx))
    });
    for i in 1..results.len() {
        let mut j = i;
        while j > 0 {
            let (prev_y, prev_x) = top_left(&results[j - 1]);
            let (next_y, next_x) = top_left(&results[j]);
            if (next_y - prev_y).abs() < 10.0 && next_x < prev_x {
                results.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() != 3 {
        return Err("usage: ocr-probe-tract <models-dir> <fixtures-dir> <repeats>".into());
    }
    let model_dir = PathBuf::from(&args[0]);
    let fixture_dir = PathBuf::from(&args[1]);
    let repeats: usize = args[2].to_str().ok_or("invalid repeats")?.parse()?;
    if repeats == 0 {
        return Err("repeats must be positive".into());
    }
    let mut fixtures: Vec<_> = fs::read_dir(fixture_dir)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()?;
    fixtures.retain(|path| {
        path.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"))
    });
    fixtures.sort();
    if fixtures.is_empty() {
        return Err("no fixture images found".into());
    }

    let started = Instant::now();
    let engine = OcrEngineBuilder::new()
        .det_model_path(model_dir.join("det/inference.onnx"))
        .det_config_yaml(DET_CONFIG)
        .det_postprocess_from_model_config(true)
        .det_limit_side_len(736)
        .det_limit_type(DetLimitType::Min)
        .det_max_side_limit(4000)
        .det_threshold(0.3)
        .det_box_threshold(0.6)
        .det_unclip_ratio(1.5)
        .rec_model_dir(model_dir.join("rec"))
        .rec_batch_size(1)
        .rec_use_space_char(true)
        .inference_threads(2)
        .build()?;
    println!("{}", json!({"kind": "init", "ms": elapsed_ms(started)}));

    for run in 0..repeats {
        for path in &fixtures {
            let file = path
                .file_name()
                .ok_or("missing file name")?
                .to_string_lossy();
            let started = Instant::now();
            let result = engine.run_from_path(path).map(|mut results| {
                sort_in_reading_order(&mut results);
                results
            });
            let ms = elapsed_ms(started);
            let record = match result {
                Ok(results) => {
                    let lines: Vec<_> = results
                        .iter()
                        .map(|line| json!({"text": line.text, "confidence": line.confidence}))
                        .collect();
                    json!({"kind": "ocr", "file": file, "run": run, "ms": ms, "lines": lines})
                }
                Err(error) => {
                    json!({"kind": "ocr", "file": file, "run": run, "ms": ms, "lines": [], "error": error.to_string()})
                }
            };
            println!("{record}");
        }
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("ocr-probe-tract: {error}");
        std::process::exit(1);
    }
}
