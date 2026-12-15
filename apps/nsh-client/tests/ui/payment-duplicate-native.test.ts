import { expect, open, test } from "nsh/test";

test("Cross-channel payment review keeps the original and removes only the duplicate receipt", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "dark",
    reducedMotion: true,
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("id:native-today-overview");
  const share = async (text: string) => app.host.send("share.received", { text, files: [] });
  await share(
    "微信支付\n交易类型：商户消费\n交易状态：支付成功\n支付时间：2026-12-05 12:10:43\n实付金额：¥38.50\n交易单号：cross-001\n交易对方：示例餐厅\n支付方式：零钱",
  );
  await app.waitFor("id:extension-action-review-receipts");
  await share(
    "银行短信\n银行：招商银行\n卡种：信用卡\n尾号：1234\n交易类型：消费\n交易时间：2026-12-05 12:10:00\n实付金额：¥38.50\n凭证编号：sms-00000000000000000000000000000001",
  );
  await app.press("label:记录");
  await app.waitFor("text:待确认 · 2 项");
  await app.press("id:extension-action-review-receipts");
  const link = async (name: string) => {
    await app.waitFor("id:import-summary >> text:选择付款账户");
    await app.press("id:import-summary >> text:选择付款账户");
    await app.waitFor("task-sheet >> label:账户名称");
    await app.type("task-sheet >> label:账户名称", name);
    await app.press("task-sheet >> text:使用此账户");
  };
  await link("微信钱包");
  await app.waitFor("id:import-summary >> text:确认记账");
  await app.press("id:import-summary >> text:确认记账");
  await app.waitFor("text:撤销记账");
  // The first receipt's Undo toast can cover the next account action on Android.
  await app.waitFor("text:撤销记账", { state: "gone", timeout: 9000 });
  await link("招商信用卡");
  await app.waitFor("id:import-summary >> text:核对疑似重复");
  await app.press("id:import-summary >> text:核对疑似重复");
  await app.waitFor("task-sheet >> text:示例餐厅");
  await app.waitFor("task-sheet >> text:金额相同，时间相差不超过 2 分钟，账户不同");
  await app.screenshot(".nsh/payment-duplicate.png");
  await app.press("task-sheet >> text:已记过，移出");
  await app.waitFor("text:已移出这张凭证，账本未变");
  expect(app.shows("id:extension-action-review-receipts")).toBe(false);
  await app.press("text:撤销");
  await app.waitFor("id:extension-action-review-receipts");
}, 90000);
