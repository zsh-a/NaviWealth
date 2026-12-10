# PaddleOCR Android SDK and shared model provenance

The source in `src/main/java` and the manifest are from Apache-2.0 licensed
PaddleOCR `v3.7.0` (`b03f46425e8ff4442b268ce449e3eef758146cd4`), directory
`deploy/ppocr-android/ppocr-sdk`.

- [Upstream source](https://github.com/PaddlePaddle/PaddleOCR/tree/v3.7.0/deploy/ppocr-android/ppocr-sdk)
- [Android deployment documentation](https://www.paddleocr.ai/latest/en/version3.x/inference_deployment/cross_platform/android_deployment.html)
- [Tiny detection model, revision 2ba1506](https://huggingface.co/PaddlePaddle/PP-OCRv6_tiny_det_onnx/tree/2ba1506c0380b8f0b03dd142459aac66d4421f6c)
- [Tiny recognition model and dictionary, revision 2612ab3](https://huggingface.co/PaddlePaddle/PP-OCRv6_tiny_rec_onnx/tree/2612ab37152ae0a677521bae4e1e3d4fb4cf7c30)

The models use Apache-2.0 and are embedded by the production Rust `navi-ocr`
crate. The former Kotlin SDK is retained only for the isolated
`tool/ocr-probe/android-baseline` comparison; it is not a production app
dependency. This baseline Gradle module pins ONNX Runtime Android
1.21.1 (MIT), OpenCV 4.12.0 (Apache-2.0) and coroutines 1.9.0 (Apache-2.0).
It uses the primary OpenCV Maven artifact rather than the demo's legacy third-party
packaging. No payment-specific capture or compatibility code is sourced from
other projects. Production inference is only invoked for an image explicitly
shared by the owner, with no remote OCR API or runtime model downloads; the
isolated baseline uses synthetic fixtures.
