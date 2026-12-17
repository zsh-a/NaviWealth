import { open, readFile, unlink } from "node:fs/promises";
import { createInterface } from "node:readline/promises";
import { Writable } from "node:stream";
import sqlite3InitModule from "@sqlite.org/sqlite-wasm";
import { convert } from "./convert.ts";
import { ConversionError, explain, issueOf } from "./errors.ts";
import { schema } from "./schema.ts";

async function prompt() {
  if (!process.stdin.isTTY) throw new Error("tty");
  const muted = new Writable({
    write(_chunk, _encoding, done) {
      done();
    },
  });
  const terminal = createInterface({
    input: process.stdin,
    output: muted,
    terminal: true,
    historySize: 0,
  });
  process.stderr.write("0.31.72 备份口令 / Passphrase: ");
  try {
    return await terminal.question("");
  } finally {
    terminal.close();
    process.stderr.write("\n");
  }
}

async function save(path: string, data: Uint8Array) {
  const file = await open(path, "wx", 0o600);
  try {
    try {
      await file.writeFile(data);
      await file.sync();
    } finally {
      await file.close();
    }
  } catch (error) {
    await unlink(path);
    throw error;
  }
}

const [source, destination, ...extra] = process.argv.slice(2);
if (source === "--help" || !source || !destination || extra.length || !process.stdin.isTTY) {
  console.error("在交互终端运行 / Run in a terminal: node src/cli.ts old.nwbk new.nwbk");
  process.exitCode = source === "--help" ? 0 : 1;
} else {
  try {
    const input = await readFile(source).catch(() => {
      throw new ConversionError("read");
    });
    const result = await convert(await sqlite3InitModule(), schema, input, await prompt());
    await save(destination, result.bytes).catch(() => {
      throw new ConversionError("write");
    });
    console.log("转换完成，沿用原口令 / Converted with the original passphrase.", result.counts);
  } catch (error) {
    console.error(
      explain(issueOf(error), !Intl.DateTimeFormat().resolvedOptions().locale.startsWith("zh")),
    );
    process.exitCode = 1;
  }
}
