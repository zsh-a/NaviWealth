import init, { type Sqlite3Static } from "@sqlite.org/sqlite-wasm";
import wasm from "@sqlite.org/sqlite-wasm/sqlite3.wasm";
import { convert } from "../src/convert.ts";
import { issueOf } from "../src/errors.ts";

declare const SCHEMA: string;

// The pinned SQLite build forwards this Emscripten hook but omits it from
// the public TypeScript signature. Instantiate embedded bytes, never a URL.
type EmbeddedInit = (options: {
  instantiateWasm(
    imports: WebAssembly.Imports,
    ready: (instance: WebAssembly.Instance) => void,
  ): void;
}) => Promise<Sqlite3Static>;

self.onmessage = async ({ data }) => {
  let issue = "runtime";
  try {
    const module = await WebAssembly.compile(wasm);
    const sqlite = await (init as EmbeddedInit)({
      instantiateWasm(imports, ready) {
        ready(new WebAssembly.Instance(module, imports));
      },
    });
    issue = "read";
    const file = new Uint8Array(await data.file.arrayBuffer());
    issue = "";
    const result = await convert(sqlite, SCHEMA, file, data.password, (stage) =>
      self.postMessage({ stage }),
    );
    self.postMessage(result, { transfer: [result.bytes.buffer] });
  } catch (error) {
    self.postMessage({ issue: issue || issueOf(error) });
  }
};
