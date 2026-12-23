import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

// Every package message (`tr("中文源文")`) needs English in that package's
// `en.ts`; a missing entry would silently show Chinese in an English locale.
const root = fileURLToPath(new URL("../../extensions/", import.meta.url));
const packages = [
  ["sdk", ["sdk", "sdk/assets", "sdk/charts", "sdk/ui"], "sdk/en.ts"],
  ["journal", ["sdk/journal"], "sdk/journal/en.ts"],
  ...["today-overview", "records-overview", "asset-overview", "review-overview"]
    .concat(["valuation-maintenance", "subs", "garmin-health", "events"])
    .map((name) => [name, [`${name}/src`], `${name}/src/en.ts`]),
];

/** Mirrors naviwealth-sdk/i18n's messageId (FNV-1a over UTF-16, base 36). */
function messageId(source) {
  let hash = 0x811c9dc5;
  for (let i = 0; i < source.length; i++) {
    hash ^= source.charCodeAt(i);
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  return hash.toString(36);
}

function dictionary(file) {
  const source = readFileSync(join(root, file), "utf8")
    .replace(/^\/\*\*.*\*\/\n/, "")
    .replace(/^export const en: Readonly<Record<string, string>> =/m, "return")
    .replace(/;\s*$/, "");
  return new Function(source)();
}

function messages(directories) {
  const found = new Set();
  for (const directory of directories) {
    for (const name of readdirSync(join(root, directory))) {
      if (!/\.tsx?$/.test(name) || /^(en|i18n|copy)\.ts$|\.d\.ts$/.test(name)) continue;
      const text = readFileSync(join(root, directory, name), "utf8");
      for (const match of text.matchAll(/\btr\(\s*("(?:[^"\\]|\\.)*")/g)) {
        found.add(JSON.parse(match[1]));
      }
    }
  }
  return found;
}

for (const [name, directories, file] of packages) {
  test(`${name} has English for every message and placeholders match`, () => {
    const en = dictionary(file);
    const ids = new Map();
    for (const source of messages(directories)) {
      const id = messageId(source);
      assert.ok(!ids.has(id) || ids.get(id) === source, `${name}: ${source} collides with ${ids.get(id)}`);
      ids.set(id, source);
      assert.ok(Object.hasOwn(en, id), `${name}: missing English for ${JSON.stringify(source)}`);
      const names = (text) => [...text.matchAll(/%\{(\w+)\}/g)].map((m) => m[1]).sort();
      assert.deepEqual(names(en[id]), names(source), `${name}: placeholders of ${source}`);
    }
    for (const id of Object.keys(en)) {
      assert.ok(ids.has(id), `${name}: English entry ${id} has no message`);
    }
  });
}
