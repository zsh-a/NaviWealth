import { expect, open, test } from "nsh/test";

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
  await tap("id:extension-action-performance");
  await app.waitFor("id:extension-control-returns-impact");
  await app.scroll("id:native-asset-history", 490);
  await app.wait(350);
  await app.waitFor("text:时间加权收益率");
  await app.screenshot(".nsh/returns.png");
  const annualized = "text:资金加权年化收益率";
  expect(app.shows(annualized)).toBe(false);
  await tap("id:extension-action-performance-details");
  await app.waitFor(annualized);
  await tap("id:extension-action-performance-details");
  await tap("id:extension-control-returns-impact");
  await app.waitFor("text:期末集中度");
  await app.screenshot(".nsh/contributors.png");
  await tap("id:extension-control-returns-days");
  await app.waitFor("id:profit-selected");
  await tap("id:extension-action-profit-2026-12-04");
  await app.waitFor("text:12月4日");
  await app.screenshot(".nsh/profit.png");
}, 150000);

test("Allocation target validation and drift", async () => {
  const { app, tap } = await portfolio("investment-bars");
  await tap("id:extension-action-asset-analysis");
  await app.waitFor("id:extension-action-targets");
  await app.scroll("id:pane-assets", 490);
  await app.wait(350);
  await tap("id:extension-action-targets");
  await tap("id:extension-action-target-edit");
  await app.waitFor("id:target-cn_a");
  const weight = "id:target-us_stock";
  await app.type("id:target-cn_a", "80");
  await app.type(weight, "25");
  await tap("id:extension-action-target-save");
  await app.waitFor("text:目标合计不能超过 100%");
  await app.clear(weight);
  await app.type(weight, "20");
  await tap("id:extension-action-target-save");
  await app.waitFor("text:/目标 80.0%/");
  await app.waitFor("text:/目标 20.0%/");
  await app.screenshot(".nsh/targets.png");
  await tap("id:extension-action-targets");
  await tap("id:extension-action-targets");
  await app.waitFor("text:/目标 80.0%/");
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
  await app.scroll("id:pane-assets", 360);
  await app.wait(350);
  await tap("id:extension-action-holding-0");
  await app.waitFor("id:price-bar");
  await app.waitFor("id:price-inspector");
  await app.screenshot(".nsh/price-mono.png");
  await app.back();
  await tap(menu);
  await app.waitFor("text:切换为红涨绿跌");
}, 150000);
