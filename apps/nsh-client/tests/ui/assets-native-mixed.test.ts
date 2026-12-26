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
  expect(app.shows("id:extension-action-liquid-cash")).toBe(false);
  expect(app.texts().some((text) => text.includes("200.00"))).toBe(false);
  await app.waitFor("text:Native test wallet");
  await app.press("id:extension-action-show-amounts");
  // Two distinct dates expose the interactive chart directly.
  await app.waitFor("id:extension-sparkline");
  await app.waitFor("id:trend-inspector");
  const stable = chartFrame(app, "id:trend-inspector");
  const stableHeader = chartFrame(app, "id:asset-list");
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
  await app.waitFor("id:asset-list >> text:Current accounts");
  await app.waitFor("id:extension-action-liquid-cash");
  await app.waitFor("id:asset-list >> text:Native test wallet");
  stableHeader();
  await app.press("id:extension-action-hero-full-history");
  await app.waitFor("id:native-asset-history");
  const historyDay = async (date: string, amount: string) => {
    await app.waitUntil(() => app.accessibility("id:trend-date")?.label === date);
    await app.waitUntil(() => app.accessibility("id:extension-trend-readout")?.label === amount);
  };
  await historyDay("2026-12-04", "CNY 100.00");
  const historyStable = chartFrame(app, "id:trend-inspector");
  expect(app.accessibility("id:extension-control-history-period-month")?.selected).toBe(true);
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
  expect(app.shows("id:native-assets-allocation")).toBe(false);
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

  await app.waitFor("id:extension-action-hero-full-history");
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

test("The allocation ring keeps a six-digit total and its cents at large text", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    platform: "android",
    width: 320,
    height: 760,
    fontScale: 1.3,
    reducedMotion: true,
    network: {},
    clock: { time: Date.parse("2026-12-05T12:30:00Z") },
    storage: { "fixture.finance": "investments" },
    host: { params: { testMode: true } },
  });
  const tap = async (selector: string) => {
    await app.waitFor(selector);
    await app.press(selector);
  };
  await tap("label:资产");
  await tap("id:extension-action-asset-add");
  await tap("id:extension-action-tool-create-account");
  await app.waitFor("task-sheet >> label:账户名称");
  await app.type("task-sheet >> label:账户名称", "日常账户");
  await app.type("task-sheet >> label:当前余额", "123456.78");
  await tap("task-sheet >> text:创建账户");
  await app.waitFor("label:CNY 127,836.78");
  await tap("id:extension-action-hero-full-history");
  await tap("id:extension-control-analysis-allocation");

  const ring = "id:allocation-ring";
  const metric = "id:allocation-value";
  await app.waitFor(ring);
  const stable = chartFrame(app, ring);
  const amount = async (value: string) => {
    await app.waitFor(`${metric} >> text:¥${value}`);
    expect(app.accessibility(metric)?.label).toBe(`CNY ${value}`);
    // An ellipsized label still reports its original string. The readout must
    // fit one line of the smaller type, not the clipped 42 pt lead line.
    const box = app.layout(metric)!;
    expect(box.height).toBeGreaterThan(0);
    expect(box.height).toBeLessThan(40);
    stable();
  };
  await amount("127,836.78");
  const diameter = app.layout(ring)!.width;
  await app.press(ring, { position: { x: diameter - 17, y: diameter / 2 } });
  await app.waitUntil(() => app.accessibility("id:allocation-slice-0")?.selected === true);
  await amount("123,456.78");
  await tap(ring);
  await amount("127,836.78");
  await tap("id:allocation-slice-1");
  await amount("4,380.00");
});

async function openShortfall(narrow = false) {
  const app = await open("../..", {
    locale: "zh-CN",
    clock: { time: Date.parse("2027-01-01T10:00:00Z") },
    platform: "android",
    width: narrow ? 360 : 390,
    height: narrow ? 820 : 856,
    colorScheme: narrow ? "dark" : "light",
    fontScale: narrow ? 1.15 : 1,
    reducedMotion: true,
    network: {},
    storage: { "fixture.finance": "cash-flow" },
    host: { params: { testMode: true } },
  });
  const tap = async (selector: string) => {
    await app.waitFor(selector);
    await app.press(selector);
  };
  const action = (s: string) => "id:extension-action-" + s;
  const amount = async (v: string) => app.waitFor("id:forecast-amount >> text:" + v);
  await tap("id:today-suggestion >> text:工资卡预计缺 ¥1,000.00");
  await app.waitFor("id:native-assets-forecast");
  return { app, tap, action, amount };
}

test("Cash forecast links Today's gap to its funding account and includes payday only on its date", async () => {
  const { app, tap, action, amount } = await openShortfall(true);
  await amount("−¥1,000.00");
  await app.waitFor("text:上日余额");
  await app.waitFor("text:¥500.00");
  await app.waitFor(action("flow-event-0") + " >> text:信用卡");
  expect(app.shows(action("flow-event-1"))).toBe(false);
  expect(app.shows("text:房租")).toBe(false);
  const stable = chartFrame(app, "id:trend-inspector");
  await tap(action("trend-reset"));
  await amount("¥5,000.00");
  await app.waitFor(action("flow-event-0") + " >> text:房租");
  await app.waitFor(action("flow-event-1") + " >> text:信用卡");
  await app.waitFor(action("flow-event-2") + " >> text:工资");
  expect(app.shows(action("flow-event-3"))).toBe(false);
  stable();
  await tap(action("flow-gap"));
  await amount("−¥1,000.00");
  await app.waitFor(action("trend-reset") + " >> text:回到期末");
  stable();
  await tap(action("trend-reset"));
  await amount("¥5,000.00");
  stable();
  await tap("id:extension-control-flow-days-7");
  await amount("−¥1,000.00");
  expect(app.shows(action("flow-event-2"))).toBe(false);
  // The last day is a real inspection, with a reset back to all payments.
  await tap(action("flow-gap"));
  await app.waitFor(action("flow-event-0") + " >> text:信用卡");
  await tap(action("trend-reset"));
  await app.waitFor(action("flow-event-0") + " >> text:房租");
  await tap("id:extension-control-flow-days-90");
  await amount("¥12,000.00");
  await app.waitFor(action("flow-event-3"));
  await tap(action("flow-choose"));
  await tap(action("flow-account-1"));
  await amount("¥6,000.00");
  expect(app.shows(action("flow-gap"))).toBe(false);
  // Following a reciprocal link returns to the same account and period.
  await tap(action("flow-fixed"));
  await app.waitFor("text:收付计划");
  await tap(action("open-forecast"));
  await amount("¥6,000.00");
  expect(app.accessibility("id:extension-control-flow-days-90")?.selected).toBe(true);
  await tap(action("flow-start"));
  await app.waitFor("id:native-assets-account");
  await tap(action("account-forecast"));
  await amount("¥6,000.00");
  expect(app.accessibility("id:extension-control-flow-days-90")?.selected).toBe(true);
  await app.back();
  await tap("label:资产");
  await tap(action("liquid-cash"));
  await app.waitFor(action("open-forecast") + " >> text:/工资卡 · /");
  await app.waitFor(action("manage-repayments") + " >> text:/信用卡 · /");
  await tap(action("open-forecast"));
  await amount("¥12,000.00");
  expect(app.accessibility("id:extension-control-flow-days-90")?.selected).toBe(true);
}, 120000);

test("A shortfall offers an editable incoming transfer and refreshes on save and undo", async () => {
  const { app, tap, action } = await openShortfall();
  const transfer = action("flow-transfer") + " >> text:记录转入";
  const deficit = "id:forecast-amount >> text:−¥1,000.00";
  await app.waitFor(deficit);
  await tap(transfer);
  await app.waitFor("task-sheet >> text:备用金");
  await app.waitFor("task-sheet >> text:工资卡");
  expect(app.value("label:金额")).toBe("1000.00");
  await app.back();
  await app.waitFor("task-sheet", { state: "gone" });
  await app.waitFor(deficit);
  await tap(transfer);
  await tap("task-sheet >> text:保存转账");
  await app.waitFor("text:已记录转账");
  await app.waitFor("id:forecast-amount >> text:¥0.00");
  expect(app.shows(transfer)).toBe(false);
  await tap("text:撤销");
  await app.waitFor(deficit);
  await app.waitFor(transfer);
}, 120000);

test("Unassigned rent can be reassigned, given a final date, then skipped without posting", async () => {
  const { app, tap, action, amount } = await openShortfall();
  const edit = async (id: string) => {
    await tap(action(id) + " >> text:房租");
    await app.waitFor("id:plan-editor");
  };
  const save = async () => {
    await tap(action("save-plan"));
    await app.waitFor("id:plan-editor", { state: "gone" });
  };
  await tap(action("trend-reset"));
  await edit("flow-event-0");
  await tap(action("funding"));
  await tap(action("unassigned"));
  await save();
  await amount("¥7,500.00");
  await tap(action("flow-unassigned"));
  await edit("unassigned-event-0");
  await tap(action("funding"));
  await tap("id:plan-editor >> text:工资卡");
  await tap(action("plan-end"));
  await tap(action("confirm-bill-date"));
  await save();
  await amount("¥5,000.00");
  expect(app.shows(action("flow-unassigned"))).toBe(false);
  await tap("id:extension-control-flow-days-90");
  await amount("¥17,000.00");
  await edit("flow-event-0");
  await tap(action("advance"));
  await app.waitFor(action("save-plan") + " >> text:确认结束计划");
  await save();
  await amount("¥19,500.00");
  expect(app.shows("text:房租")).toBe(false);
  await app.waitFor(action("flow-start") + " >> text:¥3,000.00");
}, 120000);
