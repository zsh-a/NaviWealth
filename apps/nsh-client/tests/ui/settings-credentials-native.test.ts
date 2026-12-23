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
    const app = await open("../..", {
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
    await app.press("label:What the test checks");
    await app.waitFor("text:/^One request checks/");
    await app.press("label:What the test checks");
    await app.waitFor("text:/^One request checks/", { state: "gone" });
    await app.press("label:Back");
    await reveal(app, "text:Personal Agent", 540);
    await app.press("label:/^Storage & backup, /");
    await app.waitFor("text:Export backup file");
    await snap("backup");
    await app.press("text:Export backup file");
    await app.waitFor("label:Backup passphrase");
    await snap("encryption");
    await app.type("label:Backup passphrase", "test backup key");
    await app.type("label:Confirm backup passphrase", "different key");
    await app.waitFor("text:The passphrases do not match.");
    expect(app.enabled("text:Save passphrase")).toBe(false);
    await reveal(app, "label:Confirm backup passphrase", 320);
    await snap("mismatch");
    await app.clear("label:Confirm backup passphrase");
    await app.type("label:Confirm backup passphrase", "test backup key");
    await app.press("text:Save passphrase");
    await app.waitFor("text:Backup passphrase saved");
    expect(app.shows("text:The passphrases do not match.")).toBe(false);
    await snap("saved");
    await app.press("label:Back");
    await app.press("label:/^WebDAV folder, /");
    await app.waitFor("label:WebDAV folder");
    await snap("webdav");
  }
}, 120000);

test("Saved model profiles expose a clear default and separate edit actions", async () => {
  const firstID = "0123456789abcdef0123456789abcdef";
  const secondID = "1123456789abcdef0123456789abcdef";
  const revision = "fedcba9876543210fedcba9876543210";
  const models = [
    {
      id: firstID,
      name: "Everyday assistant",
      credential_revision: revision,
      account: {
        provider: "anthropic",
        base_url: "https://api.anthropic.com/v1",
        model: "claude-opus-5-5",
      },
    },
    {
      id: secondID,
      name: "Local assistant",
      account: {
        provider: "open_ai_responses",
        base_url: "http://localhost:8080/v1",
        model: "local-image-model",
      },
    },
  ];
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("../..", {
      locale: "en-US",
      width: colorScheme === "light" ? 390 : 360,
      height: colorScheme === "light" ? 844 : 640,
      colorScheme,
      reducedMotion: true,
      network: {},
      storage: {
        "fixture.settings": JSON.stringify({ models, active_model: firstID }),
        [`nw.1.secret.model-key.${firstID}.${revision}`]: "synthetic-test-key",
      },
      host: { params: { testMode: true } },
    });
    await app.press("label:Settings");
    await app.press("label:/^Model account, /");
    await app.waitFor("text:Current default");
    const snap = (name: string) => app.screenshot(`.nsh/models-${colorScheme}-${name}.png`);
    await snap("manager");
    await app.press("label:Use Local assistant");
    await app.waitFor("label:Use Everyday assistant");
    await snap("switched");
    await app.press("label:Edit model Local assistant");
    await app.press("text:/^Advanced · /");
    await app.waitFor("label:Profile name");
    await snap("editor");
    await app.press("label:Back");
    await app.press("label:Back");
    await app.press("label:Back");
    await app.press("label:Personal Agent");
    await app.press("label:Threads");
    await app.waitFor("label:/^Switch model, /");
    await app.press("label:/^Switch model, /");
    await app.waitFor("text:Manage models");
    await snap("picker");
    await app.press("label:/^Use model, Everyday assistant/");
    await app.waitFor("task-sheet", { state: "gone" });
  }
}, 120000);
