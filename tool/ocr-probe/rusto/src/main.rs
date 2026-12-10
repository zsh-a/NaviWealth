use rusto_core::{InitializeConfig, OcrRunOptions, RustO, TextResult};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    time::Instant,
};

type ProbeResult<T> = Result<T, Box<dyn std::error::Error>>;

#[derive(Deserialize)]
struct ModelYaml {
    #[serde(rename = "PostProcess")]
    post_process: PostProcess,
}

#[derive(Deserialize)]
struct PostProcess {
    character_dict: Vec<String>,
}

fn milliseconds(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

fn emit(value: Value) -> ProbeResult<()> {
    let mut stdout = io::stdout().lock();
    serde_json::to_writer(&mut stdout, &value)?;
    stdout.write_all(b"\n")?;
    stdout.flush()?;
    Ok(())
}

fn initialize(models: &Path) -> ProbeResult<RustO> {
    let det = models.join("det/inference.onnx");
    let rec = models.join("rec/inference.onnx");
    // Prevent RustO's filename resolver from selecting alternate model formats.
    if !det.is_file() || !rec.is_file() {
        return Err("the pinned detection and recognition ONNX files are required".into());
    }
    let model_yaml: ModelYaml =
        serde_yaml::from_reader(fs::File::open(models.join("rec/inference.yml"))?)?;
    let chars = model_yaml.post_process.character_dict;
    if chars.len() != 6904
        || chars
            .iter()
            .any(|c| c.is_empty() || c.contains(['\r', '\n']))
    {
        return Err("expected the 6904-entry PP-OCRv6 Tiny dictionary".into());
    }
    // RustO's CTC decoder prepends blank and appends space itself. Read exactly
    // the model's list, in order, rather than using a downloaded preset.
    let mut dict = tempfile::NamedTempFile::new()?;
    for token in chars {
        writeln!(dict, "{token}")?;
    }
    dict.flush()?;
    let mut config = InitializeConfig::ppv6(det, rec, dict.path().to_path_buf());
    config.det.limit_side_len = 736;
    config.det.limit_type = "min".into();
    config.det.mean = [0.485, 0.456, 0.406];
    config.det.std = [0.229, 0.224, 0.225];
    config.det.thresh = 0.3;
    config.det.box_thresh = 0.6;
    config.det.max_candidates = 160;
    config.det.unclip_ratio = 1.5;
    config.det.use_dilation = false;
    config.det.score_mode = "fast".into();
    config.det.engine_cfg.intra_op_num_threads = 2;
    config.rec.engine_cfg.intra_op_num_threads = 2;
    config.rec.rec_batch_num = 1;
    config.rec.rec_workers = Some(1);
    config.rec.max_rec_workers = 1;
    config.global.text_score = 0.0;
    config.global.max_side_len = 4000.0;
    let engine = RustO::initialize(config)?;
    Ok(engine)
}

// Same first-corner ordering as the Kotlin PaddleOCR SDK's BoxSorter.
// Do not use RustO's higher-level line clustering: it changes the raw box
// boundaries, whereas the receipt gate expects original recognized regions.
fn sort_in_reading_order(boxes: &mut [TextResult]) {
    boxes.sort_by(|a, b| {
        a.box_points[0]
            .1
            .total_cmp(&b.box_points[0].1)
            .then(a.box_points[0].0.total_cmp(&b.box_points[0].0))
    });
    for i in 1..boxes.len() {
        let mut j = i;
        while j > 0 {
            let (x1, y1) = boxes[j - 1].box_points[0];
            let (x2, y2) = boxes[j].box_points[0];
            if (y2 - y1).abs() < 10.0 && x2 < x1 {
                boxes.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
    }
}

fn fixtures(directory: &Path) -> ProbeResult<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.is_file()
            && path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
                s.eq_ignore_ascii_case("png")
                    || s.eq_ignore_ascii_case("jpg")
                    || s.eq_ignore_ascii_case("jpeg")
            })
        {
            files.push(path);
        }
    }
    files.sort();
    if files.is_empty() {
        return Err("no PNG/JPEG input fixtures".into());
    }
    Ok(files)
}

fn run() -> ProbeResult<bool> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [models, fixture_dir, repeats] = args.as_slice() else {
        return Err("usage: ocr-probe-rusto <models-dir> <fixtures-dir> <repeats>".into());
    };
    let repeats: usize = repeats.to_str().ok_or("invalid repeats")?.parse()?;
    if repeats == 0 {
        return Err("repeats must be positive".into());
    }
    let files = fixtures(Path::new(fixture_dir))?;
    let start = Instant::now();
    let mut engine = match initialize(Path::new(models)) {
        Ok(engine) => engine,
        Err(error) => {
            emit(json!({"kind":"init", "ms":milliseconds(start), "error":error.to_string()}))?;
            return Ok(false);
        }
    };
    emit(json!({"kind":"init", "ms":milliseconds(start)}))?;
    let options = OcrRunOptions::default();
    let mut all_ok = true;
    for run in 0..repeats {
        for file in &files {
            let start = Instant::now();
            let name = file
                .file_name()
                .ok_or("missing file name")?
                .to_string_lossy();
            match engine.run_with_options(file, &options) {
                Ok(output) => {
                    let mut lines = output.to_text_results();
                    sort_in_reading_order(&mut lines);
                    let lines: Vec<_> = lines
                        .into_iter()
                        .map(|line| json!({"text":line.text, "confidence":line.score}))
                        .collect();
                    emit(
                        json!({"kind":"ocr", "file":name, "run":run, "ms":milliseconds(start), "lines":lines}),
                    )?;
                }
                Err(error) => {
                    all_ok = false;
                    emit(
                        json!({"kind":"ocr", "file":name, "run":run, "ms":milliseconds(start), "lines":[], "error":error.to_string()}),
                    )?;
                }
            }
        }
    }
    Ok(all_ok)
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
