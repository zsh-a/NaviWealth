#!/usr/bin/env node
// Compile source packages with the same pinned native TypeScript compiler as NSH.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { Script } from "node:vm";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const source = join(repo, "extensions");
const destination = join(repo, "crates/navi-extensions/examples");
const args = process.argv.slice(2);
const check = args.includes("--check");
const requested = args.filter((arg) => arg !== "--check");

// The TSX helper and compiled author script share a private lexical scope.
// NSH emits classic JSX calls, so neither React nor an app runtime is loaded.
const jsxScript = (helper, author) => [
  '"use strict";',
  "function handle(request) {",
  helper,
  "  const invoke = (function () {",
  author,
  "    return handle;",
  "  })();",
  "  return invoke(request);",
  "}",
  "",
].join("\n");
const packages = readdirSync(source, { withFileTypes: true })
  .filter(
    (entry) =>
      entry.isDirectory() &&
      existsSync(join(source, entry.name, "extension.json")),
  )
  .map((entry) => entry.name)
  .sort();

for (const name of requested.length ? requested : packages) {
  if (!packages.includes(name))
    throw new Error(`Unknown extension source package: ${name}`);
  const cwd = join(source, name);
  const data = JSON.parse(readFileSync(join(cwd, "extension.json"), "utf8"));
  if ("script" in data)
    throw new Error(`${name}: write code in index.ts or index.tsx, not extension.json`);
  const manifest = data.manifest;
  const hasScript =
    manifest.slots.length ||
    manifest.importer ||
    manifest.import_committed ||
    manifest.statement_enricher ||
    manifest.tools?.length;
  const ts = existsSync(join(cwd, "index.ts"));
  const tsx = existsSync(join(cwd, "index.tsx"));
  let script = "";
  if (hasScript) {
    if (ts === tsx) {
      throw new Error(`${name}: declare exactly one index.ts or index.tsx`);
    }
    execFileSync("nsh", ["check", "--", "--noEmit", "false"], {
      cwd,
      stdio: "inherit",
    });
    const output = join(cwd, ".nsh/extension-build");
    script = tsx ? jsxScript(
      readFileSync(join(output, "sdk/ui.js"), "utf8"),
      readFileSync(join(output, name, "index.js"), "utf8"),
    ) : readFileSync(join(output, "index.js"), "utf8");
    // The host evaluates an ordinary script, not an ES module or NSH app bundle.
    new Script(script, { filename: `${name}/index.js` });
  } else if (ts || tsx) {
    throw new Error(
      `${name}: manifest-only package must not declare executable code`,
    );
  }
  const { manifest: declared, ...samples } = data;
  const expected = `${JSON.stringify({ manifest: declared, script, ...samples }, null, 2)}\n`;
  const filename = join(destination, `${name}.nwx`);
  if (check) {
    if (!existsSync(filename) || readFileSync(filename, "utf8") !== expected) {
      throw new Error(
        `${name}: generated .nwx is stale; run node tool/build-extensions.mjs ${name}`,
      );
    }
  } else {
    writeFileSync(filename, expected);
  }
  console.log(
    `${check ? "Checked" : "Built"} ${name} → ${filename.slice(repo.length + 1)}`,
  );
}
