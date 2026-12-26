import assert from "node:assert/strict";
import test from "node:test";
import { bounds, inputs, readPresets } from "../src/filter-model.ts";

test("strict and exact comparisons keep the same typed decimal above JS safe integers", () => {
  for (const [mode, expected] of [
    ["above", { min_minor: "9007199254740994" }],
    ["below", { max_minor: "9007199254740992" }],
    ["exact", { min_minor: "9007199254740993", max_minor: "9007199254740993" }],
  ]) {
    const raw = "90071992547409.93";
    assert.deepEqual(bounds(mode, raw, ""), expected);
    assert.deepEqual(
      inputs({ money: expected, period: "week", comparison: mode }),
      { low: raw, high: "" },
    );
  }
  assert.equal(bounds("range", "18.01", "18"), null);
  assert.equal(bounds("below", "0", ""), null);
  assert.equal(bounds("above", "92233720368547758.08", ""), null);
  assert.equal(bounds("exact", "0.001", ""), null);
});

test("saved conditions keep rolling periods but reject partial or malformed filters", () => {
  const saved = {
    kind: "transaction",
    period: "last-month",
    weightsOnly: false,
    search: "Lunch",
    money: { account_id: "资产:Card", currency: "CNY", min_minor: "1801" },
    comparison: "above",
  };
  const rows = readPresets(
    [
      saved,
      { ...saved, start: "2026-09-23" },
      { ...saved, kind: "meal" },
      { ...saved, money: { currency: "CNY", min_minor: "1.5" } },
      { ...saved, money: { min_minor: "5" } },
      { ...saved, money: { account_id: "资产:Bank", account: "Card" } },
      { ...saved, start: "2025-02-29", end: "2026-12-14" },
      { ...saved, period: 5000 },
      null,
    ],
    "2018-01-01",
    "2027-01-01",
  );
  assert.deepEqual(rows, [saved]);
});
