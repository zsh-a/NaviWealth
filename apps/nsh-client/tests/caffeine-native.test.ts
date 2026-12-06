import { expect, open, test } from "nsh/test";
import type { App } from "nsh/test";

async function reveal(app: App, selector: string, distance: number) {
  try {
    await app.scroll(selector, distance);
  } catch (error) {
    if (!String(error).includes("cannot scroll by")) throw error;
  }
}

// Extension-enabled development build:
// NW_PREVIEW=caffeine nsh test --target linux tests/caffeine-native.test.ts
// The flag checks and installs the real sample with a synthetic owner pair grant.
test("V5 native caffeine estimate and storage-backed settings", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("..", {
      locale: "en-US",
      width: colorScheme === "light" ? 390 : 360,
      height: colorScheme === "light" ? 844 : 640,
      colorScheme,
      reducedMotion: true,
      network: {},
      host: { params: { testMode: true } },
    });
    const snap = (name: string) => app.screenshot(`.nsh/v5-caffeine-${colorScheme}-${name}.png`);
    await app.waitFor("text:咖啡 +1 杯");
    await app.press("text:咖啡 +1 杯");
    await app.waitFor("text:Logged · 咖啡 +1 杯");
    await app.press("text:咖啡 +1 杯");
    await app.waitFor("text:190 mg");
    await reveal(app, "text:今日咖啡因", colorScheme === "light" ? 500 : 350);
    await snap("today");
    await app.press("Open extension page");
    await app.waitFor("id:extension-control-limitMg >> text:250 mg");
    await reveal(app, "text:估算设置", 300);
    await snap("page");
    await app.press("label:Increase 每日个人上限");
    await app.waitFor("id:extension-control-limitMg >> text:275 mg");
    await app.press("label:Increase 每杯咖啡因");
    await app.waitFor("text:200 / 275");
    await snap("edited");
    await app.press("label:Back");
    await app.waitFor("text:200 mg");
    expect(app.shows("text:200 / 275")).toBe(true);
    await app.press("label:Settings");
    await reveal(app, "text:Connections", 500);
    await app.press("text:Extensions");
    await app.press("text:咖啡因估算");
    await app.waitFor("id:extension-control-limitMg >> text:275 mg");
    await reveal(app, "text:估算设置", colorScheme === "light" ? 500 : 850);
    await snap("settings");
    await app.waitFor("text:Shared access");
    await reveal(app, "text:Read from 通用事件", colorScheme === "light" ? -460 : -330);
    await snap("reader-grant");
    await app.press("label:Back");
    await app.press("text:通用事件");
    await app.waitFor("text:Allow 咖啡因估算 to read");
    await reveal(app, "text:Shared access", colorScheme === "light" ? 500 : 850);
    await snap("provider-grant");
    await app.press("text:Allow 咖啡因估算 to read");
    await app.press("label:Back");
    await app.press("text:咖啡因估算");
    await app.waitFor("text:Waiting for dependency");
    expect(app.shows("text:Open extension page")).toBe(false);
    await snap("dependency-revoked");
    await app.press("label:Back");
    await app.press("label:Back");
    await app.press("label:Back");
    await app.waitFor("text:咖啡 +1 杯");
    await app.waitFor("text:今日咖啡因", {state:"gone"});
  }
}, 180000);
