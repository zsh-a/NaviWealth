import { expect, open, test } from "nsh/test";
import type { App } from "nsh/test";

async function reveal(app: App, selector: string, distance: number) {
  try {
    await app.scroll(selector, distance);
  } catch (error) {
    if (!String(error).includes("cannot scroll by")) throw error;
  }
}

// NW_PREVIEW_ROUTE=assistant-extension nsh test --target linux tests/ui/assistant-extension-native.test.ts
// Uses the real manifest check, pending card and atomic install receipt, with
// synthetic owner input and no model request.
test("V5 AI extension proposal and explicit install review", async () => {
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
    const snap = (name: string) =>
      app.screenshot(`.nsh/v5-ai-extension-${colorScheme}-${name}.png`);
    await app.waitFor("text:Event contribution probe");
    await app.waitFor("text:Review extension");
    await reveal(app, "text:Event contribution probe", -640);
    await snap("proposal");
    await reveal(app, "text:Event contribution probe", 600);
    await app.waitFor("text:Metadata checked · not executed");
    await snap("metadata");
    await app.press("text:Edit proposal");
    expect(app.value("label:Message")).toContain(
      "Revise the pending extension Event contribution probe",
    );
    await snap("revise");
    await app.clear("label:Message");
    await app.press("text:Review extension");
    await app.waitFor("text:Install and enable");
    await snap("install");
    await app.back();
    await app.waitFor("text:Metadata checked · not executed");
    await app.press("text:Review extension");
    await app.waitFor("text:Install and enable");
    await reveal(app, "text:Mounts", 600);
    await snap("permissions");
    await app.press("text:Install and enable");
    await app.waitFor("text:Extension confirmed");
    expect(app.shows("text:Review extension")).toBe(false);
    await snap("receipt");
    await app.press("label:Back");
    await app.waitFor("id:native-today-overview");
    await app.waitFor("text:Check A");
    const check = app.layout("text:Check A");
    const dock = app.layout("label:Records");
    if (check && dock && (check.clipped || check.y + check.height >= dock.y)) {
      await reveal(app, "id:pane-today", check.y + check.height - dock.y + 64);
    }
    await snap("quick-log");
    await app.press("text:Check A");
    await app.waitFor("text:Logged · Check A");
    await app.waitFor("text:1 / 2");
  }
}, 120000);
