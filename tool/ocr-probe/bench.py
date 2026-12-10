#!/usr/bin/env python3
"""Run the two independent probes serially; score with production receipt gates."""
import argparse
import json
import math
import os
from pathlib import Path
import re
import shlex
import statistics
import subprocess
import unicodedata
import zlib

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[1]
OUT = ROOT / "out"
MODELS = REPO / "third_party/paddleocr-android/src/main/assets/models"
ENGINES = ("rusto", "tract")
ORACLE_MANIFEST = ROOT / "rusto/Cargo.toml"


def load_fixtures():
    return {f["file"]: f for f in json.loads((OUT / "fixtures.json").read_text())}


def production_command(binary):
    return ["cargo", "run", "--quiet", "--release", "--locked", "--manifest-path",
            str(ORACLE_MANIFEST), "-p", "receipt-oracle", "--bin", binary, "--"]


def run_receipt_gates(records):
    rows = []
    for i, record in enumerate(records):
        lines = []
        for line in record["lines"]:
            confidence = line.get("confidence")
            lines.append({"text": line["text"],
                          "confidence": confidence if confidence is not None and math.isfinite(confidence) else None})
        rows.append({"id": i, "lines": lines})
    oracle = subprocess.run(production_command("receipt-oracle"),
                            input=json.dumps(rows, ensure_ascii=False), text=True, stdout=subprocess.PIPE, check=True)
    requests = json.loads(oracle.stdout)
    if [request["id"] for request in requests] != list(range(len(records))):
        raise RuntimeError("Receipt gate did not return one result per record")
    parsed = subprocess.run(["node", str(ROOT / "receipt-parser.mjs")], input=json.dumps(requests, ensure_ascii=False),
                            text=True, capture_output=True, check=True)
    results = {item["id"]: item for item in json.loads(parsed.stdout)}
    return [{"candidate": req["text"], **results[req["id"]]} for req in requests]


def verify_fixtures(fixtures):
    """Preflight only: known text must exercise the real gates as expected."""
    records = [{"lines": [{"text": text, "confidence": 1.0} for text in f["lines"]]}
               for f in fixtures.values()]
    gates = run_receipt_gates(records)
    for f, gate in zip(fixtures.values(), gates, strict=True):
        if gate["parsed"] != f["expected"]:
            raise RuntimeError(f"Fixture truth mismatch {f['file']}: {gate} != {f['expected']}")
    print(f"Fixture oracle: {len(records)} ground truths pass production receipt gates", flush=True)


def normalize(text):
    return "".join(c for c in unicodedata.normalize("NFKC", text) if not c.isspace())


def distance(a, b):
    prev = list(range(len(b) + 1))
    for i, char in enumerate(a, 1):
        current = [i]
        for j, other in enumerate(b, 1):
            current.append(min(current[-1] + 1, prev[j] + 1, prev[j - 1] + (char != other)))
        prev = current
    return prev[-1]


def score(records, fixtures):
    gates = run_receipt_gates(records)
    rows = []
    for record, gate in zip(records, gates, strict=True):
        f = fixtures[record["file"]]
        target = normalize("\n".join(f["lines"]))
        raw = normalize("\n".join(line["text"] for line in record["lines"]))
        expected = f["expected"]
        actual = gate["parsed"]
        confidences = [line["confidence"] for line in record["lines"] if line.get("confidence") is not None]
        amount = None
        if expected:
            # Exact digits after a money sign; no fuzzy substitutions.
            amount = re.search(r"¥\d+(?:\.\d+)?", target).group()
        rows.append({**record, "expected": expected, "candidate": gate["candidate"], "parsed": actual,
                     "exact": actual == expected, "accepted_incorrectly": actual is not None and actual != expected,
                     "char_errors": distance(target, raw), "target_chars": len(target),
                     "raw_amount_exact": None if amount is None else amount in raw,
                     "raw_reference_exact": None if not expected else expected["reference"] in raw,
                     "min_confidence": min(confidences, default=None)})
    return rows


def verify_saved_scores(path, fixtures):
    """Compare existing measured output against the production gates, without inference."""
    events = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
    records = [event for event in events if event["kind"] == "ocr"]
    saved = json.loads((OUT / f"{path.stem}-scored.json").read_text())
    expected_keys = {(file, run) for file in fixtures for run in range(saved["summary"]["repeats"])}
    if len(records) != len(expected_keys) or {(r["file"], r["run"]) for r in records} != expected_keys:
        raise RuntimeError(f"Incomplete/duplicate OCR events in {path}")
    rescored = score(records, fixtures)
    for row, previous in zip(rescored, saved["rows"], strict=True):
        if row != previous:
            changed = sorted(key for key in row.keys() | previous.keys() if row.get(key) != previous.get(key))
            raise RuntimeError(f"{path.name}: {row['file']} run {row['run']} changed: {', '.join(changed)}")
    print(f"{path.name}: {len(rescored)} saved rows match production scoring", flush=True)


def compare_production(fixtures, adb=None):
    """Exercise actual production recognition separately from the historical probes."""
    name = "android-production" if adb else "production"
    path = OUT / f"{name}.jsonl"
    if adb:
        binary = ROOT / "rusto/target/aarch64-linux-android/release/ocr-probe-production"
        remote = subprocess.check_output([*adb, "shell", "mktemp", "-d", "/data/local/tmp/nw-ocr-production.XXXXXX"], text=True).strip()
        if not re.fullmatch(r"/data/local/tmp/nw-ocr-production\.[A-Za-z0-9]+", remote):
            raise RuntimeError(f"Unexpected adb temporary directory: {remote}")
        try:
            subprocess.run([*adb, "push", str(binary), f"{remote}/{binary.name}"], check=True)
            subprocess.run([*adb, "push", str(OUT / "fixtures"), f"{remote}/"], check=True)
            subprocess.run([*adb, "shell", "chmod", "755", f"{remote}/{binary.name}"], check=True)
            arguments = " ".join(shlex.quote(f"fixtures/{file}") for file in fixtures)
            command = (f"cd {shlex.quote(remote)} && TMPDIR=$PWD RUSTO_NUM_THREADS=2 RAYON_NUM_THREADS=2 "
                       f"./{binary.name} {arguments}")
            with path.open("w") as stdout, (OUT / f"{name}.stderr.log").open("w") as stderr:
                process = subprocess.run([*adb, "shell", command], stdout=stdout, stderr=stderr)
        finally:
            subprocess.run([*adb, "shell", "rm", "-rf", remote], check=True)
    else:
        command = production_command("ocr-probe-production") + [str(OUT / "fixtures" / file) for file in fixtures]
        with path.open("w") as stdout:
            process = subprocess.run(command, stdout=stdout,
                                     env={**os.environ, "RUSTO_NUM_THREADS": "2", "RAYON_NUM_THREADS": "2"})
    records = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
    if len(records) != len(fixtures) or {row["file"] for row in records} != set(fixtures):
        raise RuntimeError("Production OCR did not return one line set per fixture")
    rows = score(records, fixtures)
    comparisons = {}
    baselines = ("production", "android-rusto", "android-baseline") if adb else ("rusto", "android-baseline")
    for baseline in baselines:
        previous = json.loads((OUT / f"{baseline}-scored.json").read_text())["rows"]
        first_pass = {row["file"]: row for row in previous if row["run"] == 0}
        differences = {}
        for row in rows:
            old = first_pass[row["file"]]
            changed = []
            if [line["text"] for line in row["lines"]] != [line["text"] for line in old["lines"]]:
                changed.append("recognized_text")
            for field in ("candidate", "parsed"):
                if row[field] != old[field]:
                    changed.append(field)
            if changed:
                differences[row["file"]] = changed
        comparisons[baseline] = {
            "same_recognized_text": len(rows) - sum("recognized_text" in fields for fields in differences.values()),
            "same_candidate": len(rows) - sum("candidate" in fields for fields in differences.values()),
            "same_parser_result": len(rows) - sum("parsed" in fields for fields in differences.values()),
            "differences": differences,
        }
    summary = {
        "fixture_count": len(rows), "errors": sum(bool(row.get("error")) for row in rows),
        "positive_exact": sum(bool(row["expected"]) and row["exact"] for row in rows),
        "positive_total": sum(bool(row["expected"]) for row in rows),
        "negative_rejected": sum(not row["expected"] and row["exact"] for row in rows),
        "negative_total": sum(not row["expected"] for row in rows),
        "incorrect_accepts": sum(row["accepted_incorrectly"] for row in rows), "comparison": comparisons,
    }
    if not adb:
        summary.update(cold_median_ms=statistics.median(row["ms"] for row in rows),
                       cold_max_ms=max(row["ms"] for row in rows))
    (OUT / f"{name}-scored.json").write_text(json.dumps({"summary": summary, "rows": rows}, ensure_ascii=False, indent=2) + "\n")
    print(json.dumps(summary, ensure_ascii=False, indent=2), flush=True)
    if process.returncode:
        raise RuntimeError(f"Production OCR probe failed; see {path.name}")


def binary_path(engine, android=False):
    target = ROOT / engine / "target"
    if android:
        target /= "aarch64-linux-android"
    return target / "release" / f"ocr-probe-{engine}"


def run_engine(engine, fixtures, repeats, adb=None, remote=None):
    binary = binary_path(engine, android=bool(adb))
    name = f"android-{engine}" if adb else engine
    path = OUT / f"{name}.jsonl"
    log = OUT / f"{name}.stderr.log"
    print(f"Running {name}: {len(fixtures)} images x {repeats} repetitions", flush=True)
    env = {**os.environ, "RUSTO_NUM_THREADS": "2", "RAYON_NUM_THREADS": "2"}
    if adb:
        subprocess.run([*adb, "push", str(binary), f"{remote}/{binary.name}"], check=True)
        subprocess.run([*adb, "shell", "chmod", "755", f"{remote}/{binary.name}"], check=True)
        command = (f"cd {shlex.quote(remote)} && TMPDIR=$PWD RUSTO_NUM_THREADS=2 RAYON_NUM_THREADS=2 "
                   f"toybox time -v ./{binary.name} models fixtures {repeats}")
        with path.open("w") as stdout, log.open("w") as stderr:
            process = subprocess.run([*adb, "shell", command], stdout=stdout, stderr=stderr)
        rss_match = re.search(r"Max RSS \(KiB\):\s*(\d+)", log.read_text())
        rss_kib = int(rss_match[1]) if rss_match else None
    else:
        with path.open("w") as stdout, log.open("w") as stderr:
            with subprocess.Popen([str(binary), str(MODELS), str(OUT / "fixtures"), str(repeats)],
                                  stdout=stdout, stderr=stderr, env=env) as process:
                _, status, usage = os.wait4(process.pid, 0)
                process.returncode = os.waitstatus_to_exitcode(status)
            rss_kib = usage.ru_maxrss
    arm = binary_path(engine, android=True)
    size = arm.read_bytes() if arm.exists() else None
    return summarize(path, engine, "android" if adb else "host", fixtures, repeats, rss_kib, process.returncode, size)


def summarize(path, engine, environment, fixtures, repeats, rss_kib, exit_code, size=None):
    events = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
    init = [event for event in events if event["kind"] == "init"]
    records = [event for event in events if event["kind"] == "ocr"]
    if rss_kib is None:
        rss_kib = next((event.get("peak_rss_kib") for event in events if event["kind"] == "rss"), None)
    expected_keys = {(file, run) for file in fixtures for run in range(repeats)}
    if len(init) != 1 or len(records) != len(expected_keys) or {(e["file"], e["run"]) for e in records} != expected_keys:
        return {"engine": engine, "exit_code": exit_code, "error": f"Incomplete/duplicate events: {len(records)} records; see {path.name}"}
    rows = score(records, fixtures)
    first_pass = [r for r in rows if r["run"] == 0]
    positive = [r for r in first_pass if r["expected"]]
    negatives = [r for r in first_pass if not r["expected"]]
    warm = [r["ms"] for r in rows if r["run"] > 0 and not r.get("error")]
    summary = {
        "engine": engine, "environment": environment, "fixture_count": len(fixtures), "repeats": repeats,
        "exit_code": exit_code,
        "init_ms": init[0]["ms"], "first_inference_ms": records[0]["ms"],
        "warm_median_ms": statistics.median(warm) if warm else None,
        "warm_max_ms": max(warm, default=None),
        "peak_rss_mib": rss_kib / 1024 if rss_kib is not None else None,
        "arm64_elf_mib": len(size) / 2**20 if size else None,
        "arm64_deflate_mib": len(zlib.compress(size, 9)) / 2**20 if size else None,
        "positive_exact": sum(r["exact"] for r in positive), "positive_total": len(positive),
        "negative_rejected": sum(r["exact"] for r in negatives), "negative_total": len(negatives),
        "incorrect_accepts_all_runs": sum(r["accepted_incorrectly"] for r in rows),
        "raw_amount_exact": sum(r["raw_amount_exact"] for r in positive),
        "raw_reference_exact": sum(r["raw_reference_exact"] for r in positive),
        "char_error_rate": sum(r["char_errors"] for r in rows) / sum(r["target_chars"] for r in rows),
        "errors": sum(bool(r.get("error")) for r in rows),
        "repeat_stable": sum(all(r["lines"] == first["lines"] for r in rows if r["file"] == first["file"]) for first in first_pass),
    }
    (OUT / f"{path.stem}-scored.json").write_text(json.dumps({"summary": summary, "rows": rows}, ensure_ascii=False, indent=2) + "\n")
    print(json.dumps(summary, ensure_ascii=False, indent=2), flush=True)
    return summary


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--engines", nargs="+", choices=ENGINES, default=ENGINES)
    parser.add_argument("--repeats", type=int, default=2)
    parser.add_argument("--verify-fixtures", action="store_true")
    parser.add_argument("--verify-scores", type=Path, nargs="+", help="Re-score recorded JSONL and check against saved scored JSON without running engines")
    parser.add_argument("--compare-production", action="store_true", help="Run the actual Rust production engine once per fixture and compare with recorded baselines")
    parser.add_argument("--android-device", help="Run the ARM64 probes through adb on this device instead of Linux")
    parser.add_argument("--score-baseline", type=Path, help="Score JSONL produced by the separate Android SDK baseline app")
    args = parser.parse_args()
    if args.repeats < 1:
        parser.error("--repeats must be positive")
    fixtures = load_fixtures()
    verify_fixtures(fixtures)
    if args.verify_fixtures:
        return
    if args.verify_scores:
        for path in args.verify_scores:
            verify_saved_scores(path, fixtures)
    if args.compare_production:
        adb = ["adb", "-s", args.android_device] if args.android_device else None
        compare_production(fixtures, adb)
        return
    if args.verify_scores:
        return
    if args.score_baseline:
        summary = summarize(args.score_baseline, "kotlin-sdk", "android-app", fixtures, args.repeats, None, 0)
        (OUT / "baseline-summary.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n")
        return
    if args.android_device:
        adb = ["adb", "-s", args.android_device]
        remote = subprocess.check_output([*adb, "shell", "mktemp", "-d", "/data/local/tmp/nw-ocr-probe.XXXXXX"], text=True).strip()
        if not re.fullmatch(r"/data/local/tmp/nw-ocr-probe\.[A-Za-z0-9]+", remote):
            raise RuntimeError(f"Unexpected adb temporary directory: {remote}")
        try:
            subprocess.run([*adb, "push", str(MODELS), f"{remote}/"], check=True)
            subprocess.run([*adb, "push", str(OUT / "fixtures"), f"{remote}/"], check=True)
            summaries = [run_engine(engine, fixtures, args.repeats, adb, remote) for engine in args.engines]
        finally:
            subprocess.run([*adb, "shell", "rm", "-rf", remote], check=True)
        summary_name = "android-summary.json"
    else:
        summaries = [run_engine(engine, fixtures, args.repeats) for engine in args.engines]
        summary_name = "summary.json"
    (OUT / summary_name).write_text(json.dumps(summaries, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    main()
