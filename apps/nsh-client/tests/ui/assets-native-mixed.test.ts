import { expect, open, test } from "nsh/test";

// Use the actual Alipay reader and confirmation flow to place two entries in
// the local ledger, then exercise native TSX query results and route state.
test("native TSX Assets period, allocation and retained account navigation", async () => {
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
  // Two distinct dates expose the interactive chart directly.
  await app.waitFor("id:extension-sparkline");
  await app.waitFor("id:trend-inspector");
  const chart = app.layout("id:trend-inspector");
  expect(chart?.width).toBeGreaterThan(100);
  // The default point is the latest valuation. A horizontal scrub visits the
  // earlier real day, and the exact selected amount remains after release.
  await app.waitUntil(() => app.accessibility("id:asset-net-worth")?.label === "CNY 200.00");
  await app.drag("id:trend-inspector", { x: -(chart?.width ?? 0) * 0.42, y: 0 });
  await app.waitUntil(() => app.accessibility("id:asset-net-worth")?.label === "CNY 100.00");
  await app.waitUntil(() => app.accessibility("id:trend-date")?.label === "2026-12-04");
  await app.waitFor("text:Start of range");
  expect(!!app.layout("id:extension-action-hero-comparison")).toBe(false);
  await app.waitFor("id:asset-current >> text:Current assets");
  await app.press("id:extension-action-hero-full-history");
  await app.waitFor("id:native-asset-history");
  const historyDay = async (date: string, amount: string) => {
    await app.waitUntil(() => app.accessibility("id:trend-date")?.label === date);
    await app.waitUntil(() => app.accessibility("id:extension-trend-readout")?.label === amount);
  };
  await historyDay("2026-12-04", "CNY 100.00");
  expect(app.accessibility("id:extension-control-history-period-all")?.selected).toBe(true);
  await app.waitFor("text:End · Dec 5 · ¥200.00");
  expect(app.shows("id:extension-action-history-breakdown")).toBe(false);
  await app.press("id:extension-action-trend-reset");
  await historyDay("2026-12-05", "CNY 200.00");
  const week = "id:extension-control-history-period-week";
  await app.press(week);
  await app.waitFor("label:2026-11-29 — 2026-12-05");
  for (const back of [() => app.press("label:Back"), () => app.back()]) {
    await app.waitFor("id:extension-action-history-breakdown");
    await app.press("id:extension-action-history-breakdown");
    await app.waitFor("text:Sources of change");
    await app.waitFor("label:CNY +100.00");
    await back();
    await app.waitFor("id:native-asset-history");
    await historyDay("2026-12-05", "CNY 200.00");
    expect(app.accessibility(week)?.selected).toBe(true);
  }
  await app.back();
  await app.waitUntil(() => app.accessibility("id:asset-net-worth")?.label === "CNY 100.00");
  await app.press("id:extension-action-trend-reset");
  await app.waitFor("id:extension-action-hero-comparison >> label:vs 2026-12-04: CNY +100.00");
  await app.waitUntil(() => app.accessibility("id:asset-net-worth")?.label === "CNY 200.00");
  await app.drag("id:trend-inspector", { x: -(chart?.width ?? 0) * 0.42, y: 0 });
  await app.waitUntil(() => app.accessibility("id:asset-net-worth")?.label === "CNY 100.00");
  // Range switching is a presentation-only operation on the same dated
  // series. Keep the plot and the surrounding page geometry intact.
  const geometry = () =>
    ["id:asset-net-worth", "id:trend-inspector", "id:extension-action-hero-week"].map((id) =>
      app.layout(id)!,
    );
  const initialGeometry = geometry();
  for (const range of ["week", "quarter", "year", "year-to-date", "month", "week"]) {
    const control = `id:extension-action-hero-${range}`;
    await app.press(control);
    expect(app.accessibility(control)?.selected).toBe(true);
    expect(app.accessibility("id:asset-net-worth")?.label).toBe("CNY 200.00");
    geometry().forEach((layout, index) => {
      expect(Math.abs(layout.y - initialGeometry[index].y)).toBeLessThan(1);
      expect(Math.abs(layout.height - initialGeometry[index].height)).toBeLessThan(1);
    });
  }
  await app.waitFor("label:vs 2026-12-04: CNY +100.00");
  await app.waitFor("label:CNY 200.00");
  const allocation = app.layout("id:extension-action-open-allocation")!;
  const overlap = allocation.y + allocation.height - app.layout("id:floating-dock-bar")!.y;
  if (overlap > 0) await app.scroll("id:pane-assets", overlap + 16);
  // A single wallet has no distribution to compare; the detail remains available.
  expect(app.shows("id:extension-action-overview-allocation-currency")).toBe(false);
  await app.press("id:extension-action-open-allocation");
  await app.waitFor("id:native-assets-allocation");
  await app.waitUntil(
    () => app.accessibility("id:extension-action-allocation-type")?.selected === true,
  );
  await app.press("id:extension-action-allocation-currency");
  await app.waitUntil(
    () => app.accessibility("id:extension-action-allocation-currency")?.selected === true,
  );
  // The only currency opens its sole member directly; a one-to-one
  // Sankey would just repeat the same amount on both sides.
  await app.waitFor("text:CNY · 100.0%");
  await app.waitFor("id:extension-action-allocation-account-0");
  expect(app.shows("id:extension-sankey")).toBe(false);
  await app.press("id:extension-action-allocation-account-0");
  await app.waitFor("id:native-assets-account");
  await app.waitFor("text:Native test wallet");
  await app.waitFor("id:extension-action-account-check-balance");
  await app.back();
  await app.waitUntil(
    () => app.accessibility("id:extension-action-allocation-currency")?.selected === true,
  );
  await app.waitFor("id:extension-action-allocation-account-0");
  await app.back();
  await app.waitFor("label:vs 2026-12-04: CNY +100.00");
  await app.waitFor("label:CNY 200.00");
  await app.press("label:Today");
  await app.press("label:Assets");
  await app.waitFor("label:vs 2026-12-04: CNY +100.00");

  if ((app.layout("id:extension-action-hero-year")?.y ?? -1) < 0) {
    await app.scroll("id:pane-assets", -600);
  }
  await app.press("id:extension-action-hero-year");
  await app.waitUntil(() => app.accessibility("id:asset-net-worth")?.label === "CNY 200.00");
  await app.press("id:extension-action-hero-year-to-date");
  await app.waitUntil(() => app.accessibility("id:asset-net-worth")?.label === "CNY 200.00");
  await app.press("id:extension-action-hero-week");
  await app.waitFor("label:vs 2026-12-04: CNY +100.00");

  // Unified net-worth history (estimated + recorded snapshots) is bundled in asset-overview.
  await app.press("id:extension-action-hero-full-history");
  await app.waitFor("id:native-asset-history");
  await app.press("label:History basis: Saved snapshots");
  await app.waitFor("id:native-snapshot-history");
  await app.back();
  // Back retains the allocation scroll position. The last tool may already be visible.
  const prices = "id:extension-action-tool-prices-and-rates";
  await app.waitFor(prices);
  const tool = app.layout(prices)!;
  const dock = app.layout("id:floating-dock-bar")!;
  if (tool.y + tool.height > dock.y) {
    await app.scroll("id:pane-assets", tool.y + tool.height - dock.y + 16);
  }
  expect(app.layout(prices)!.y + tool.height).toBeLessThan(dock.y);
  await app.press(prices);
  await app.waitFor("id:extension-control-section");
  await app.waitFor("id:native-valuation-rates");
  await app.press("id:extension-control-section-prices");
  await app.waitFor("text:Record a trade to see security prices.");
  await app.back();
  await app.waitFor("label:vs 2026-12-04: CNY +100.00");
}, 120000);
