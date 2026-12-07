import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import {
  bundleContracts,
  bundleScript,
  stringifyPackage,
} from "../build-extensions.mjs";

function project(t, files) {
  const output = mkdtempSync(join(tmpdir(), "navi-extension-"));
  t.after(() => rmSync(output, { recursive: true, force: true }));
  for (const [path, content] of Object.entries(files)) {
    const file = join(output, path);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, content);
  }
  return output;
}

const sample = {
  id: "view-opening",
  type: "view",
  case: { slot: "extension-page", inputs: { today: "2026-12-05", storage: {} }, expected: {} },
};

test("contract bundles retain literal data without shipping authoring modules", (t) => {
  const output = project(t, {
    "example/src/index.js": 'export function handle() { return {}; }',
    "example/contracts/page.contract.js": `export default ${JSON.stringify([sample])};`,
  });
  const script = bundleScript("example", output);
  const contracts = bundleContracts("example", output, ["page.contract.ts"]);
  assert.deepEqual(JSON.parse(stringifyPackage(contracts)), [sample]);
  assert.doesNotMatch(script, /view-opening|contractModule/);
});

test("runtime and contract import graphs are isolated", (t) => {
  const output = project(t, {
    "example/src/index.js": 'import fixture from "../contracts/page.contract.js"; export function handle() { return fixture; }',
    "example/contracts/page.contract.js": "export default [];",
    "example/contracts/invalid.contract.js": 'import { handle } from "../src/index.js"; export default [handle()];',
  });
  assert.throws(() => bundleScript("example", output), /prohibited import/);
  assert.throws(
    () => bundleContracts("example", output, ["invalid.contract.ts"]),
    /prohibited import/,
  );
});

test("duplicate IDs, unknown case fields, and non-JSON fixtures fail the build", (t) => {
  const output = project(t, {
    "example/contracts/duplicate.contract.js": `export default ${JSON.stringify([sample, sample])};`,
    "example/contracts/invalid.contract.js": `export default ${JSON.stringify([
      { ...sample, case: { ...sample.case, extra: true } },
    ])};`,
  });
  assert.throws(
    () => bundleContracts("example", output, ["duplicate.contract.ts"]),
    /invalid or duplicate contract ID/,
  );
  assert.throws(
    () => bundleContracts("example", output, ["invalid.contract.ts"]),
    /invalid case view-opening/,
  );
  assert.throws(() => stringifyPackage({ expected: undefined }), /representable as JSON/);
  assert.throws(() => stringifyPackage({ expected: Infinity }), /representable as JSON/);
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

test("native statement enricher returns only independent row suggestions", async () => {
  const { module, sample } = await nativeHandler("merchant-rules");
  assert.deepEqual(module.enrichStatement(sample.input), sample.expected);
  assert.deepEqual(module.enrichStatement({ row: { ...sample.input.row, payee: "Other" } }), {
    suggestions: [],
  });
});
