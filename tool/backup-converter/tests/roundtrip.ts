import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import init from "@sqlite.org/sqlite-wasm";
import { convert } from "../src/convert.ts";
import { root, schema } from "../src/schema.ts";

const directory = mkdtempSync(join(tmpdir(), "nw-convert-"));
try {
  const output = join(directory, "converted.nwbk");
  const source = readFileSync(root + "tool/tests/fixtures/synthetic-0.31.72.nwbk");
  const { bytes } = await convert(await init(), schema, source, "synthetic baseline");
  writeFileSync(output, bytes, { mode: 0o600 });
  execFileSync(
    "cargo",
    ["test", "--locked", "--lib", "restore_converted_03172", "--", "--ignored"],
    {
      cwd: root + "apps/nsh-client",
      stdio: "inherit",
      env: { ...process.env, NW_CONVERTED_BACKUP: output },
    },
  );
} finally {
  rmSync(directory, { recursive: true, force: true });
}
