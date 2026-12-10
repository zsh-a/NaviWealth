//! Runs the bounded production engine, including cold initialization per image.
use serde_json::json;
use std::{env, fs, io, path::PathBuf, process::ExitCode, time::Instant};

fn run() -> Result<bool, Box<dyn std::error::Error>> {
    let files: Vec<_> = env::args_os().skip(1).map(PathBuf::from).collect();
    if files.is_empty() {
        return Err("usage: ocr-probe-production <fixture>...".into());
    }
    let scratch = tempfile::tempdir()?;
    let mut all_ok = true;
    for file in files {
        let bytes = fs::read(&file)?;
        let name = file
            .file_name()
            .ok_or("missing fixture name")?
            .to_string_lossy();
        let start = Instant::now();
        let output = navi_ocr::recognize_lines(&bytes, scratch.path());
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        let mut record = json!({"kind":"ocr", "file":name, "run":0, "ms":ms, "lines":[]});
        match output {
            Ok(lines) => {
                record["lines"] = json!(
                    lines
                        .into_iter()
                        .map(|line| { json!({"text":line.text, "confidence":line.confidence}) })
                        .collect::<Vec<_>>()
                );
            }
            Err(error) => {
                all_ok = false;
                record["error"] = json!(error.to_string());
            }
        }
        serde_json::to_writer(io::stdout().lock(), &record)?;
        println!();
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
