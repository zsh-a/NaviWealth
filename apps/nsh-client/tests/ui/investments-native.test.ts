import { expect, open, test } from "nsh/test";
import { chartFrame } from "./chart-frame";

test("原地核对提醒，关闭系统通知并在列表撤销删除", async () => {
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
  await app.screenshot(".nsh/reminders-empty.png");
  await tap("id:reminder-new");
  await app.waitFor("id:reminder-offer-0");
  await app.screenshot(".nsh/reminder-offers.png");
  await tap("text:工资到账");
  await app.waitFor("text:/^一旦今天有工资收入$/");
  await app.screenshot(".nsh/reminder-card.png");
  await tap("task-sheet >> text:系统通知");
  await tap("id:reminder-confirm");
  await app.waitFor("text:提醒已开启");
  await app.waitFor("id:reminder-preview", { state: "gone" });
  await app.waitFor("text:监测中");
  await tap("id:reminder-row");
  await app.waitFor("task-sheet >> text:暂停");
  await app.screenshot(".nsh/reminder-list.png");
  await tap("task-sheet >> text:删除");
  await app.waitFor("text:提醒已删除");
  await tap("task-sheet >> text:撤销");
  await app.waitFor("id:reminder-row");
  await app.back();
  await app.waitFor("task-sheet", { state: "gone" });
  await tap("id:extension-action-quick-expense");
  await app.waitFor("label:金额");
  await app.type("label:金额", "52.50");
  await tap("task-sheet >> text:保存账目");
  await app.waitFor("text:已记下支出");
  await tap("label:资产");
  await app.screenshot(".nsh/watch-empty.png");
  await tap("id:extension-action-asset-add");
  await tap("id:extension-action-watchlist");
  await app.waitFor("id:security-search");
  await app.waitFor("text:证券目录暂不可用");
  await tap("id:security-catalog-refresh");
  await app.waitFor("text:证券目录暂不可用");
  await app.screenshot(".nsh/security-catalog.png");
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
  await app.waitFor("id:price-inspector");
  await app.screenshot(".nsh/investment-holding.png");
  const stable = chartFrame(app, "id:price-inspector");
  await app.longPress("id:price-inspector");
  await app.waitFor("id:price-day");
  stable();
  await tap("id:extension-action-price-reset");
  await app.waitFor("id:price-day", { state: "gone" });
  stable();
  await tap("label:加入自选");
  await app.waitFor("label:移出自选");
  await tap("id:extension-action-holding-more");
  await tap("id:extension-action-investment-journal");
  await app.type("label:投资笔记", "下次财报后再复盘");
  await tap("text:保存笔记");
  await app.waitFor("text:下次财报后再复盘");
  await app.screenshot(".nsh/investment-note.png");
  await app.back();
  await app.waitFor("task-sheet", { state: "gone" });
  await tap("label:返回");
  await tap("id:extension-action-hero-full-history");
  await tap("id:extension-control-history-period-week");
  await tap("id:extension-control-analysis-performance");
  await app.waitFor("label:时间加权收益率");
  await app.screenshot(".nsh/investment-performance.png");
}, 120000);

test("资产分布进入独立分析页，转账和导入收进更多菜单", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "light",
    reducedMotion: false,
    clock: { time: Date.parse("2026-12-05T12:00:00Z") },
    storage: { "fixture.finance": "investment-bars" },
    network: {},
    host: { params: { testMode: true } },
  });
  const tap = async (id: string) => {
    await app.waitFor(id);
    await app.press(id);
  };
  const analysis = "id:extension-action-hero-full-history";
  const byMarket = "id:extension-control-allocation-mode-market";
  await tap("label:资产");
  await app.waitFor(analysis);
  expect(app.shows("id:asset-balance-sheet")).toBe(false);
  await app.wait(350);
  expect(app.shows("id:holdings >> text:/1,000 份/")).toBe(false);
  expect(app.shows("id:holdings >> text:/510300/")).toBe(false);
  await app.screenshot(".nsh/portfolio-summary.png");
  await tap("id:asset-display-unit");
  await app.waitFor("id:asset-unit-USD");
  expect(app.shows("id:asset-unit-HKD")).toBe(false);
  await app.wait(300);
  await app.screenshot(".nsh/portfolio-currency.png");
  await tap("id:asset-unit-USD");
  await app.waitFor("id:asset-display-unit >> text:USD");
  await app.waitFor("label:USD 727.71");
  await tap(analysis);
  await app.waitFor("id:extension-trend-readout >> text:US$727.71");
  await tap("id:extension-control-analysis-allocation");
  await app.waitFor("id:allocation-value >> text:US$727.71");
  await app.back();
  await app.waitFor("id:asset-display-unit >> text:USD");
  await tap("id:asset-display-unit");
  await tap("id:asset-unit-CNY");
  await app.waitFor("id:asset-display-unit >> text:CNY");
  await tap(analysis);
  await app.waitFor("id:native-asset-history");
  await tap("id:extension-control-analysis-allocation");
  await app.waitFor(byMarket);
  expect(app.accessibility(byMarket)?.selected).toBe(true);
  expect(app.shows("id:extension-control-allocation-mode-type")).toBe(false);
  expect(app.shows("id:native-asset-history")).toBe(false);
  await app.wait(350);
  await app.screenshot(".nsh/portfolio-analysis.png");
  await tap("id:extension-control-allocation-mode-member");
  await app.waitFor("text:/^QQQ · USD/");
  await app.screenshot(".nsh/portfolio-member.png");
  await app.back();
  await app.waitFor(byMarket, { state: "gone" });
  await tap("id:extension-action-hide-amounts");
  await app.waitFor(analysis, { state: "gone" });
  await tap("id:extension-action-show-amounts");
  await app.waitFor(analysis);
  await tap("id:extension-action-asset-tools");
  await app.waitFor("id:extension-action-tool-transfer");
  await app.waitFor("id:extension-action-tool-statement-import");
  await app.wait(350);
  await app.screenshot(".nsh/portfolio-tools.png");
}, 120000);

test("持仓排序和横滑指标联动，点击行情行仍进入标的详情", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "light",
    reducedMotion: false,
    clock: { time: Date.parse("2026-12-05T12:00:00Z") },
    storage: { "fixture.finance": "investment-bars" },
    network: {},
    host: { params: { testMode: true } },
  });
  const tap = async (id: string) => {
    await app.waitFor(id);
    await app.press(id);
  };
  await tap("label:资产");
  const value = "id:extension-control-holding-order-value";
  const gain = "id:extension-control-holding-order-gain";
  const first = "id:extension-action-holding-0";
  await app.waitFor(first + " >> text:沪深300ETF");
  await app.waitFor("id:holding-metrics-toggle");
  await app.wait(400);
  const second = "id:extension-action-holding-1";
  const toggle = "id:holding-metrics-toggle";
  const name = first + " >> text:沪深300ETF";
  const anchor = app.layout(name)!;
  const scrollPercent = () => Number.parseInt(app.accessibility(toggle)?.value ?? "", 10);
  // Slow releases keep the exact partial offset. Resume from a different row.
  await app.dragAndHold(first, { x: -64, y: 2 });
  await app.wait(250);
  await app.drop();
  await app.wait(400);
  const partial = scrollPercent();
  // The scroll span now covers all ten columns rather than two panels.
  expect(partial > 0 && partial < 30).toBe(true);
  await app.dragAndHold(second, { x: -54, y: 0 });
  await app.wait(250);
  await app.drop();
  await app.wait(400);
  expect(scrollPercent() > partial && scrollPercent() < 90).toBe(true);
  await app.screenshot(".nsh/holding-continuous.png");
  await app.drag(first, { x: -155, y: 0 });
  await app.waitFor("label:查看持仓盈亏");
  await app.wait(300);
  expect(app.layout(name)!.x).toBe(anchor.x);
  // Native transforms move pixels, not the underlying layout boxes.
  expect(app.accessibility(first)?.label).toContain("最新价 · ¥4.38");
  expect(app.accessibility(second)?.label).toContain("总成本 · US$103.00");
  await app.screenshot(".nsh/holding-quotes.png");
  await tap(toggle);
  await app.waitFor("label:查看行情和成本");
  await app.waitUntil(() => scrollPercent() === 0);
  await app.wait(250);
  await tap(value);
  await app.waitFor(first + " >> text:QQQ");
  expect(app.shows(first + " >> text:1 股")).toBe(false);
  expect(app.accessibility(first)?.label).toContain("1 股");
  expect(app.shows(first + " >> text:/Invesco/")).toBe(false);
  await app.waitFor("label:持仓排序: 市值 · 升序");
  await app.wait(350);
  await app.screenshot(".nsh/holding-value-ascending.png");
  await tap(gain);
  await app.waitFor(first + " >> text:沪深300ETF");
  await app.waitFor("label:持仓排序: 浮盈 · 降序");
  await app.wait(350);
  await app.screenshot(".nsh/holding-gain-descending.png");
  await tap(toggle);
  await app.waitFor("label:查看持仓盈亏");
  await app.wait(300);
  await tap(second);
  await app.waitFor("id:native-assets-holding");
  expect(app.shows("text:Invesco QQQ Trust, Series 1")).toBe(false);
  await app.wait(350);
  expect(app.shows("id:price-toolbar")).toBe(false);
  expect(app.shows("text:/本期报价不足/")).toBe(false);
  await app.screenshot(".nsh/holding-us-detail.png");
  await tap("id:extension-action-holding-more");
  await tap("id:extension-action-price-sources");
  await app.waitFor("text:Invesco QQQ Trust, Series 1");
}, 120000);

test("标的图表切换保留走势区间和 K 线粒度", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "light",
    reducedMotion: false,
    clock: { time: Date.parse("2026-12-05T12:00:00Z") },
    storage: { "fixture.finance": "investment-bars" },
    network: {},
    host: { params: { testMode: true } },
  });
  const tap = async (id: string) => {
    await app.waitFor(id);
    await app.press(id);
  };
  const toggle = "id:extension-action-price-toggle";
  const weekly = "id:extension-control-price-mode-week";
  const seven = "id:extension-control-price-period-week";
  await tap("label:资产");
  await tap("id:extension-action-holding-0");
  await app.waitFor("id:price-bar");
  await app.waitFor("id:extension-action-holding-valuation-price >> text:/4\\.38/");
  await app.waitFor(toggle);
  const inspect = async (mode: string) => {
    const plot = "id:price-inspector";
    await app.waitFor(plot);
    const stable = chartFrame(app, plot);
    await app.longPress(plot);
    await app.waitFor("id:price-day");
    stable();
    await app.screenshot(`.nsh/price-inspected-${mode}.png`);
    if (mode === "line-week") {
      await app.drag(plot, { x: -app.layout(plot)!.width * 0.47, y: 0 });
      // The first observation is the comparison baseline. Keep its date and
      // price, but clear the prior change without inserting a placeholder.
      await app.waitUntil(() => app.accessibility("id:price-day")?.label === "2026-11-28");
      await app.waitFor("id:price-value >> text:/4\\.17/");
      expect(app.texts("id:price-change").join("")).toBe("");
      stable();
    }
    await tap("id:extension-action-price-reset");
    await app.waitFor("id:price-day", { state: "gone" });
    stable();
  };
  const height = app.layout("id:price-toolbar")?.height;
  // The manual mark is 4.38. All chart modes follow the 4.42 snapshot.
  const marketPrice = "id:price-value >> text:/4\\.42/";
  await app.waitFor(marketPrice);
  await app.screenshot(".nsh/price-daily.png");
  await inspect("daily");
  // A candle drag pans; a long press reads. A new granularity clears the old reading.
  const plot = "id:price-inspector";
  await app.drag(plot, { x: 60, y: 0 });
  expect(app.shows("id:price-day")).toBe(false);
  await app.longPress(plot);
  await app.waitFor("id:price-day");
  await tap(weekly);
  await app.waitFor("id:price-day", { state: "gone" });
  await app.waitUntil(() => app.accessibility(weekly)?.selected === true);
  await tap(toggle);
  await tap(seven);
  await app.waitUntil(() => app.accessibility(seven)?.selected === true);
  expect(app.shows(weekly)).toBe(false);
  expect(app.layout("id:price-toolbar")?.height).toBe(height);
  await app.wait(350);
  await app.waitFor(marketPrice);
  await app.screenshot(".nsh/price-line-week.png");
  await inspect("line-week");
  await tap(toggle);
  await app.waitUntil(() => app.accessibility(weekly)?.selected === true);
  expect(app.shows(seven)).toBe(false);
  await app.wait(350);
  await app.waitFor(marketPrice);
  await app.screenshot(".nsh/price-weekly.png");
  await inspect("weekly");
  const monthly = "id:extension-control-price-mode-month";
  await tap(monthly);
  await app.waitUntil(() => app.accessibility(monthly)?.selected === true);
  await app.wait(350);
  await app.waitFor(marketPrice);
  await inspect("monthly");
  await tap(toggle);
  await app.waitUntil(() => app.accessibility(seven)?.selected === true);
  expect(app.shows("id:extension-action-price-sources")).toBe(false);
  await tap("id:extension-action-holding-more");
  await tap("id:extension-action-price-sources");
  await app.waitFor("id:price-sources");
  await app.wait(450);
  await app.waitFor("text:/腾讯行情 · 暂定/");
  await app.screenshot(".nsh/price-sources-sheet.png");
  await tap("id:extension-action-close-price-sources");
  await app.waitFor("id:price-sources", { state: "gone" });
  expect(app.accessibility(seven)?.selected).toBe(true);
}, 120000);
