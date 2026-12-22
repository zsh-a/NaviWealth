import { expect, open, test } from "nsh/test";

test("一句话选好提醒，触发一次，暂停和删除都能撤回", async () => {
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
  await tap("text:仅应用内");
  await app.waitFor("text:发系统通知");
  await tap("id:reminder-confirm");
  await app.waitFor("text:提醒已开启");
  await tap("text:全部提醒");
  await app.waitFor("text:留意中");
  await tap("id:reminder-row");
  await app.waitFor("task-sheet >> text:暂停");
  await app.screenshot(".nsh/reminder-list.png");
  await tap("task-sheet >> text:删除");
  await app.waitFor("text:提醒已删除");
  await tap("task-sheet >> text:撤销");
  await app.waitFor("id:reminder-row");
  await app.back();
  await app.waitFor("task-sheet", { state: "gone" });
  await app.back();
  await tap("id:extension-action-quick-expense");
  await app.waitFor("label:金额");
  await app.type("label:金额", "52.50");
  await tap("task-sheet >> text:保存账目");
  await app.waitFor("text:已记下支出");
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
  await tap("id:extension-action-holding-more");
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
