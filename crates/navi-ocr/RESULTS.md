# OCR prototype results — 2026-12-10

Historical evaluation retained after retiring the comparison code. The
original experiment, fixtures and reproduction commands are archived in Git at
commit `3ff46fbb1818f0ee62c03a7c9c14d3904f3e9501` under
[the former OCR probe directory](https://github.com/zsh-a/NaviWealth/tree/3ff46fbb1818f0ee62c03a7c9c14d3904f3e9501/tool/ocr-probe).
The former Android baseline used PaddleOCR v3.7.0, ONNX Runtime Android
1.21.1, OpenCV 4.12.0 and coroutines 1.9.0; its
[source provenance](https://github.com/zsh-a/NaviWealth/blob/3ff46fbb1818f0ee62c03a7c9c14d3904f3e9501/third_party/paddleocr-android/VENDORED.md)
is archived at the same revision. The production weights remain unchanged in
the [model snapshot](../../third_party/ppocr-v6-tiny/VENDORED.md).

**RustO! is the preferred migration candidate.** On the 12-image synthetic
corpus it matches the existing SDK's receipt acceptance outcomes, has a much
smaller ARM64 executable than Tract, and initializes much faster in the
translated Android emulator. None of the three engines is safe to treat as
authoritative OCR evidence without owner review: all passed two incorrectly
recognized receipts through the existing confidence and parser gates.

## Conditions

- Same checked-in PP-OCRv6 Tiny detector, recognizer and dictionary; no
  new weights, model downloads or optional orientation/layout models.
- Source Han Sans CN synthetic test images: seven complete payments and five
  negatives. All 12 ground-truth text inputs passed the then-current Kotlin
  and bundled statement parser gates with the expected acceptance/denial.
- Two passes per engine, run serially. CPU inference with two configured
  threads. Rust variants use size-focused release builds (opt-level `s`,
  Thin LTO, one codegen unit, stripped); Android ABI arm64-v8a/API 26, NDK
  27.2. The baseline is a separate Android app with the vendored SDK.
- Desktop: Intel Core i7-13700K, x86_64 Linux (16 visible CPUs). Android:
  `emulator-5554`, x86_64 with ARM64 translation. Android latency is not a
  physical phone benchmark.

## Size and performance

| Measurement | RustO! 0.4.1 | pure-onnx-ocr 0.3.2 | Former Kotlin SDK |
|---|---:|---:|---:|
| ARM64 executable, raw MiB | 1.92 | 20.19 | — |
| ARM64 executable, deflate MiB | 0.86 | 5.58 | — |
| Linux init ms | 16 | 16 | — |
| Linux first OCR ms | 195 | 332 | — |
| Linux warm median / max ms | 175 / 232 | 154 / 205 | — |
| Linux peak RSS MiB | 130.2 | 216.2 | — |
| Android init ms | 202 | 314 | 7,893 |
| Android first OCR ms | 3,155 | 4,074 | 2,412 |
| Android warm median / max ms | 1,558 / 2,189 | 1,286 / 1,669 | 644 / 1,494 |
| Android peak RSS MiB | 181.7 | 286.3 | 558.7* |

\* Baseline RSS includes the separate Android Activity and VM. Rust RSS is
standalone, so the process shapes are different. Init is timed on a cold
process, not the exact cost of every subsequent production share. Warm timing
uses the second pass over the 12 images.

Both ARM64 executables were successfully run on the Android emulator and
depend only on the system libraries `libc`, `libm`, and `libdl`. No OpenCV,
ONNX Runtime, or C++ runtime is needed. The standalone binary deflate size is
a proxy for added app size; it is not a measurement of a linked `libnsh.so`.
Subtracting the existing 15.47 MiB compressed OCR runtime libraries from the
41.37 MiB APK and adding the probe's deflate size gives an indicative 26.76
MiB (RustO!) versus 31.48 MiB (Tract), subject to the actual integrated build.
Models remain unchanged.

## Receipt accuracy

Linux and Android Rust probes have the same per-image acceptance outcomes.
All 120 inferences across Linux (48) and Android (72) completed without an
engine error. The outputs are stable over the two repetitions. Every engine's
normalized character error rate is 0.194%; normalization intentionally
ignores whitespace, so it does not replace exact receipt validation.

| Fixture | RustO! | Tract | Former Kotlin SDK |
|---|---|---|---|
| 01 WeChat clear | Exact | Exact | Exact |
| 02 WeChat split lines | Exact | Exact | Exact |
| 03 Alipay dark, long reference | Exact | Exact | Exact |
| 04 Alipay large amount | Exact | Exact | Exact |
| 05 WeChat columns | Incorrectly accepted | Incorrectly accepted | Incorrectly accepted |
| 06 Alipay low resolution | Fallback | Fallback | Fallback |
| 07 WeChat rotated | Exact | Fallback | Exact |
| 08 Missing reference | Rejected | Rejected | Rejected |
| 09 Failed payment | Rejected | Rejected | Rejected |
| 10 Duplicate amount | Rejected | Rejected | Rejected |
| 11 Unrelated text | Rejected | Rejected | Rejected |
| 12 Malformed amount | Incorrectly accepted | Incorrectly accepted | Incorrectly accepted |
| **Complete receipts exactly parsed** | **5 / 7** | **4 / 7** | **5 / 7** |
| **Negatives rejected** | **4 / 5** | **4 / 5** | **4 / 5** |

All three recognized the seven valid amounts correctly and six of the seven
valid references exactly. Failing cases:

- 05: `wx20261210-0007` becomes `Wx20261210-0007`; the parser accepts the
  altered reference. The erroneous line is high confidence.
- 06: timestamp loses its date/time separator (`2026-12-0812:10:03`), so the
  existing parser correctly rejects it.
- 07: Tract's amount line confidence is approximately 0.913, below 0.92;
  correctly falls back despite the text itself being correct.
- 12: the deliberately malformed `¥38.5O` becomes `¥38.50` at high
  confidence. All three pass a syntactically valid but incorrect amount.

Thus the two high-confidence errors predate the proposed Rust migration;
they are not introduced by RustO!. This is a small synthetic corpus, not a
statistical claim about real bank/payment receipts. The parser's acceptance
means a candidate could enter the pending review queue, not that a ledger
entry was automatically written. This test does not enqueue anything.

## Decision

RustO! wins on size, measured cold initialization and Rust-to-Rust comparison
of memory use, with no receipt acceptance regression on this corpus. The
former Kotlin SDK remains faster after warm initialization in the emulator.
Production acceptance still requires checking the integrated model on redacted
real payment images on the owner's ARM64 phone, confirming exact
amount/reference/date and rejection behavior, and measuring signed APK size
and memory.
Never lower the confidence threshold merely to improve the acceptance rate;
high-confidence errors already demonstrate why the original image and owner
review are important.

## Integrated production package

The migration was implemented in `crates/navi-ocr` and the Rust incoming-share
handler. The arm64-v8a unsigned release APK (0.31.41, build 94) measures
**25.61 MiB**, down from 41.37 MiB before the OCR migration (38.1%). It contains
only `libnsh.so` (57.93 MiB raw, 24.23 MiB compressed), including the unchanged
model weights. The former OpenCV, ONNX Runtime and C++ shared libraries and
separate APK model assets are absent. This is the integrated APK measurement,
not the standalone probe estimate above. Physical-phone OCR and signed
in-place release acceptance remain open.

## Production Rust gate and bounded recognizer

After the migration, the `navi-ocr` Rust gate reproduced all 12 ground-truth
results and all 120 saved OCR scores exactly, including candidate text, parser
outcome and accuracy fields. The historical raw engine outputs and timings
remain unchanged.

The actual bounded production `recognize_lines` API was also exercised once
on each of the 12 fixture images on the Linux host. There were no engine
errors. All recognized text, candidate text and parser results match the
original RustO! probe (12/12 each). Compared with the former Android SDK,
recognized text matched 10/12 (different raw text on 06 and 09), while all
12 candidate and parser results matched. The five exact positive receipts,
four rejected negatives, two incorrect accepts and other fallback cases are
therefore unchanged. Cold per-image time, including engine initialization
and release, was 210 ms median and 274 ms maximum; this is not a warm timing
or physical-device measurement.

The same final production recognizer was cross-compiled for ARM64 Android
(NDK 27.2, API 26) and run on `emulator-5554` in an isolated shell directory.
All 12 fixtures completed without engine errors. Recognized text, candidates
and parser results match both the Linux production run and the historical
Android RustO! run (12/12 each). The former SDK comparison also preserved
all 12 candidate and parser outcomes, with the same two raw-text differences
as on the host. This establishes Android execution of the bounded recognizer;
no performance comparison was made during concurrent app building.

Historical local raw evidence under the former OCR probe directory:
`out/summary.json`, `out/android-summary.json`,
`out/baseline-summary.json`, and the five `*-scored.json` files derived from
the corresponding JSONL records. The separate production runs are recorded
in `out/production.jsonl`, `out/production-scored.json`,
`out/android-production.jsonl` and `out/android-production-scored.json`.
These were generated by the commands in the
[archived README](https://github.com/zsh-a/NaviWealth/blob/3ff46fbb1818f0ee62c03a7c9c14d3904f3e9501/tool/ocr-probe/README.md).
