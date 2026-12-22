import subprocess

import pytest

from tool.asset_catalog import build, diff_report, refresh
from tool.asset_catalog.validate_release import validate_catalog


@pytest.fixture
def previous(tmp_path):
    path = tmp_path / "previous.ndjson"
    rows = [
        {"m": market, "s": str(i), "c": "USD", "t": "stock"}
        for market, minimum in refresh.DEFAULT_MIN_MARKET_COUNTS
        for i in range(minimum + 1)
    ]
    build.write_catalog(rows, "v1.20260720", path)
    return path


def test_retains_published_rows_on_timeout_shrinkage_and_churn(previous, tmp_path, monkeypatch):
    before = diff_report.load_entries(previous)

    def fetch(market):
        rows = [row.copy() for row in before.values() if row["m"] == market]
        if market == "cn_a":
            raise subprocess.TimeoutExpired("cn_a", 300)
        if market == "hk_stock":
            return rows[:-2]
        if market == "us_stock":
            for row in rows[:500]:
                row["s"] += "X"
        rows[0]["ne"] = "Updated"
        return rows

    monkeypatch.setattr(refresh, "fetch", fetch)
    output = tmp_path / "next.ndjson"
    refresh.refresh(previous, output)
    validate_catalog(output)
    before["crypto", "0"]["ne"] = "Updated"
    assert diff_report.load_entries(output) == before


def test_no_publication_when_all_feeds_fail(previous, tmp_path, monkeypatch):
    monkeypatch.setattr(refresh, "fetch", lambda market: [])
    output = tmp_path / "next.ndjson"
    with pytest.raises(SystemExit, match="No market refreshed"):
        refresh.refresh(previous, output)
    assert not output.exists()
