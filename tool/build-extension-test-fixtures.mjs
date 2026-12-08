// Headless UI pickers consume the same signed bytes and explicit root as file
// installation. JSON here is only a test transport for binary picker data.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join, dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { buildNativeExtension, checkPackage, signPackage } from "./build-native-extension.mjs";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const fixtures = join(repo, "apps/nsh-client/tests/fixtures");
const examples = join(repo, "crates/navi-extensions/examples");
const json = value => `${JSON.stringify(value)}\n`;

function writeFixture(name, content, check) {
  const file = join(fixtures, `${name}.json`);
  const expected = json(content);
  if (!existsSync(file) || readFileSync(file, "utf8") !== expected) {
    if (check) throw new Error(`${name}: signed picker fixture is stale`);
    writeFileSync(file, expected);
  }
}

function writeModuleFixture(name, expected, check) {
  const file = join(fixtures, `${name}.json`);
  const prior = existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : {};
  const bytes = typeof prior.package === "string" ? Buffer.from(prior.package, "base64") : null;
  if (!checkPackage(expected, bytes, prior.root, name, check, false)) {
    const signed = signPackage(expected);
    writeFixture(name, { package: signed.bytes.toString("base64"), root: signed.root }, false);
  }
}

export function writeTestFixtures(check) {
  const nativePage = buildNativeExtension(join(fixtures, "native-page"));
  writeModuleFixture("native-page", nativePage, check);
  // Compile once; create a distinct signed revision that exercises the real
  // installed module cache invalidation when the owner confirms an update.
  const updateScript = nativePage.script.replace("Independent native page", "Updated native page");
  if (updateScript === nativePage.script) throw new Error("Native update fixture must change the visible title");
  writeModuleFixture("native-page-update", {
    manifest: { ...nativePage.manifest, version: "1.1.0" },
    script: updateScript,
  }, check);
  const events = readFileSync(join(examples, "events.nshpkg"));
  const roots = JSON.parse(readFileSync(join(examples, "roots.json"), "utf8"));
  writeFixture("events-package", { package: events.toString("base64"), root: roots.events }, check);
}
