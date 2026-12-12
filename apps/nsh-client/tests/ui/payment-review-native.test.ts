import { expect, open, test } from "nsh/test";

// Exercise the shared local receipt parser and the unified pending work group.
test("Payment receipt uses the compact native confirmation path", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("../..", {
      locale: "zh-CN",
      colorScheme,
      width: colorScheme === "light" ? 390 : 360,
      height: colorScheme === "light" ? 844 : 640,
      reducedMotion: true,
      network: {},
      host: { params: { testMode: true } },
    });
    const day = new Date();
    const date = `${day.getFullYear()}-${String(day.getMonth() + 1).padStart(2, "0")}-${String(day.getDate()).padStart(2, "0")}`;
    await app.waitFor("id:native-today-overview");
    await app.host.send("share.received", {
      text: `微信支付\n交易类型：商户消费\n交易状态：支付成功\n支付时间：${date} 12:10:03\n实付金额：¥38.50\n交易单号：receipt-visual-001\n交易对方：示例餐厅\n支付方式：零钱`,
      files: [],
    });
    await app.waitFor("id:extension-action-review-receipts");
    await app.press("label:记录");
    await app.waitFor("text:待确认 · 1 项");
    await app.screenshot(`.nsh/payment-pending-${colorScheme}.png`);
    await app.press("id:extension-action-review-receipts");
    await app.waitFor("text:确认记账");
    await app.waitFor("id:import-row-0");
    expect(app.shows("text:全部 1")).toBe(false);
    expect(app.layout("id:import-summary")?.clipped).toBe(false);
    await app.screenshot(`.nsh/payment-review-${colorScheme}.png`);
    await app.press("id:import-summary >> text:选择付款账户");
    await app.waitFor("task-sheet >> label:账户名称");
    await app.type("task-sheet >> label:账户名称", "零钱");
    await app.press("task-sheet >> text:使用此账户");
    await app.waitFor("id:import-summary >> text:确认记账");
    await app.waitFor("text:/→ 零钱/");
    await app.screenshot(`.nsh/payment-ready-${colorScheme}.png`);
    await app.press("id:import-summary >> text:确认记账");
    await app.waitFor("text:已记账 1 笔");
    await app.waitFor("text:记账结果");
    await app.waitFor("text:/示例餐厅 · /");
    expect(app.shows("text:payment-receipts.txt")).toBe(false);
    await app.press("text:撤销记账");
    await app.waitFor("id:extension-action-review-receipts");
  }
}, 120000);
