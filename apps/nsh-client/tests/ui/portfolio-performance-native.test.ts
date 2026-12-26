import { expect, open, test } from "nsh/test";
import { chartFrame } from "./chart-frame";

async function portfolio(fixture: string) {
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "light",
    reducedMotion: true,
    clock: { time: Date.parse("2026-12-05T12:00:00Z") },
    network: {},
    storage: { "fixture.finance": fixture },
    host: { params: { testMode: true } },
  });
  const tap = async (id: string) => {
    await app.waitFor(id);
    await app.press(id);
  };
  await tap("label:资产");
  return { app, tap };
}

test("Contributions and daily profit", async () => {
  const { app, tap } = await portfolio("investments");
  await tap("id:extension-action-hero-full-history");
  await tap("id:extension-control-history-period-week");
  await tap("id:extension-control-analysis-performance");
  await app.waitFor("id:extension-action-returns-impact");
  await app.wait(350);
  await app.waitFor("label:时间加权收益率");
  expect(app.shows("text:期末集中度")).toBe(false);
  await app.waitFor("text:区间盈亏（含汇率）");
  const stable = chartFrame(app, "id:trend-inspector");
  await app.screenshot(".nsh/returns.png");
  await tap("id:extension-control-analysis-trend");
  await app.waitFor("id:trend-inspector");
  // The week spans Nov 28 to Dec 5. Drag from the center to Dec 1,
  // three of the seven intervals in, regardless of viewport width.
  const trend = app.layout("id:trend-inspector")!;
  await app.drag("id:trend-inspector", { x: trend.width * (3 / 7 - 0.5), y: 0 });
  await app.waitFor("id:extension-action-trend-reset");
  await tap("id:extension-control-analysis-performance");
  await app.waitFor("id:extension-action-performance-latest");
  await app.waitFor("text:截至 2026年12月1日");
  await app.waitFor("text:+¥30.00");
  stable();
  await app.screenshot(".nsh/returns-historical.png");
  await tap("id:extension-action-performance-latest");
  await app.waitFor("id:extension-action-performance-latest", { state: "gone" });
  await app.waitFor("label:时间加权收益率");
  const annualized = "text:资金加权年化收益率";
  expect(app.shows(annualized)).toBe(false);
  await tap("id:extension-action-performance-details");
  await app.waitFor(annualized);
  await app.waitFor("text:+¥180.00");
  stable();
  expect(app.shows("text:期末集中度")).toBe(false);
  await tap("id:extension-action-performance-help");
  // A single holding following the portfolio exactly is not its own benchmark.
  expect(app.shows("text:/同期单价涨跌/")).toBe(false);
  await tap("id:extension-action-performance-details");
  await tap("id:extension-action-returns-impact");
  await app.waitFor("text:沪深300ETF");
  expect(app.shows("text:期末集中度")).toBe(false);
  await app.screenshot(".nsh/contributors.png");
  await tap("id:extension-action-returns-days");
  await app.waitFor("id:profit-selected");
  const start = app.layout("id:extension-action-profit-2026-11-29")!;
  const end = "id:extension-action-profit-2026-12-05";
  expect(app.layout(end)!.y).toBe(start.y);
  const width = app.layout(end)!.width;
  await tap("id:extension-action-profit-2026-12-04");
  await app.waitFor("text:12月4日");
  expect(app.layout(end)!.width).toBe(width);
  expect(app.layout("id:profit-selected")!.y).toBeLessThan(start.y);
  await app.screenshot(".nsh/profit.png");
  const month = "id:extension-control-history-period-month";
  await tap(month);
  await app.waitUntil(() => app.accessibility(month)?.selected === true);
  await tap("id:extension-control-analysis-trend");
  await app.waitUntil(() => app.accessibility(month)?.selected === true);
}, 150000);

test("Allocation target validation and drift", async () => {
  const { app, tap } = await portfolio("investment-bars");
  await tap("id:extension-action-hero-full-history");
  await tap("id:extension-control-analysis-allocation");
  const ring = "id:allocation-ring";
  await app.waitFor(ring);
  expect(app.shows("id:targets")).toBe(false);
  await app.screenshot(".nsh/allocation.png");
  const row = "id:allocation-slice-0";
  await app.press(ring, { position: { x: 219, y: 118 } });
  await app.waitUntil(() => app.accessibility(row)?.selected === true);
  await app.screenshot(".nsh/allocation-selected.png");
  await tap(row);
  await app.waitUntil(() => app.accessibility(row)?.selected === false);
  await tap("id:allocation-slice-1");
  await app.waitUntil(() => app.accessibility("id:allocation-slice-1")?.selected === true);
  await tap("id:extension-action-history-more");
  await tap("id:extension-action-target-edit");
  await app.waitFor("id:target-cn_a");
  const weight = "id:target-us_stock";
  await app.type("id:target-cn_a", "80");
  await app.waitFor("text:剩余可分配 20%");
  await app.type(weight, "25");
  await app.waitFor("text:目标合计不能超过 100%");
  await app.clear(weight);
  await app.type(weight, "20");
  await tap("id:extension-action-target-save");
  await app.waitFor("text:/目标 80%/");
  await app.waitFor("text:/目标 20%/");
  expect(app.shows("id:targets")).toBe(false);
  expect(app.count("text:A 股")).toBe(1);
  await app.screenshot(".nsh/targets.png");
  await tap("id:extension-control-analysis-trend");
  await tap("id:extension-control-analysis-allocation");
  await app.waitUntil(() => app.accessibility("id:allocation-slice-1")?.selected === true);
  await tap("id:extension-control-allocation-mode-member");
  await tap("id:extension-action-history-more");
  await tap("id:extension-action-target-edit");
  await tap("id:extension-action-target-dimension-market");
  await app.waitFor("id:target-cn_a");
  await app.back();
  await app.waitFor("task-sheet", { state: "gone" });
  await app.back();
  await tap("id:extension-action-hero-full-history");
  await tap("id:extension-control-analysis-allocation");
  await app.waitFor("text:/目标 80%/");
}, 150000);

test("The selected movement convention follows the holding chart", async () => {
  const { app, tap } = await portfolio("investment-bars");
  const menu = "id:extension-action-asset-tools";
  const change = "id:extension-action-change-convention";
  for (const label of ["切换为绿涨红跌", "切换为单色涨跌"]) {
    await tap(menu);
    await app.waitFor(`text:${label}`);
    await tap(change);
    await app.waitFor(change, { state: "gone" });
  }
  await app.screenshot(".nsh/assets-overview.png");
  await app.wait(350);
  await tap("id:extension-action-holding-0");
  await app.waitFor("id:price-bar");
  await app.waitFor("id:price-inspector");
  await app.screenshot(".nsh/price-mono.png");
  await app.back();
  await tap(menu);
  await app.waitFor("text:切换为红涨绿跌");
}, 150000);
