import { expect, open, test } from "nsh/test";

test("按已确认的账目触发提醒，移除后今天不再显示", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "light",
    reducedMotion: true,
    clock: { time: Date.parse("2026-12-05T12:00:00Z") },
    network: {},
    host: { params: { testMode: true } },
  });
  const tap = async (selector: string) => {
    await app.waitFor(selector);
    await app.press(selector);
  };
  await tap("id:extension-action-alerts");
  await tap("text:新建提醒");
  await tap("text:本月支出 · 元");
  await app.waitFor("label:阈值");
  await app.type("label:阈值", "50");
  await app.screenshot(".nsh/alert-edit.png");
  await tap("text:保存提醒");
  await app.waitFor("text:/监测中/");
  await app.back();
  await app.waitFor("task-sheet", { state: "gone" });
  await tap("id:extension-action-quick-expense");
  await app.waitFor("label:金额");
  await app.type("label:金额", "52.50");
  await tap("task-sheet >> text:保存账目");
  await app.waitFor("text:已记下支出");
  await tap("id:extension-action-triggered-alerts");
  await app.waitFor("text:/已触发 2026-12-05/");
  await app.screenshot(".nsh/alert-fired.png");
  await tap("text:移除提醒");
  await app.back();
  await app.waitFor("task-sheet", { state: "gone" });
  expect(app.shows("id:extension-action-triggered-alerts")).toBe(false);
  await tap("label:资产");
  await tap("id:extension-control-asset-group-investments");
  await tap("id:extension-action-watchlist");
  await app.waitFor("text:加入自选");
  await app.screenshot(".nsh/watch-empty.png");
  await tap("text:加入自选");
  await app.waitFor("id:security-search");
}, 120000);

test("从持仓加入自选并记录投资笔记", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "light",
    reducedMotion: true,
    clock: { time: Date.parse("2026-12-05T12:00:00Z") },
    storage: { "fixture.finance": "investments" },
    network: {},
    host: { params: { testMode: true } },
  });
  const tap = async (selector: string) => {
    await app.waitFor(selector);
    await app.press(selector);
  };
  await tap("label:资产");
  await tap("id:extension-action-holding-0");
  await app.waitFor("id:extension-sparkline");
  await app.screenshot(".nsh/investment-holding.png");
  await tap("id:extension-action-holding-price-history");
  await app.waitFor("id:price-inspector");
  await app.longPress("id:price-inspector");
  await app.waitFor("id:chart-anchor");
  const anchor = app.accessibility("id:chart-anchor")?.label;
  await tap("id:extension-action-price-next");
  await app.waitFor("id:chart-difference");
  expect(app.accessibility("id:chart-anchor")?.label).toBe(anchor);
  await app.screenshot(".nsh/price-range.png");
  await tap("id:extension-action-chart-range");
  await app.waitFor("id:chart-anchor", { state: "gone" });
  await tap("label:返回");
  await app.waitFor("id:native-assets-holding");
  await tap("id:extension-action-investment-journal");
  await tap("text:加入自选");
  await app.waitFor("text:移出自选");
  await app.type("label:投资笔记", "下次财报后再复盘");
  await tap("text:保存笔记");
  await app.waitFor("text:照片");
  await app.screenshot(".nsh/investment-note.png");
  await app.back();
  await app.waitFor("task-sheet", { state: "gone" });
  await tap("label:返回");
  await tap("id:extension-control-asset-group-investments");
  await tap("id:extension-action-watchlist");
  await tap("task-sheet >> text:/沪深300ETF/");
  await app.waitFor("id:native-assets-holding");
  await tap("label:返回");
  await tap("id:extension-action-hero-full-history");
  await tap("id:extension-control-history-period-week");
  await tap("id:extension-action-history-breakdown");
  await app.waitFor("text:证券组合表现");
  await app.screenshot(".nsh/investment-performance.png");
}, 120000);
