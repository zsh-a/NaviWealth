# PP-OCRv6 Tiny models

The Apache-2.0 licensed PaddlePaddle models and recognition dictionary are
embedded by the production Rust [`navi-ocr`](../../crates/navi-ocr/) crate.
The files are unchanged from the evaluated model snapshot. They are the only
retained OCR assets; the former Kotlin SDK and comparison harness have retired.

- `det/inference.onnx`: [Tiny detection model, revision 2ba1506](https://huggingface.co/PaddlePaddle/PP-OCRv6_tiny_det_onnx/tree/2ba1506c0380b8f0b03dd142459aac66d4421f6c)
- `rec/inference.onnx` and `rec/inference.yml`: [Tiny recognition model and dictionary, revision 2612ab3](https://huggingface.co/PaddlePaddle/PP-OCRv6_tiny_rec_onnx/tree/2612ab37152ae0a677521bae4e1e3d4fb4cf7c30)

See [LICENSE](LICENSE) for the model license and
[OCR prototype results](../../crates/navi-ocr/RESULTS.md) for the historical
engine comparison. Production OCR runs only on an image explicitly shared by
the owner, with no remote OCR API or runtime model download.
