import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { nativeExports } from "../build-native-extension.mjs";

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
});

async function nativeHandler(name) {
  const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");
  const pkg = JSON.parse(read(`crates/navi-extensions/examples/${name}.nwx`));
  assert.equal(pkg.format, 2);
  assert.deepEqual(pkg.contracts, []);
  return {
    module: await import(`data:text/javascript,${encodeURIComponent(pkg.script)}`),
    sample: JSON.parse(read(`extensions/${name}/tests/sample.json`)),
    read,
  };
}

test("native statement parser retains exact CSV decoding and independent sample", async () => {
  const { module, sample, read } = await nativeHandler("ccb-import");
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
  assert.throws(() => module.parseStatement({ name: "other.csv", text: "other,columns\n1,2" }));
});
