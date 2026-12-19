//! Device-local OCR for explicitly shared payment receipt images.
//!
//! The caller owns consent, source validation, background scheduling and
//! business parsing. This crate does not read user data from a path or make
//! network requests.
mod engine;
mod receipt;

pub use engine::{OcrError, recognize, recognize_lines};
pub use receipt::{Candidate, candidate_from_lines};

/// One recognized text region in reading order and its OCR confidence.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    pub confidence: f32,
}
