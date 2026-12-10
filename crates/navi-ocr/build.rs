use serde::Deserialize;
use std::{env, fs, path::PathBuf};

#[derive(Deserialize)]
struct ModelYaml {
    #[serde(rename = "PostProcess")]
    post_process: PostProcess,
}

#[derive(Deserialize)]
struct PostProcess {
    character_dict: Vec<String>,
}

fn main() {
    let path = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("manifest directory"))
        .join("../../third_party/paddleocr-android/src/main/assets/models/rec/inference.yml");
    println!("cargo:rerun-if-changed={}", path.display());
    let yaml: ModelYaml = serde_yaml::from_reader(fs::File::open(path).expect("model YAML"))
        .expect("PP-OCRv6 Tiny YAML character dictionary");
    let chars = yaml.post_process.character_dict;
    // RustO's decoder adds its own blank and space; the model supplies 6904
    // ordered characters. Fail a build if the pinned model contract changes.
    assert_eq!(chars.len(), 6904, "PP-OCRv6 Tiny dictionary size");
    assert!(
        chars
            .iter()
            .all(|c| !c.is_empty() && !c.contains(['\r', '\n']))
    );
    assert_ne!(chars.last().map(String::as_str), Some(" "));
    let dictionary = chars.join("\n") + "\n";
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("build output directory"));
    fs::write(out.join("dict.txt"), dictionary).expect("write OCR dictionary");
}
