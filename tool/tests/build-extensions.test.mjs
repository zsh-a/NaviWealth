import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { checkPackage, inspectPackage, nativeExports, signPackage } from "../build-native-extension.mjs";

test("native package exports follow declared capabilities", () => {
  assert.deepEqual(nativeExports({slots:[]}), []);
  assert.deepEqual(nativeExports({
    slots:["extension-page","today-cards","today-suggestions","settings","record-details"],
    permissions:["publish-facts"],
    import_committed:true,
    tools:[{}], subscriptions:["app-foreground"], services:[{}],
    importer:{}, statement_enricher:true,
  }), ["Page","Contribution","parseStatement","enrichStatement","readFacts","readSuggestions","onImportCommitted","assistantTool","onForegroundEvent","callService"]);
  assert.deepEqual(nativeExports({slots:["today-suggestions"]}), ["readSuggestions"]);
  assert.deepEqual(nativeExports({slots:["settings"], integration:{}}), ["Contribution","integrationTask"]);
});

async function nativeHandler(name) {
  const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");
  const bytes = readFileSync(new URL(`../../crates/navi-extensions/examples/${name}.nshpkg`, import.meta.url));
  const roots = JSON.parse(read("crates/navi-extensions/examples/roots.json"));
  const pkg = inspectPackage(bytes, roots[name]);
  return {
    module: await import(`data:text/javascript,${encodeURIComponent(pkg.script)}`),
    read,
  };
}

test("native statement parser retains exact CSV decoding and independent sample", async () => {
  const { module, read } = await nativeHandler("statement-importers");
  const sample = JSON.parse(read("extensions/statement-importers/tests/ccb-sample.json"));
  assert.deepEqual(module.parseStatement(sample.file), sample.expected);
  const report = module.parseStatement({
    name: "ccb-statement.csv",
    text: read("crates/navi-extensions/examples/ccb-statement.csv"),
  });
  assert.equal(report.candidate_count, 6);
  assert.equal(report.rows.length, 5);
  assert.deepEqual(report.issues, [{ line: 7, code: "ignored-status" }]);
  assert.equal(report.rows.reduce((sum, row) => sum + BigInt(row.amount_minor), 0n), 1119672n);
  assert.equal(report.rows[0].reference, "b1");
  assert.equal(report.source, "ccb");
  const parse = (text) => module.parseStatement({name:"statement.csv", text});
  assert.equal(parse("交易日期,摘要,支出金额\n2026-12-01,普通消费,2.00").source, "generic");
  assert.equal(parse(sample.file.text.replace("42.13", "42.001")).issues[0].code, "invalid-amount");
  assert.equal(parse(sample.file.text.replace("工资", "转账")).rows[0].kind, "transfer-in");
  assert.equal(parse(sample.file.text.replace("工资", "退款")).rows[0].kind, "refund");
});

test("bundled statement handler matches the original native review corpus", async () => {
  const { module, read } = await nativeHandler("statement-importers");
  // These exact reports were captured from Rust statement::review, not the
  // retired parse-only corpus that skipped unresolved refunds and transfers.
  const expected = JSON.parse(read("extensions/statement-importers/tests/review-corpus.json"));
  for (const [path, report] of Object.entries(expected)) {
    const actual = module.parseStatement({ name: path.split("/").at(-1), text: read(path) });
    // Named handler output crosses the native JSON wire (omitting undefined optionals).
    assert.deepEqual(JSON.parse(JSON.stringify(actual)), report, path);
  }
  const wechat = Object.keys(expected).find((path) => path.includes("wechat"));
  const actual = module.parseStatement({ name: "statement.xlsx", text: read(wechat), source: "alipay" });
  assert.equal(actual.source, "wechat", "selection must not override detected provenance");
});

function assertMalformedReceipt(report, source) {
  assert.deepEqual(report, {
    source, rows: [], issues: [{ line: 1, code: "malformed-row" }], candidate_count: 1,
  });
}

test("explicit shared payment receipt becomes one exact, source-bound expense", async () => {
  const { module } = await nativeHandler("statement-importers");
  const text = [
    "微信支付", "交易类型：商户消费", "交易状态：支付成功",
    "支付时间：2026-12-08 12:10:03", "实付金额：¥38.50",
    "交易单号：receipt-001", "交易对方：示例餐厅", "支付方式：零钱",
  ].join("\n");
  const parse = (text) => module.parseStatement({ name: "payment-receipt.txt", text });
  const report = parse(text);
  assert.equal(report.source, "wechat");
  assert.equal(report.candidate_count, 1);
  assert.deepEqual(report.rows, [{
    line: 1, date: "2026-12-08T12:10:03", kind: "expense", amount_minor: "-3850",
    currency: "CNY", description: "示例餐厅", payee: "示例餐厅", payment_method: "零钱",
    provider_type: "商户消费", reference: "receipt-001",
  }]);
  const alipay = parse(text.replace("微信支付", "支付宝").replace("交易单号", "交易订单号"));
  assert.equal(alipay.source, "alipay");
  for (const bad of [
    text + "\n实付金额：¥12.00",
    text + "\n退款金额：¥12.00",
    text.replace("支付成功", "支付失败"),
    text.replace("商户消费", "转账"),
    text.replace("¥38.50", "USD 38.50"),
    text.replace("¥38.50", "¥38.501"),
    text.replace("2026-12-08", "2026-02-30"),
    text.replace("交易单号：receipt-001\n", ""),
  ]) assertMalformedReceipt(parse(bad), "wechat");
});

test("normalized bank SMS receipts retain local evidence identity and reject ambiguous data", async () => {
  const { module } = await nativeHandler("statement-importers");
  const id = "sms-0123456789abcdef0123456789abcdef";
  const text = [
    "银行短信", "银行：招商银行", "卡种：信用卡", "尾号：1234", "交易类型：消费",
    "交易时间：2026-12-08 12:10:00", "实付金额：¥38.50", `凭证编号：${id}`,
    "交易对方：示例餐厅",
  ].join("\n");
  const parse = (text) => module.parseStatement({ name: "payment-receipt.txt", text });
  assert.deepEqual(JSON.parse(JSON.stringify(parse(text))), {
    source: "bank-sms", rows: [{
      line: 1, date: "2026-12-08T12:10:00", kind: "expense", amount_minor: "-3850",
      currency: "CNY", description: "示例餐厅", payee: "示例餐厅",
      payment_method: "招商银行信用卡(1234)", provider_type: "消费", reference: id,
    }], issues: [], candidate_count: 1,
  });
  for (const bank of ["建设银行", "工商银行", "中国银行", "农业银行"]) {
    const debit = parse(text.replace("招商银行", bank).replace("信用卡", "储蓄卡").replace("\n交易对方：示例餐厅", ""));
    assert.equal(debit.rows[0].payment_method, `${bank}储蓄卡(1234)`);
    assert.equal(debit.rows[0].description, `${bank}储蓄卡消费`);
    assert.equal(debit.rows[0].payee, undefined);
  }
  for (const bad of [
    text.replace("招商银行", "未知银行"),
    text.replace("信用卡", "银行卡"),
    text.replace("尾号：1234", "尾号：12345"),
    text.replace("交易类型：消费", "交易类型：转账"),
    text.replace("2026-12-08", "2026-02-30"),
    text.replace("¥38.50", "¥38.501"),
    text.replace("¥38.50", "¥0"),
    text.replace("¥38.50", "USD 38.50"),
    text.replace(id, "merchant-reference"),
    text + "\n尾号：1234",
    text + "\n备注：其他内容",
    text.replace(`凭证编号：${id}\n`, ""),
    text.replace("示例餐厅", "a".repeat(129)),
  ]) assertMalformedReceipt(parse(bad), "bank-sms");
});

test("payment notifications retain observed time and local evidence identity", async () => {
  const { module } = await nativeHandler("statement-importers");
  const reference = "notice-0123456789abcdef0123456789abcdef";
  const text = [
    "支付宝", "交易类型：商户消费", "交易状态：支付成功",
    "通知时间：2026-12-10 09:00:00", "实付金额：¥18.50",
    `交易订单号：${reference}`, "交易对方：示例订阅",
  ].join("\n");
  const parse = (text) => module.parseStatement({ name: "payment-receipt.txt", text });
  const report = parse(text);
  assert.equal(report.source, "alipay");
  const jd = parse(text.replace("支付宝", "京东支付") + "\n支付方式：京东白条");
  assert.equal(jd.source, "jd");
  assert.equal(jd.rows[0].payment_method, "京东白条");
  assert.equal(jd.rows[0].amount_minor, "-1850");
  assert.equal(report.rows[0].amount_minor, "-1850");
  assert.equal(report.rows[0].date, "2026-12-10T09:00:00");
  assert.equal(report.rows[0].reference, reference);
  assert.equal(report.rows[0].item, "通知时间（实际付款时间待核对）");
  assert.equal(parse(text.replace("支付宝", "微信支付").replace("交易订单号", "交易单号")).source, "wechat");
  for (const bad of [
    text + "\n支付时间：2026-12-10 09:00:00",
    text.replace("通知时间", "支付时间"),
    text.replace(reference, "ordinary-reference"),
    text.replace("¥18.50", "¥0"),
    text.replace("支付成功", "待支付"),
  ]) assertMalformedReceipt(parse(bad), "alipay");
});

test("bundled delimited reader preserves civil dates, signed minor units and unresolved rows", async () => {
  const { module } = await nativeHandler("statement-importers");
  const text = [
    "", "# export", "日期;商品;交易类型;金额(元);收/支;币种;交易单号;商户单号;状态",
    '2024年2月29日 08:05;"早餐;咖啡";消费;(12.50);支出;HKD;--;merchant-1;成功',
    "7/10/26;股息;其他;3.5;收入;USD;trade-2;;成功",
    "2026-07-13;转账;转账;.5;收入;CNY;trade-3;;成功",
    "2026-07-14;退款;退款;7.;收入;CNY;trade-4;;退款成功",
    "2026-07-15;原付款;消费;9.00;支出;JPY;trade-5;;已退款",
    "2026-02-30;日期错误;消费;1;支出;CNY;trade-6;;成功",
    "2026-07-16;精度错误;消费;1.001;支出;CNY;trade-7;;成功",
    "2026-07-17;零额;消费;0;支出;CNY;trade-8;;成功",
    "2026-07-18;取消;消费;1;支出;CNY;trade-9;;取消",
    "2026-07-19;最大金额;消费;92233720368547758.07;支出;CNY;trade-10;;成功",
    "2026-07-20;越界;消费;-92233720368547758.08;支出;CNY;trade-11;;成功",
  ].join("\r\n");
  const result = module.parseStatement({ name: "statement.csv", text });
  assert.equal(result.source, "generic");
  assert.equal(result.candidate_count, 11);
  assert.deepEqual(result.rows.map((row) => [row.line, row.date, row.kind, row.amount_minor, row.currency]), [
    [4, "2024-02-29T08:05:00", "expense", "-1250", "HKD"],
    [5, "2026-07-10", "income", "350", "USD"],
    [6, "2026-07-13", "transfer-in", "50", "CNY"],
    [7, "2026-07-14", "refund", "700", "CNY"],
    [8, "2026-07-15", "needs-direction", "-900", "JPY"],
    [13, "2026-07-19", "expense", "-9223372036854775807", "CNY"],
  ]);
  assert.equal(result.rows[0].description, "早餐;咖啡 · 消费");
  assert.equal(result.rows[0].reference, "merchant:merchant-1");
  assert.equal(result.rows[1].category_hint, "dividend");
  assert.deepEqual(result.issues, [
    { line: 9, code: "invalid-date" }, { line: 10, code: "invalid-amount" },
    { line: 11, code: "zero-amount" }, { line: 12, code: "ignored-status" },
    { line: 14, code: "invalid-amount" },
  ]);

  const oldAlipay = module.parseStatement({ name: "old.csv", text: [
    "交易号,商家订单号,交易创建时间,付款时间,交易对方,商品名称,收/支,金额,交易状态",
    "id-a,order-a,2026-01-01 22:00:01,2026-01-02 12:00:05,餐厅,午餐,支出,12.00,交易成功",
  ].join("\n") });
  assert.equal(oldAlipay.source, "alipay");
  assert.equal(oldAlipay.rows[0].date, "2026-01-02T12:00:05");
});

test("bundled CMB reader retains settlement direction and year rollover", async () => {
  const { module } = await nativeHandler("statement-importers");
  const text = [
    "招商银行信用卡对账单 2026年01月", "交易明细",
    "12/31 01/01 滚动 2.50 0100 3.14(US)",
    "01/02 退款 0.00 0001 -5.50",
    "01/03 自动还款 -100.00 0002 -100.00",
    "01/04 不明贷记 -10.00 0003 -10.00",
    "01/05 不含记账日 1.00 0004 920,000.30",
    "02/30 无效日期 1.00 1234 1.00",
    "01/05 零额 0.00 1234 0.00", "01/06 malformed",
    "01/07 极大金额 1.00 1234 92233720368547758.07",
    "01/08 越界 1.00 1234 -92233720368547758.08",
  ].join("\r\n");
  const result = module.parseStatement({ name: "card.txt", text });
  assert.equal(result.source, "cmb-credit");
  assert.equal(result.candidate_count, 10);
  assert.deepEqual(result.rows.map((row) => [row.line, row.date, row.kind, row.amount_minor]), [
    [3, "2025-12-31", "expense", "-314"], [4, "2026-01-02", "refund", "550"],
    [5, "2026-01-03", "transfer-in", "10000"], [6, "2026-01-04", "needs-direction", "1000"],
    [7, "2026-01-05", "expense", "-92000030"], [11, "2026-01-07", "expense", "-9223372036854775807"],
  ]);
  assert.equal(result.rows[0].currency, "CNY");
  assert.equal(result.rows[0].payment_method, "招商银行信用卡(0100)");
  assert.deepEqual(result.issues, [
    { line: 8, code: "invalid-date" }, { line: 9, code: "zero-amount" },
    { line: 10, code: "malformed-row" }, { line: 12, code: "invalid-amount" },
  ]);
});

test("freshness checks verified module contents without resigning an immutable revision", () => {
  const manifest = JSON.parse(readFileSync(new URL("../../extensions/events/manifest.json", import.meta.url), "utf8"));
  const fixture = JSON.parse(readFileSync(new URL("../../apps/nsh-client/tests/fixtures/events-package.json", import.meta.url), "utf8"));
  const { script } = inspectPackage(Buffer.from(fixture.package, "base64"), fixture.root);
  const candidate = { manifest, script };
  const { bytes, root } = signPackage(candidate);
  assert.equal(checkPackage(candidate, bytes, root, "events", true), true);
  assert.equal(checkPackage(candidate, bytes, root, "events", false), true);
  const changed = { ...candidate, manifest: { ...manifest, name: `${manifest.name} changed` } };
  assert.throws(() => checkPackage(changed, bytes, root, "events", true), /stale/);
  assert.throws(() => checkPackage(changed, bytes, root, "events", false), /bump the extension version/);
  for (const version of ["0.9.0", candidate.manifest.version + "+local"]) {
    const invalid = { ...changed, manifest: { ...changed.manifest, version } };
    assert.throws(() => checkPackage(invalid, bytes, root, "events", false), /bump the extension version/);
  }
  const updated = { ...changed, manifest: { ...changed.manifest, version: "99.0.0" } };
  assert.equal(checkPackage(updated, bytes, root, "events", false), false);
  assert.throws(() => checkPackage(candidate, bytes, null, "events", false), /public root/);
});
