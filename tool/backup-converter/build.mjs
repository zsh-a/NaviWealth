import { build } from "esbuild";
import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { schema } from "./src/schema.ts";

const text = (path) => readFile(path, "utf8");
async function bundle(entry, options = {}) {
  const result = await build({
    entryPoints: [entry],
    bundle: true,
    platform: "browser",
    target: "es2022",
    write: false,
    minify: true,
    legalComments: "none",
    ...options,
  });
  return result.outputFiles[0].text.trim();
}

// A classic blob worker also runs from file://. Supply a base for Emscripten
// URL resolution, but instantiate SQLite directly from the bundled binary.
const worker = await bundle("web/worker.ts", {
  format: "iife",
  loader: { ".wasm": "binary" },
  define: {
    "import.meta.url": JSON.stringify("file:///convert/worker.js"),
    SCHEMA: JSON.stringify(schema),
  },
});
const app = await bundle("web/app.ts", { define: { WORKER_SOURCE: JSON.stringify(worker) } });
// The CSP allows only this exact bootstrap and the embedded worker. Even
// the downloaded file needs no script, Wasm, font or data requests.
const integrity = createHash("sha384").update(app).digest("base64");
const licenses = await Promise.all(
  [
    "@sqlite.org/sqlite-wasm/dist/LICENSE.md",
    "libsodium-sumo/LICENSE",
    "libsodium-wrappers-sumo/LICENSE",
    "lossless-json/LICENSE.md",
  ].map(async (file) => file + "\n" + (await text("node_modules/" + file))),
);
const leaf = (await text("../../apps/nsh-client/brand/leaf.svg")).replace(
  "#11131F",
  "currentColor",
);
const css = await text("web/style.css");
const html = (await text("web/index.html"))
  .replace("APP_HASH", integrity)
  .replace("/* CSS */", () => css)
  .replace("<!-- MARK -->", () => leaf)
  .replace("<!-- LICENSES -->", () => "<!-- " + licenses.join("\n").replaceAll("--", "—") + " -->")
  .replace("<!-- APP -->", () => `<script>${app}</script>`);
await mkdir("dist/convert", { recursive: true });
await writeFile("dist/convert/index.html", html);
