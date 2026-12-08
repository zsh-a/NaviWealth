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
});

async function nativeHandler(name) {
  const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");
  const bytes = readFileSync(new URL(`../../crates/navi-extensions/examples/${name}.nshpkg`, import.meta.url));
  const roots = JSON.parse(read("crates/navi-extensions/examples/roots.json"));
  const pkg = inspectPackage(bytes, roots[name]);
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

test("freshness checks verified module contents without resigning an immutable revision", () => {
  const manifest = JSON.parse(readFileSync(new URL("../../extensions/events/manifest.json", import.meta.url), "utf8"));
  const candidate = { manifest, script: "" };
  const { bytes, root } = signPackage(candidate);
  assert.equal(checkPackage(candidate, bytes, root, "events", true), true);
  assert.equal(checkPackage(candidate, bytes, root, "events", false), true);
  const changed = { ...candidate, manifest: { ...manifest, name: `${manifest.name} changed` } };
  assert.throws(() => checkPackage(changed, bytes, root, "events", true), /stale/);
  assert.throws(() => checkPackage(changed, bytes, root, "events", false), /bump the extension version/);
  const updated = { ...changed, manifest: { ...changed.manifest, version: "99.0.0" } };
  assert.equal(checkPackage(updated, bytes, root, "events", false), false);
  assert.throws(() => checkPackage(candidate, bytes, null, "events", false), /public root/);
});
