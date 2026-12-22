"""Refresh each market independently against the last published catalog."""
import datetime as dt
from pathlib import Path
import subprocess
import sys
import tempfile

from . import build, diff_report
from .validate_release import DEFAULT_CATALOG_PATH, DEFAULT_MIN_MARKET_COUNTS, validate_catalog


def fetch(market: str) -> list[dict[str, str]]:
    with tempfile.TemporaryDirectory() as directory:
        output = Path(directory) / f"{market}.csv"
        subprocess.run(
            [sys.executable, "-m", f"tool.asset_catalog.sources.{market}", "--output", str(output)],
            timeout=300,
            check=True,
        )
        return build.dedupe(list(build.load_rows(output.parent)))


def refresh(previous: Path, output: Path) -> None:
    validate_catalog(previous)
    entries = diff_report.load_entries(previous)
    updated = 0
    for market, minimum in DEFAULT_MIN_MARKET_COUNTS:
        old = {key: row for key, row in entries.items() if key[0] == market}
        try:
            rows = fetch(market)
            new = {(row["m"], row["s"].lower()): row for row in rows}
            if len(new) < minimum or any(key[0] != market for key in new):
                raise ValueError("invalid market coverage")
            stats = diff_report.diff(old, new)
            print(market, diff_report.format_report(stats))
            # The crypto feed is a rolling top-N; rank changes swap constituents.
            if market == "crypto":
                change = abs(len(new) - len(old)) / len(old)
            else:
                change = max(stats["removed"] / len(old), stats["added"] / len(new))
            if change > 0.05:
                raise ValueError("listing changes exceed 5%")
        except (subprocess.SubprocessError, ValueError, SystemExit) as exc:
            print(f"::warning::Keeping published {market}: {exc}")
            continue
        for key in old:
            del entries[key]
        entries.update(new)
        updated += 1
    if not updated:
        raise SystemExit("No market refreshed; leaving the release unchanged")
    version = dt.datetime.now(dt.UTC).strftime("v1.%Y%m%d")
    build.write_catalog(list(entries.values()), version, output)


if __name__ == "__main__":
    refresh(Path(sys.argv[1]), DEFAULT_CATALOG_PATH)
