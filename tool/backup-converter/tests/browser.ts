import assert from "node:assert/strict";
import { once } from "node:events";
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { pathToFileURL } from "node:url";
import { chromium, type Page } from "playwright-core";
import sodium from "libsodium-wrappers-sumo";
import { open, unpack } from "../src/format.ts";
import { root } from "../src/schema.ts";

const fixture = root + "tool/tests/fixtures/synthetic-0.31.72.nwbk";
const output = "dist/convert/index.html";
const html = readFileSync(output);
const server = createServer((req, res) => {
  assert.equal(req.method, "GET");
  if (req.url === "/NaviWealth/convert/" || req.url === "/NaviWealth/convert/index.html") {
    res.writeHead(200, { "Content-Type": "text/html; charset=utf-8" }).end(html);
  } else res.writeHead(404).end();
});
const browser = await chromium.launch({
  executablePath: process.env.CHROME_BIN || "/usr/bin/chromium",
});
const password = "synthetic baseline";
async function convert(page: Page) {
  await page.fill("#password", password);
  const downloaded = page.waitForEvent("download");
  await page.click("#convert");
  await page.waitForSelector("#result");
  const file = await downloaded;
  assert.equal(file.suggestedFilename(), "synthetic-0.31.72-1.0.0.nwbk");
  assert.equal(await page.inputValue("#password"), "");
  const bytes = readFileSync(await file.path());
  await sodium.ready;
  const key = new TextEncoder().encode(password);
  const after = unpack(open(bytes, key, 4));
  const before = unpack(open(readFileSync(fixture), key, 2));
  assert.deepEqual(after.photos, before.photos);
  assert.equal(after.count, 3);
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
}

try {
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const url = "http://127.0.0.1:" + (server.address() as AddressInfo).port + "/NaviWealth/convert/";
  const page = await browser.newPage({
    locale: "zh-CN",
    viewport: { width: 360, height: 780 },
    hasTouch: true,
  });
  const requests: string[] = [];
  // Chromium reports local blob workers as requests, even in offline mode.
  page.on("request", (req) => {
    if (!req.url().startsWith("blob:")) requests.push(req.url());
  });
  page.on("pageerror", (error) => {
    throw error;
  });
  await page.goto(url);
  const saved = page.waitForEvent("download");
  await page.click("#offline");
  assert.deepEqual(readFileSync(await (await saved).path()), html);
  await page.context().setOffline(true);
  requests.length = 0;
  await page.setInputFiles("#file", fixture);
  await page.fill("#password", "wrong password");
  await page.click("#convert");
  await page.getByText(/口令不正确/).waitFor();
  assert.equal(await page.inputValue("#password"), "");
  await convert(page);
  await page.click("#again");
  assert.equal(await page.inputValue("#file"), "");
  assert.deepEqual(requests, []);

  await page.goto(pathToFileURL(output).href);
  requests.length = 0;
  await page.click("#lang");
  await page.click("#theme");
  await page.setInputFiles("#file", fixture);
  await page.fill("#password", password);
  await page.evaluate(() => {
    document.getElementById("convert")!.click();
    document.getElementById("cancel")!.click();
  });
  assert.equal(await page.inputValue("#password"), "");
  await convert(page);
  await page.getByText("Backup verified").waitFor();
  assert.deepEqual(requests, []);
  console.log("Pages and offline HTML: converted with networking disabled; no network requests.");
} finally {
  await browser.close();
  server.close();
}
