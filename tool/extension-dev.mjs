#!/usr/bin/env node
// Local extension authoring, using the same compiler and verifier as the Store.
import { execFileSync } from "node:child_process";
import {
  copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync,
  realpathSync, rmSync, watch, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { isDeepStrictEqual } from "node:util";
import { buildNativeExtension, checkPackage, inspectPackage, nativeExports, signPackage } from "./build-native-extension.mjs";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const app = join(repo, "apps/nsh-client");
const official = join(repo, "crates/navi-extensions/examples");
// Data fixtures only: the revision-upgrade and navigation fixtures can
// replace the previewed package or open an unrelated screen.
const seedFlags = new Set([
  "assets", "drafts", "event-review", "events", "favorites", "finance",
  "fx", "garmin-health", "goal", "history", "holdings", "meals",
  "multicurrency", "records-sticky", "snapshots", "subscription-scopes",
  "unpriced", "weights",
]);
const usage = `Usage:
  node tool/extension-dev.mjs check <package-directory>
  node tool/extension-dev.mjs build <package-directory> --out <local-directory> [--replace-local]
  node tool/extension-dev.mjs inspect <installer.nshpkg> [--root <root.pub>]
  node tool/extension-dev.mjs preview <package-directory> [--out <local-directory>] [--placement auto|tab|page|today|review|settings]
    [--seed <NW_PREVIEW flags>] [--scheme light|dark] [--locale <BCP47>] [--wait-for <NSH selector>] [--watch]`;

export function parseArgs(args) {
  const [command, input, ...rest] = args;
  const accepted = {
    check: [],
    build: ["out", "replace-local"],
    inspect: ["root"],
    preview: ["out", "placement", "seed", "scheme", "locale", "wait-for", "watch"],
  };
  if (!Object.hasOwn(accepted, command) || !input || input.startsWith("--")) throw new Error(usage);
  const options = {};
  for (let i = 0; i < rest.length; i++) {
    const key = rest[i].slice(2);
    if (!rest[i].startsWith("--") || !accepted[command].includes(key) || Object.hasOwn(options, key)) {
      throw new Error(`Unknown or repeated option: ${rest[i]}`);
    }
    if (["watch", "replace-local"].includes(key)) options[key] = true;
    else {
      const value = rest[++i];
      if (!value || value.startsWith("--")) throw new Error(`Missing value for --${key}`);
      options[key] = value;
    }
  }
  if (command === "build" && !options.out) throw new Error("Choose a local directory with --out");
  if (options.placement && !["auto", "tab", "page", "today", "review", "settings"].includes(options.placement)) throw new Error("Invalid preview placement");
  if (options.scheme && !["light", "dark"].includes(options.scheme)) throw new Error("Invalid color scheme");
  if (options.seed && options.seed.split(",").some(flag => !seedFlags.has(flag.trim()))) {
    throw new Error(`Unsupported data fixture; choose from ${[...seedFlags].join(", ")}`);
  }
  return { command, input: resolve(input), options };
}

export function describe(module, bytes) {
  const { manifest, script } = module;
  return {
    id: manifest.id,
    name: manifest.name,
    version: manifest.version,
    api: manifest.api,
    permissions: manifest.permissions ?? [],
    slots: manifest.slots,
    page_tab: manifest.page_tab ?? null,
    routes: (manifest.routes ?? []).map(route => route.id),
    required_exports: nativeExports(manifest),
    module_bytes: Buffer.byteLength(script),
    package_bytes: bytes.length,
  };
}

function verified(module, signed) {
  const actual = inspectPackage(signed.bytes, signed.root);
  if (!isDeepStrictEqual(actual, module)) throw new Error("Signed module did not round trip");
  return actual;
}

function localDirectory(path) {
  // Resolve existing ancestors before mkdir, including symlinked directories.
  let ancestor = resolve(path);
  const tail = [];
  while (!existsSync(ancestor)) {
    tail.unshift(ancestor.split(sep).at(-1));
    ancestor = dirname(ancestor);
  }
  const final = join(realpathSync(ancestor), ...tail);
  if (final === official || final.startsWith(`${official}${sep}`)) {
    throw new Error("Dev commands never modify committed installers");
  }
  mkdirSync(final, { recursive: true });
  return final;
}

function print(module, bytes) {
  console.log(JSON.stringify(describe(module, bytes), null, 2));
}

function build(directory, options) {
  const module = buildNativeExtension(directory);
  const signed = signPackage(module);
  verified(module, signed);
  const out = localDirectory(options.out);
  const installer = join(out, `${module.manifest.id}.nshpkg`);
  const publicKey = `${installer}.pub`;
  const existing = existsSync(installer) ? readFileSync(installer) : null;
  const root = existsSync(publicKey) ? readFileSync(publicKey, "utf8").trim() : null;
  const unchanged = checkPackage(module, existing, root, installer, false, !options["replace-local"]);
  if (!unchanged) {
    // Write only inside the selected directory. Do not follow file symlinks.
    for (const [file, data] of [[installer, signed.bytes], [publicKey, `${signed.root}\n`]]) {
      rmSync(file, { force: true });
      writeFileSync(file, data, { flag: "wx" });
    }
  }
  console.log(`${unchanged ? "Checked" : "Built"} ${installer}`);
  print(module, unchanged ? existing : signed.bytes);
}

function preview(directory, options) {
  if (process.platform !== "linux") throw new Error("Extension visual preview currently requires the Linux NSH desktop host");
  const module = buildNativeExtension(directory);
  const signed = signPackage(module);
  verified(module, signed);
  const out = localDirectory(options.out ?? join(app, ".nsh/extension-preview", module.manifest.id));
  const scratch = mkdtempSync(join(tmpdir(), "nw-extension-dev-"));
  mkdirSync(join(app, ".nsh"), { recursive: true });
  const testFile = join(app, ".nsh", `extension-dev-${process.pid}.test.ts`);
  try {
    writeFileSync(join(scratch, "module.nshpkg"), signed.bytes);
    writeFileSync(join(scratch, "module.nshpkg.pub"), `${signed.root}\n`);
    const scheme = options.scheme ?? "light";
    const scene = JSON.stringify({
      locale: options.locale ?? "zh-CN", colorScheme: scheme,
      width: 390, height: 844, reducedMotion: true,
      network: {}, host: { params: { testMode: true } },
    });
    const screenshot = join(scratch, "preview.png");
    const selector = options["wait-for"];
    writeFileSync(testFile, `import { open, test } from "nsh/test";
test("isolated extension preview", async () => {
  const app = await open("..", ${scene});
  ${selector ? `await app.waitFor(${JSON.stringify(selector)});` : "await app.wait(1500);"}
  await app.screenshot(${JSON.stringify(screenshot)});
  await app.wait(700);
}, 180000);
`);
    // Strip inherited preview variables: all local fixtures must be explicit.
    const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => !key.startsWith("NW_PREVIEW") && !key.startsWith("NW_EXTENSION_DEV")));
    Object.assign(env, {
      TMPDIR: scratch,
      NW_EXTENSION_DEV_WORK: scratch,
      NW_EXTENSION_DEV_PLACEMENT: options.placement ?? "auto",
      NW_PREVIEW: [options.seed, scheme].filter(Boolean).join(","),
    });
    execFileSync("nsh", ["test", "--target", "linux", "--foreground", testFile], {
      cwd: app, env, stdio: "inherit",
    });
    if (!existsSync(join(scratch, "installed")) || readFileSync(join(scratch, "installed"), "utf8") !== module.manifest.id) {
      throw new Error("The isolated test host did not install the local revision");
    }
    const destination = join(out, `${module.manifest.id}-${options.placement ?? "auto"}-${scheme}.png`);
    rmSync(destination, { force: true });
    copyFileSync(screenshot, destination);
    console.log(`Preview: ${destination}`);
    print(module, signed.bytes);
  } finally {
    rmSync(testFile, { force: true });
    rmSync(scratch, { recursive: true, force: true });
  }
}

function watchPreview(directory, options) {
  let timer;
  const render = () => {
    try {
      preview(directory, options);
    } catch (error) {
      console.error(error.message);
    }
    console.log("Watching manifest.json and src/; next edit opens a clean test window.");
  };
  const watcher = watch(directory, { recursive: true }, (_event, file) => {
    if (file && file !== "manifest.json" && file !== "src" && !file.startsWith(`src${sep}`)) return;
    if (file?.endsWith(".png")) return; // an explicitly selected local preview destination
    clearTimeout(timer);
    timer = setTimeout(render, 200);
  });
  watcher.on("error", error => {
    console.error(error.message);
    process.exitCode = 1;
    clearTimeout(timer);
    watcher.close();
  });
  render();
}

function main({ command, input, options }) {
  switch (command) {
    case "inspect": {
      const bytes = readFileSync(input);
      const root = readFileSync(options.root ?? `${input}.pub`, "utf8").trim();
      print(inspectPackage(bytes, root), bytes);
      break;
    }
    case "check": {
      const module = buildNativeExtension(input);
      const signed = signPackage(module);
      print(verified(module, signed), signed.bytes);
      break;
    }
    case "build": build(input, options); break;
    case "preview": options.watch ? watchPreview(input, options) : preview(input, options); break;
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    if (process.argv.length === 3 && ["--help", "-h"].includes(process.argv[2])) console.log(usage);
    else main(parseArgs(process.argv.slice(2)));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
