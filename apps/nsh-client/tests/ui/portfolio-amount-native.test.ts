import { expect, open, test } from "nsh/test";

test("A large payment keeps its sign and exact cents from review to assets", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    clock: { time: Date.parse("2026-12-05T12:30:00Z") },
    colorScheme: "light",
    reducedMotion: false,
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("id:native-today-overview");
  const amount = "1,284,567,890.05";
  await app.host.send("share.received", {
    text: "微信支付\n交易类型：商户消费\n交易状态：支付成功\n支付时间：2026-12-05 12:10:43\n实付金额：¥1284567890.05\n交易单号：large-001\n交易对方：示例商户\n支付方式：零钱",
    files: [],
  });
  await app.waitFor("id:extension-action-review-receipts");
  await app.press("id:extension-action-review-receipts");
  await app.waitFor("task-sheet >> label:账户名称");
  await app.type("task-sheet >> label:账户名称", "日常钱包");
  await app.press("task-sheet >> text:使用此账户");
  await app.waitFor("id:import-summary >> text:确认记账");
  await app.waitFor("task-sheet", { state: "gone" });
  await app.screenshot(".nsh/large-review.png");
  await app.press("id:import-summary >> text:确认记账");
  await app.waitFor("text:已记账 1 笔");
  await app.press("text:完成");
  await app.waitFor("id:today-spending");
  await app.screenshot(".nsh/large-today.png");
  await app.press("label:资产");
  await app.waitFor("label:CNY −" + amount);
  await app.waitFor("id:extension-action-account-0");
  await app.waitFor("id:today-spending", { state: "gone" });
  await app.screenshot(".nsh/large-assets.png");
  // A scroll ancestor marks every descendant clipped, even in the
  // viewport. Check the exact text run and its single-line height.
  const total = app.layout("id:asset-net-worth >> text:−¥" + amount);
  expect(!!total && !total.hidden && total.height > 0 && total.height < 60).toBe(true);
  expect(app.shows("id:extension-action-account-0 >> text:−¥" + amount)).toBe(true);
}, 90000);
