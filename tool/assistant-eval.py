#!/usr/bin/env python3
"""Exercise the Android client's agent on synthetic records, never a user database."""

import argparse
import json
import math
import os
from pathlib import Path
import subprocess
import sys

APP = Path(__file__).resolve().parents[1] / "apps/nsh-client"
GROUPS = {
    "logging": 100, "revision": 50, "finance": 80, "health": 50,
    "memory": 60, "plans": 40, "clarification": 40, "permissions": 30,
}


def measure(rows):
    def counts(key):
        values = [r[key] for r in rows if r.get(key) is not None]
        return {"passed": sum(values), "scored": len(values)}

    def distribution(key):
        values = sorted(r[key] for r in rows if r.get(key) is not None)
        if not values:
            return None
        return {"n": len(values), "p50": values[(len(values)-1)//2],
                "p95": values[math.ceil(len(values)*0.95)-1], "sum": sum(values)}

    return {
        "cases": len(rows),
        **{k: counts(k) for k in ("pass", "tools_ok", "numeric", "recall_at_5")},
        **{k: distribution(k) for k in ("irrelevant", "extra_asks", "requests",
                                       "writes", "tokens", "elapsed_ms", "first_text_ms")},
        "flow_errors": sum(r.get("flow_error", False) for r in rows),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["replay", "live"])
    parser.add_argument("--group", choices=GROUPS)
    parser.add_argument("--start", type=int, default=0, help="zero-based case index in one group")
    parser.add_argument("--limit", type=int, help="maximum cases per group")
    parser.add_argument("--port", type=int, help="live: owner-run OpenAI-compatible gateway on 127.0.0.1")
    parser.add_argument("--model", help="live: gateway model name")
    parser.add_argument("--report", type=Path, help="save per-case and aggregate JSON")
    args = parser.parse_args()
    live = args.mode == "live"
    if live:
        if not (args.port and 0 < args.port <= 65535 and args.model and args.group and args.limit):
            parser.error("live requires --port, --model, --group and an explicit --limit")
    elif args.port is not None or args.model is not None:
        parser.error("replay does not take a model or gateway")
    if args.start < 0 or (args.start and not args.group) or (args.limit is not None and args.limit < 1):
        parser.error("select one group for --start; use a nonnegative start and positive limit")
    groups = [args.group] if args.group else list(GROUPS)
    limit = args.limit or max(GROUPS.values())
    expected = {(g, i) for g in groups for i in range(args.start, min(GROUPS[g], args.start+limit))}
    if not expected:
        parser.error("start index is outside this group")
    config = {"start": args.start, "limit": limit}
    if live:
        config.update(port=args.port, model=args.model)
    command = ["cargo", "test", "--locked", "--test", "headless", "--",
               "assistant_benchmark::" + (args.group or ""), "--ignored", "--nocapture",
               "--test-threads=1" if live else "--test-threads=4"]
    results = {}
    with subprocess.Popen(command, cwd=APP, env={**os.environ, "NW_EVAL_CONFIG": json.dumps(config)},
                          stdout=subprocess.PIPE, text=True) as process:
        for line in process.stdout:
            _, marker, payload = line.partition("NW_EVAL ")
            if not marker:
                continue
            row = json.loads(payload)
            key = row["group"], row["index"]
            if key not in expected or key in results:
                raise ValueError(f"Unexpected scenario: {key}")
            results[key] = row
            if not row["pass"]:
                print(f"Failed {key[0]}:{key[1]}: {payload.strip()}", file=sys.stderr)
            if len(results) % 25 == 0:
                print(f"{len(results)}/{len(expected)}", file=sys.stderr)
    rows = [results[k] for k in sorted(results)]
    report = {
        "mode": args.mode, "model": args.model, "summary": measure(rows),
        "groups": {g: measure([r for r in rows if r["group"] == g]) for g in groups},
        "missing": sorted(expected - results.keys()), "cases": rows,
    }
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
    print(json.dumps(report["summary"], indent=2))
    if process.returncode or report["missing"]:
        print(f"Incomplete run: {len(rows)}/{len(expected)}", file=sys.stderr)
        return 2
    return int(not all(row["pass"] for row in rows))


if __name__ == "__main__":
    sys.exit(main())
