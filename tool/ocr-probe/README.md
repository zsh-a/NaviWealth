# Rust OCR prototype comparison

Two isolated executables compare the Rust OCR engines evaluated for the
app's replacement of the Android PaddleOCR/OpenCV/ONNX Runtime SDK. Neither
executable is linked into the app. They read the same pinned PP-OCRv6 Tiny
weights and recognition YAML in
[`third_party/paddleocr-android`](../../third_party/paddleocr-android/VENDORED.md).
No model downloads occur during inference.

| Probe | Runtime | Pinned dependency |
|---|---|---|
| `rusto` | Pure Rust RustO! inference and OCR core | `rusto-core` and `rusto-nn` 0.4.1 |
| `tract` | Pure Rust Tract ONNX inference | `pure-onnx-ocr` 0.3.2 |

Both use the Android SDK's detector settings where supported (minimum side
736, maximum side 4000, threshold 0.3, box threshold 0.6, expansion 1.5,
maximum 160 candidates, two inference threads and recognition batch 1).
No optional document orientation or layout models are used. The probes use
the SDK's reading-order sort and retain the individual detected text regions.
RustO applies a separate input-size cap rather than exactly the Android
post-resize cap; this does not affect the generated fixture dimensions. The
Rust implementations use the upstream PaddleOCR BGR model configuration;
this is not a bit-for-bit port of the Android SDK's recognition preprocessing.

## Run

From the repository root, with ImageMagick, a Chinese font, Python 3, Node,
Rust and (for Android probes) the Android SDK/NDK available:

```sh
python3 tool/ocr-probe/fixtures.py
for engine in rusto tract; do
  cargo build --locked --release --manifest-path "tool/ocr-probe/$engine/Cargo.toml"
done

# Cross-compile for the release ABI using the same API level as the app.
ndk_bin="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CC_aarch64_linux_android="$ndk_bin/aarch64-linux-android26-clang"
export AR_aarch64_linux_android="$ndk_bin/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"
for engine in rusto tract; do
  cargo build --locked --release --target aarch64-linux-android \
    --manifest-path "tool/ocr-probe/$engine/Cargo.toml"
done

# bench.py builds the host receipt-oracle from navi-ocr and uses the signed parser.
python3 tool/ocr-probe/bench.py --repeats 2
python3 tool/ocr-probe/bench.py --repeats 2 --android-device emulator-5554
```

The second invocation copies the standalone executables, fixture images and
existing model files into a temporary shell directory, then removes that
directory. It neither installs an APK nor accesses the app's stored records.
Use an arm64 phone or an emulator with arm64 translation. Emulator timing is
comparative only.

## Historical Android SDK baseline

The separate `android-baseline` project reuses the retained PaddleOCR SDK
source and models but has its own app ID, build directories and storage. It
creates one engine, then times two passes through the same fixture images.
This preserves the comparison under the same warm reuse policy; the former
production Kotlin host created and released an engine for each shared image.
Building this isolated baseline also requires JDK 17.

```sh
./apps/nsh-client/android/gradlew -p tool/ocr-probe/android-baseline :app:assembleDebug
adb -s emulator-5554 install -r tool/ocr-probe/android-baseline/app/build/outputs/apk/debug/app-debug.apk
adb -s emulator-5554 shell am start -W -n com.naviwealth.ocrbaseline/.MainActivity
# Wait until the isolated app shows "Baseline complete" (files/done.txt is "ok").
adb -s emulator-5554 shell run-as com.naviwealth.ocrbaseline cat files/results.jsonl \
  > tool/ocr-probe/out/android-baseline.jsonl
python3 tool/ocr-probe/bench.py --score-baseline tool/ocr-probe/out/android-baseline.jsonl --repeats 2
adb -s emulator-5554 uninstall com.naviwealth.ocrbaseline
```

The baseline RSS includes the Android Activity and VM, whereas the two Rust
probes are standalone CLI processes. Compare memory on an equal-process
basis after integrating the selected engine into the client.

The fixture generator creates twelve synthetic images from public application
receipt field names and invented test values: seven complete payments, and
five incomplete/invalid/non-receipt inputs. There are no real user receipts
or transaction images in this corpus. `OCR_PROBE_FONT` can name a local
Chinese-capable font. Results and images are written under ignored `out/`.

The evaluator calls `navi_ocr::candidate_from_lines` from the `receipt-oracle`
workspace member and the actual bundled `statement-importers` package.
The original comparison used the former Kotlin `ReceiptTextCandidate` gate;
the Rust oracle now exercises its production port. It checks the original
confidence threshold, field/order constraints, exact signed minor units,
reference, date, source and other receipt fields. It never enqueues a receipt
or writes finance data. Ground-truth text is checked against these gates
before inference. Character error rate removes whitespace and normalizes
Unicode compatibility forms; the receipt checks keep the raw recognized
text. An accepted but incorrect receipt is a critical failure, even if
aggregate character error is low.

To verify that the production Rust gate reproduces existing scores without
running any engine again or overwriting the recorded results:

```sh
python3 tool/ocr-probe/bench.py --verify-scores \
  tool/ocr-probe/out/{rusto,tract,android-rusto,android-tract,android-baseline}.jsonl
```

To compare the actual bounded production recognizer to the historical RustO!
and Android SDK results on the same fixtures, run:

```sh
python3 tool/ocr-probe/bench.py --compare-production
```

This calls `navi_ocr::recognize_lines` once per fixture on the host, writes
`out/production.jsonl` and `out/production-scored.json`, and reports line,
candidate and parser differences. The measured calls include cold model
initialization and release; they are not directly comparable to the original
probes' warm timings.

To check the same production recognizer on Android, set the NDK toolchain
environment shown above, then run:

```sh
cargo build --locked --release --target aarch64-linux-android \
  --manifest-path tool/ocr-probe/rusto/Cargo.toml -p receipt-oracle --bin ocr-probe-production
python3 tool/ocr-probe/bench.py --compare-production --android-device emulator-5554
```

Run the host comparison first. The Android invocation copies only its
standalone binary (embedded models) and synthetic fixtures into an isolated
temporary directory, removes that directory after the run, and compares
against the host production and historical Android outputs. It writes
`out/android-production.jsonl` and `out/android-production-scored.json`;
the scoring does not compare emulator timings.

`summary.json` / `android-summary.json` record process init and inference
latency, warm median/max, process peak RSS and first-pass receipt accuracy.
The per-engine `*-scored.json` contains every recognized line and confidence,
matching truth and parser result. Both historical probes use the size-focused
profile recorded in [RESULTS.md](RESULTS.md). ARM64 executable size and deflate size are indicators,
not measurements of integrated APK delta. The full app's signed release and
physical-device acceptance remain separate.

See [RESULTS.md](RESULTS.md) for the recorded first comparison.
