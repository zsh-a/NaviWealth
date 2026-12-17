import assert from "node:assert/strict";
import { test } from "node:test";
import { describe, parseArgs } from "../extension-dev.mjs";
import { resolve } from "node:path";

test("authoring commands require explicit build destinations and do not accept unrelated options", () => {
  assert.deepEqual(parseArgs(["check", "extensions/subs"]), {
    command: "check", input: resolve("extensions/subs"), options: {},
  });
  assert.deepEqual(parseArgs(["build", "extensions/subs", "--out", "/tmp/local", "--replace-local"]).options, {
    out: "/tmp/local", "replace-local": true,
  });
  assert.throws(() => parseArgs(["build", "extensions/subs"]), /Choose a local directory/);
  assert.throws(() => parseArgs(["build", "extensions/subs", "--out"]), /Missing value/);
  assert.throws(() => parseArgs(["check", "extensions/subs", "--watch"]), /Unknown or repeated/);
  assert.throws(() => parseArgs(["preview", "extensions/subs", "--placement", "android"]), /Invalid preview placement/);
  assert.throws(() => parseArgs(["preview", "extensions/subs", "--seed", "unknown-seed"]), /Unsupported data fixture/);
  assert.throws(() => parseArgs(["preview", "extensions/subs", "--scheme", "light", "--scheme", "dark"]), /repeated/);
});

test("inspect reports actual signed byte sizes, permissions and declared export contract", () => {
  const manifest = {
    id: "test-package", name: "Example", version: "1.0.0", api: "4",
    slots: ["extension-page", "today-cards"], permissions: ["read-today"],
    routes: [{id: "detail"}],
  };
  const script = "你好";
  assert.deepEqual(describe({manifest, script}, Buffer.alloc(100)), {
    id: "test-package", name: "Example", version: "1.0.0", api: "4",
    permissions: ["read-today"], slots: ["extension-page", "today-cards"], page_tab: null,
    routes: ["detail"], required_exports: ["Page", "Contribution"], module_bytes: 6, package_bytes: 100,
  });
});
