#!/usr/bin/env node
// Compile source packages with the same pinned native TypeScript compiler as NSH.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { createContext, Script } from "node:vm";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const source = join(repo, "extensions");
const destination = join(repo, "crates/navi-extensions/examples");
const args = process.argv.slice(2);
const check = args.includes("--check");
const requested = args.filter((arg) => arg !== "--check");

// TypeScript is checked and emitted by the pinned NSH compiler. Bundle only
// the emitted JavaScript modules into a private lexical scope; the phone
// still sees exactly one ordinary global handler, never a module loader.
const require = createRequire(join(source, "package.json"));
const { buildSync } = require("esbuild");
function bundleScript(name, output) {
  const result = buildSync({
    absWorkingDir: output,
    stdin: {
      contents: `export { handle } from "./${name}/index.js";`,
      resolveDir: output,
      sourcefile: "extension-entry.js",
    },
    bundle: true,
    format: "iife",
    globalName: "extensionModule",
    platform: "neutral",
    target: "es2023",
    legalComments: "none",
    write: false,
    metafile: true,
  });
  for (const input of Object.keys(result.metafile.inputs)) {
    if (
      input !== "extension-entry.js" &&
      !input.startsWith(`${name}/`) &&
      !input.startsWith("sdk/")
    ) {
      throw new Error(`${name}: only package-local and SDK modules may be bundled (${input})`);
    }
  }
  if (
    result.warnings.length ||
    Object.values(result.metafile.outputs).some((file) => file.imports.length !== 0)
  ) {
    throw new Error(`${name}: bundle must not require a runtime module loader`);
  }
  return [
    '"use strict";',
    "function handle(request) {",
    result.outputFiles[0].text,
    "  return extensionModule.handle(request);",
    "}",
    "",
  ].join("\n");
}
const packages = readdirSync(source, { withFileTypes: true })
  .filter((entry) => entry.isDirectory() && existsSync(join(source, entry.name, "extension.json")))
  .map((entry) => entry.name)
  .sort();

for (const name of requested.length ? requested : packages) {
  if (!packages.includes(name)) throw new Error(`Unknown extension source package: ${name}`);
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
    manifest.tools?.length ||
    manifest.subscriptions?.length ||
    manifest.services?.length;
  const ts = existsSync(join(cwd, "index.ts"));
  const tsx = existsSync(join(cwd, "index.tsx"));
  let script = "";
  if (hasScript) {
    if (ts === tsx) {
      throw new Error(`${name}: declare exactly one index.ts or index.tsx`);
    }
    const output = join(cwd, ".nsh/extension-build");
    // Do not accidentally bundle stale JS left after a module was removed.
    rmSync(output, { recursive: true, force: true });
    execFileSync("nsh", ["check", "--", "--noEmit", "false"], {
      cwd,
      stdio: "inherit",
    });
    script = bundleScript(name, output);
    // Loading the generated declaration must expose only the host entry. The
    // module body runs inside handle; this check does not invoke package code.
    const context = createContext({});
    new Script(script, { filename: `${name}/index.js` }).runInContext(context);
    if (Object.keys(context).length !== 1 || typeof context.handle !== "function") {
      throw new Error(`${name}: generated script must expose only handle(request)`);
    }
  } else if (ts || tsx) {
    throw new Error(`${name}: manifest-only package must not declare executable code`);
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
  console.log(`${check ? "Checked" : "Built"} ${name} → ${filename.slice(repo.length + 1)}`);
}
