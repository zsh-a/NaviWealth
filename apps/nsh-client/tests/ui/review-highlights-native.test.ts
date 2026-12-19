import { expect, open, test } from "nsh/test";
import { choosePeriod } from "./review-flow";

test("Review combines the actual leaders and opens the highlighted category", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    clock: { time: Date.parse("2026-12-05T12:30:00Z") },
    colorScheme: "dark",
    reducedMotion: true,
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("id:native-today-overview");
  const payments = [
    ["12-04", "本周午餐", "300"],
    ["11-27", "上周午餐", "100"],
    ["11-20", "前周午餐", "95"],
    ["12-04", "本周购物", "60"],
    ["11-27", "上周购物", "50"],
    ["11-20", "前周购物", "10"],
  ];
  for (const [i, [day, merchant, amount]] of payments.entries()) {
    await app.host.send("share.received", {
      text: `微信支付\n交易类型：商户消费\n交易状态：支付成功\n支付时间：2026-${day} 12:00:00\n实付金额：¥${amount}.00\n交易单号：compare-${i}\n交易对方：${merchant}\n支付方式：零钱`,
      files: [],
    });
  }
  await app.waitFor("text:待核对 · 6 张凭证");
  await app.press("id:extension-action-review-receipts");
  await app.waitFor("id:import-summary >> text:选择付款账户");
  await app.press("id:import-summary >> text:选择付款账户");
  await app.waitFor("task-sheet >> label:账户名称");
  await app.type("task-sheet >> label:账户名称", "微信钱包");
  await app.press("task-sheet >> text:使用此账户");
  for (const [, merchant] of payments.slice(0, 3)) {
    await app.waitFor("text:" + merchant);
    await app.press("text:" + merchant);
    await app.waitFor("task-sheet >> text:餐饮");
    await app.press("task-sheet >> text:餐饮");
    await app.press("task-sheet >> label:关闭");
    await app.waitFor("task-sheet", { state: "gone" });
  }
  await app.press("id:import-summary >> text:确认记账 6 笔");
  await app.waitFor("text:已记账 6 笔");
  await app.press("text:完成");
  await app.waitFor("label:回顾");
  await app.press("label:回顾");
  const top = "id:extension-action-highlight-top-category";
  const rise = "id:extension-action-highlight-rising-category";
  await choosePeriod(app, "本周");
  await app.waitFor(top + " >> text:/.*200.00/");
  expect(app.shows(rise)).toBe(false);
  await app.screenshot(".nsh/review-combined.png");
  await app.waitFor("text:支出较上周同期多 ¥210.00");
  await app.waitFor("text:同为 2 笔 · 笔均 ¥75.00 → ¥180.00");
  await app.press("id:extension-action-explain-spending");
  await app.waitFor("text:2 笔 · 笔均 ¥180.00");
  await app.waitFor("text:上期 2 笔 · 笔均 ¥75.00");
  await app.waitFor("text:上期未出现的商户");
  await app.screenshot(".nsh/review-explanation.png");
  await app.press("id:extension-action-story-category");
  await app.waitFor("text:本周午餐");
  expect(app.shows("text:本周购物")).toBe(false);
  await app.back();
  await app.waitFor("id:extension-action-explain-spending");
  if (app.shows("text:上期未出现的商户")) {
    await app.press("id:extension-action-explain-spending");
  }
  await app.press(top);
  await app.waitFor("text:本周午餐");
  expect(app.shows("text:本周购物")).toBe(false);
  await app.back();
  await choosePeriod(app, "上周");
  await app.waitFor(rise + " >> text:/.*40.00/");
  await app.screenshot(".nsh/review-separate.png");
  await app.press(rise);
  await app.waitFor("text:上周购物");
  expect(app.shows("text:上周午餐")).toBe(false);
}, 120000);
