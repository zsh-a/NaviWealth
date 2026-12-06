import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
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
