# Third-Party Sources

[market-data-rs](market-data-rs/README.md) is the vendored market-data SDK.
Its [revision and update rules](market-data-rs/VENDORED.md) describe how to
refresh the snapshot.

[nsh-engine](nsh-engine/VENDORED.md) is the pinned NSH 0.9.0 engine with an
opt-in native module source resolver for independently installed pages.

[ppocr-v6-tiny](ppocr-v6-tiny/VENDORED.md) contains the pinned ONNX models
and recognition dictionary embedded by [`navi-ocr`](../crates/navi-ocr/).

AI recognition and the general assistant use pi-rust through
[`navi-assistant`](../crates/navi-assistant/Cargo.toml). Cargo pins the upstream
revision and resolves it through the committed lockfiles; there is no runtime
submodule to initialize or update.
