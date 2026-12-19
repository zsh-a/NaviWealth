# Local receipt OCR

Sharing one image can produce a payment candidate without a model request. The [incoming-share handler](../../apps/nsh-client/src/platform/incoming.rs) bounds decoding and invokes [the recognizer](src/) on a worker. The [model snapshot](../../third_party/ppocr-v6-tiny/VENDORED.md) ships with the app.

Only complete, high-confidence receipt text goes to the signed parser. Incomplete or conflicting input stays in the unsent composer. Even a parsed image requires [payment review](../../docs/architecture/android/capture.md); recognition does not authorize a ledger write. The candidate includes separate checks for amount, payment time and transaction reference. These indicate what to compare against the shared image, not calibrated probabilities.

## Check a change

Run `cargo test --locked` here. Check the Android share path with positive receipts, unrelated images, ambiguous amounts and cropped references. Confirm that inputs remain local and a rejected candidate keeps the original image.

The [12-image comparison](https://github.com/zsh-a/NaviWealth/blob/e854b11693c91d9f5721ee73ce80c66d5ab1acbd/crates/navi-ocr/RESULTS.md) found two incorrect accepts even though the Linux and Android candidate and parser results agreed. Agreement between builds does not establish accuracy. Measure coverage and latency separately on the [owner's phone](../../docs/acceptance.md#4-recognition-and-model-quality).
