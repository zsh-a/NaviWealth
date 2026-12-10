// Parse with the shipped, signed statement-importers module, as the app does.
import { readFileSync } from "node:fs";
import { inspectPackage } from "../build-native-extension.mjs";

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url));
const roots = JSON.parse(read("crates/navi-extensions/examples/roots.json"));
const pkg = inspectPackage(read("crates/navi-extensions/examples/statement-importers.nshpkg"), roots["statement-importers"]);
const parser = await import(`data:text/javascript,${encodeURIComponent(pkg.script)}`);
const requests = JSON.parse(readFileSync(0, "utf8"));
const results = requests.map(({ id, text }) => {
  if (!text) return { id, parsed: null };
  try {
    const report = parser.parseStatement({ name: "payment-receipt.txt", text });
    if (!["wechat", "alipay"].includes(report.source) || report.rows.length !== 1 || report.issues.length) {
      return { id, parsed: null };
    }
    const { date, kind, amount_minor, currency, reference, payee, payment_method, provider_type } = report.rows[0];
    return { id, parsed: { source: report.source, date, kind, amount_minor, currency, reference, payee, payment_method, provider_type } };
  } catch (error) {
    return { id, parsed: null, reason: String(error) };
  }
});
process.stdout.write(JSON.stringify(results));
