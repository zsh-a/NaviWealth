#!/usr/bin/env node
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { buildNativeExtension, checkPackage, signPackage } from "./build-native-extension.mjs";
import { writeOfflineCatalog } from "./build-extension-store.mjs";
import { writeTestFixtures } from "./build-extension-test-fixtures.mjs";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const source = join(repo, "extensions");
const destination = join(repo, "crates/navi-extensions/examples");
const rootFile = join(destination, "roots.json");

function main(args) {
  const check = args.includes("--check");
  const requested = args.filter(arg => arg !== "--check");
  const packages = readdirSync(source, { withFileTypes: true })
    .filter(entry => entry.isDirectory() && existsSync(join(source, entry.name, "manifest.json")))
    .map(entry => entry.name)
    .sort();
  const roots = JSON.parse(readFileSync(rootFile, "utf8"));
  // Compile all selected modules before changing the committed Rust includes.
  const installers = new Map();
  for (const name of requested.length ? requested : packages) {
    if (!packages.includes(name)) throw new Error(`Unknown extension source package: ${name}`);
    const expected = buildNativeExtension(join(source, name));
    const filename = join(destination, `${name}.nshpkg`);
    const existing = existsSync(filename) ? readFileSync(filename) : null;
    if (checkPackage(expected, existing, roots[name], name, check)) {
      console.log(`Checked ${name}`);
    } else {
      installers.set(name, signPackage(expected));
    }
  }
  const files = readdirSync(destination).filter(file => file.endsWith(".nshpkg"));
  for (const file of files) {
    if (!packages.includes(file.slice(0, -7))) throw new Error(`Installer has no source package: ${file}`);
  }
  // A full rebuild drops obsolete public roots after the installer and its
  // sources have both been retired. Checks and partial builds stay strict.
  for (const name of Object.keys(roots)) {
    if ((check || requested.length) && !packages.includes(name)) throw new Error(`Public root has no source package: ${name}`);
  }
  for (const [name, signed] of installers) {
    const filename = join(destination, `${name}.nshpkg`);
    writeFileSync(filename, signed.bytes);
    roots[name] = signed.root;
    console.log(`Built ${name} → ${filename.slice(repo.length + 1)}`);
  }
  const orderedRoots = Object.fromEntries(packages.map(name => {
    if (!roots[name]) throw new Error(`Missing public root for ${name}`);
    return [name, roots[name]];
  }));
  const rootJson = `${JSON.stringify(orderedRoots, null, 2)}\n`;
  if (readFileSync(rootFile, "utf8") !== rootJson) {
    if (check) throw new Error("Installer public roots are stale");
    writeFileSync(rootFile, rootJson);
  }
  writeOfflineCatalog(check);
  writeTestFixtures(check);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main(process.argv.slice(2));
