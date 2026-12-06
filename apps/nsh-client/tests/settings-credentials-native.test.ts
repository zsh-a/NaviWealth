import { expect, open, test } from "nsh/test";
import type { App } from "nsh/test";

async function reveal(app: App, selector: string, distance: number) {
  try {
    await app.scroll(selector, distance);
  } catch (error) {
    if (!String(error).includes("cannot scroll by")) throw error;
  }
}

test("V5 model and backup credential decisions", async () => {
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
    const snap = (name: string) => app.screenshot(`.nsh/v5-credentials-${colorScheme}-${name}.png`);
    await app.press("label:Settings");
    await app.press("label:/^Model account, /");
    await app.waitFor("label:Base URL");
    await snap("model");
    await reveal(app, "label:Base URL", 540);
    await snap("model-save");
    await app.press("label:Back");
    await reveal(app, "text:Connections", 540);
    await app.press("label:/^Backup & restore, /");
    await app.waitFor("label:Backup passphrase");
    await snap("backup");
    await app.type("label:Backup passphrase", "test backup key");
    await app.type("label:Confirm backup passphrase", "different key");
    await app.waitFor("text:The passphrases do not match.");
    expect(app.enabled("text:Save passphrase")).toBe(false);
    await reveal(app, "text:Encryption", 320);
    await snap("mismatch");
    await app.clear("label:Confirm backup passphrase");
    await app.type("label:Confirm backup passphrase", "test backup key");
    await app.press("text:Save passphrase");
    await app.waitFor("text:Backup passphrase saved");
    expect(app.shows("text:The passphrases do not match.")).toBe(false);
    await snap("saved");
  }
}, 120000);
