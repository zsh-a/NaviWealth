#!/usr/bin/env node
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { buildNativeExtension, nativeExports } from "./build-native-extension.mjs";
import { writeOfflineCatalog } from "./build-extension-store.mjs";
const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const source = join(repo, "extensions");
const destination = join(repo, "crates/navi-extensions/examples");
function main(args) {
  const check = args.includes("--check");
  const requested = args.filter((arg) => arg !== "--check");
  const packages = readdirSync(source, { withFileTypes: true })
    .filter((entry) => entry.isDirectory() && existsSync(join(source, entry.name, "manifest.json")))
    .map((entry) => entry.name)
    .sort();

  const installers = new Map();
  for (const name of requested.length ? requested : packages) {
    if (!packages.includes(name)) throw new Error(`Unknown extension source package: ${name}`);
    const cwd = join(source, name);
    if (["src/page.tsx", "src/contribution.tsx", "src/handlers.ts", "src/index.ts", "src/index.tsx"].some(entry => existsSync(join(cwd, entry)))) {
      const expected = buildNativeExtension(cwd);
      installers.set(name, expected);
      continue;
    }
    const manifest = JSON.parse(readFileSync(join(cwd, "manifest.json"), "utf8"));
    if (nativeExports(manifest).length) throw new Error(`${name}: declare a native module entry`);
    const expected = `${JSON.stringify({format: 2, manifest, script: "", contracts: []})}\n`;
    installers.set(name, expected);
  }

  // Do not change the Rust include_bytes! inputs between module builds.
  for (const [name, expected] of installers) {
    writeInstaller(name, expected, check);
  }

  writeOfflineCatalog(check);

  if (check && requested.length === 0) {
    for (const file of readdirSync(destination).filter((file) => file.endsWith(".nwx"))) {
      if (!packages.includes(file.slice(0, -4))) {
        throw new Error(`Installer has no source package: ${file}`);
      }
    }
  }
}

function writeInstaller(name, expected, check) {
  const filename = join(destination, `${name}.nwx`);
  if (check) {
    if (!existsSync(filename) || readFileSync(filename, "utf8") !== expected) {
      throw new Error(`${name}: generated .nwx is stale; run node tool/build-extensions.mjs ${name}`);
    }
  } else {
    if (!existsSync(filename) || readFileSync(filename, "utf8") !== expected) {
      writeFileSync(filename, expected);
    }
  }
  console.log(`${check ? "Checked" : "Built"} ${name} → ${filename.slice(repo.length + 1)}`);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main(process.argv.slice(2));
}
