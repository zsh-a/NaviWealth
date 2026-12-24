import { expect, open, test } from "nsh/test";
import { chartFrame } from "./chart-frame";

// Use the actual Alipay reader and confirmation flow to place two entries in
// the local ledger, then exercise native TSX query results and route state.
test("Assets history, single-account navigation and exchange rates", async () => {
  const app = await open("../..", {
    locale: "en-US",
    clock: { time: Date.parse("2026-12-05T12:30:00Z") },
    colorScheme: "light",
    platform: "android",
    reducedMotion: true,
    network: {},
    host: { params: { testMode: true } },
  });
  app.onPick(() => [
    {
      name: "native-assets.csv",
      type: "text/csv",
      data: new TextEncoder().encode(
        [
          "支付宝交易记录明细",
          "交易时间,交易分类,交易对方,商品说明,收/支,金额,收/付款方式,交易状态,交易订单号,商家订单号",
          "2026-12-04 12:00:00,其他,Native income,工资,收入,100.00,余额,交易成功,id-one,order-one",
          "2026-12-05 12:00:00,其他,Native income,工资,收入,100.00,余额,交易成功,id-two,order-two",
        ].join("\n"),
      ),
    },
  ]);
  await app.waitFor("label:Personal Agent");
  await app.press("label:Assets");
  await app.waitFor("id:native-assets-overview");
  await app.waitFor("id:extension-action-tool-statement-import");
  await app.press("id:extension-action-tool-statement-import");
  await app.waitFor("Choose statement file");
  await app.press("Choose statement file");
  await app.waitFor("text:/^native-assets.csv · /");
  await app.press("label:Map 余额");
  await app.waitFor("task-sheet >> label:Account name");
  await app.type("label:Account name", "Native test wallet");
  await app.press("Use account");
  await app.waitFor("id:import-summary >> text:Import 2");
  await app.press("id:import-summary >> text:Import 2");
  await app.waitFor("task-sheet >> text:Confirm import");
  await app.press("task-sheet >> text:Confirm import");
  await app.waitFor("2 records saved");
  await app.press("Done");
  await app.waitFor("label:Assets");
  await app.press("label:Assets");
  await app.waitFor("label:CNY 200.00");
  await app.press("id:extension-action-hide-amounts");
  await app.waitFor("id:extension-action-show-amounts");
  expect(app.shows("id:trend-inspector")).toBe(false);
  expect(app.shows("label:CNY 200.00")).toBe(false);
  expect(app.texts().some((text) => text.includes("200.00"))).toBe(false);
  await app.waitFor("text:Native test wallet");
  await app.press("id:extension-action-show-amounts");
  // Two distinct dates expose the interactive chart directly.
  await app.waitFor("id:extension-sparkline");
  await app.waitFor("id:trend-inspector");
  const stable = chartFrame(app, "id:trend-inspector");
  const stableHeader = chartFrame(app, "id:extension-action-asset-analysis");
  const chart = app.layout("id:trend-inspector");
  expect(chart?.width).toBeGreaterThan(100);
  // The default point is the latest valuation. A horizontal scrub visits the
  // earlier real day, and the exact selected amount remains after release.
  await app.waitUntil(() => app.accessibility("id:asset-net-worth")?.label === "CNY 200.00");
  await app.drag("id:trend-inspector", { x: -(chart?.width ?? 0) * 0.42, y: 0 });
  await app.waitUntil(() => app.accessibility("id:asset-net-worth")?.label === "CNY 100.00");
  await app.waitUntil(() => app.accessibility("id:trend-date")?.label === "2026-12-04");
  stable();
  await app.waitFor("text:Start of range");
  expect(!!app.layout("id:extension-action-hero-comparison")).toBe(false);
  await app.waitFor("id:asset-current >> text:Current assets");
  stableHeader();
  await app.press("id:extension-action-hero-full-history");
  await app.waitFor("id:native-asset-history");
  const historyDay = async (date: string, amount: string) => {
    await app.waitUntil(() => app.accessibility("id:trend-date")?.label === date);
    await app.waitUntil(() => app.accessibility("id:extension-trend-readout")?.label === amount);
  };
  await historyDay("2026-12-04", "CNY 100.00");
  const historyStable = chartFrame(app, "id:trend-inspector");
  expect(app.accessibility("id:extension-control-history-period-all")?.selected).toBe(true);
  await app.press("id:extension-action-trend-reset");
  await historyDay("2026-12-05", "CNY 200.00");
  historyStable();
  const week = "id:extension-control-history-period-week";
  await app.press(week);
  await app.waitFor("text:2 of 2 days");
  await app.waitFor("text:Sources of change");
  await app.waitFor("text:+¥100.00");
  expect(app.accessibility(week)?.selected).toBe(true);
  await app.back();
  await app.waitUntil(() => app.accessibility("id:asset-net-worth")?.label === "CNY 100.00");
  await app.press("id:extension-action-trend-reset");
  await app.waitFor("label:vs 2026-12-04: CNY +100.00");
  await app.waitUntil(() => app.accessibility("id:asset-net-worth")?.label === "CNY 200.00");
  await app.drag("id:trend-inspector", { x: -(chart?.width ?? 0) * 0.42, y: 0 });
  await app.waitUntil(() => app.accessibility("id:asset-net-worth")?.label === "CNY 100.00");
  await app.press("id:extension-action-trend-reset");
  await app.waitFor("label:CNY 200.00");
  expect(app.shows("id:extension-action-hero-week")).toBe(false);
  await app.scroll("id:pane-assets", 180);
  await app.press("id:extension-action-asset-analysis");
  await app.waitFor("id:asset-attribution");
  expect(app.shows("id:native-assets-allocation")).toBe(false);
  await app.press("id:extension-action-asset-analysis");
  await app.waitUntil(() => !app.shows("id:asset-attribution"));
  await app.press("id:extension-action-account-0");
  await app.waitFor("id:native-assets-account");
  await app.waitFor("text:Native test wallet");
  await app.waitFor("id:extension-action-account-check-balance");
  await app.waitFor("text:Not checked yet");
  const accountStable = chartFrame(app, "id:trend-inspector");
  await app.drag("id:trend-inspector", { x: -125, y: 0 });
  await app.waitUntil(() => app.accessibility("id:asset-account-balance")?.label === "CNY 100.00");
  accountStable();
  await app.press("id:extension-action-trend-reset");
  await app.waitUntil(() => app.accessibility("id:asset-account-balance")?.label === "CNY 200.00");
  accountStable();
  await app.back();
  await app.waitFor("label:CNY 200.00");
  await app.press("label:Today");
  await app.press("label:Assets");
  await app.waitFor("label:vs 2026-12-04: CNY +100.00");

  await app.scroll("id:pane-assets", -180);
  // Unified net-worth history (estimated + recorded snapshots) is bundled in asset-overview.
  await app.press("id:extension-action-hero-full-history");
  await app.waitFor("id:native-asset-history");
  for (const range of ["week", "quarter", "year", "year-to-date", "month", "all"]) {
    const control = "id:extension-control-history-period-" + range;
    await app.press(control);
    await app.waitUntil(() => app.accessibility(control)?.selected === true);
    await app.waitFor("id:trend-inspector");
  }
  await app.press("id:extension-action-history-daily");
  await app.waitFor("id:extension-action-history-day-0");
  await app.back();
  const rates = "id:extension-action-tool-exchange-rates";
  await app.waitFor("id:extension-action-asset-tools");
  await app.press("id:extension-action-asset-tools");
  await app.waitFor("text:Use green for gains");
  await app.press("id:extension-action-change-convention");
  await app.waitUntil(() => !app.shows(rates));
  await app.press("id:extension-action-asset-tools");
  await app.waitFor("text:Use neutral P&L colors");
  await app.waitFor(rates);
  await app.press(rates);
  await app.waitFor("id:native-valuation-rates");
  // Nothing was ever saved, and prices belong to each security.
  expect(app.shows("id:extension-action-rate-changes")).toBe(false);
  expect(app.shows("id:extension-control-section")).toBe(false);
  await app.back();
  await app.waitFor("label:vs 2026-12-04: CNY +100.00");
}, 120000);
