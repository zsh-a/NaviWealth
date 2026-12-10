//! Adapter to the production receipt confidence/shape gate, not a second policy.
use navi_ocr::{Line, candidate_from_lines};
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Deserialize)]
struct InputLine {
    text: String,
    confidence: Option<f32>,
}

#[derive(Deserialize)]
struct Request {
    id: usize,
    lines: Vec<InputLine>,
}

#[derive(Serialize)]
struct Response {
    id: usize,
    text: Option<String>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let requests: Vec<Request> = serde_json::from_reader(io::stdin().lock())?;
    let responses: Vec<_> = requests
        .into_iter()
        .map(|request| {
            let lines: Vec<_> = request
                .lines
                .into_iter()
                .map(|line| Line {
                    text: line.text,
                    confidence: line.confidence.unwrap_or(f32::NAN),
                })
                .collect();
            Response {
                id: request.id,
                text: candidate_from_lines(&lines),
            }
        })
        .collect();
    serde_json::to_writer(io::stdout().lock(), &responses)?;
    Ok(())
}
