import { expect, open, test } from "nsh/test";
import type { App } from "nsh/test";
import manifest from "../../../extensions/events/manifest.json";

async function reveal(app: App, selector: string, distance: number) {
  try {
    await app.scroll(selector, distance);
  } catch (error) {
    if (!String(error).includes("cannot scroll by")) throw error;
  }
}

// NW_PREVIEW=extension-upgrade nsh test --target linux tests/events-native.test.ts
// Requires a development build with the extensions feature enabled.
test("V5 native event and extension management surfaces", async () => {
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
    const snap = (name: string) => app.screenshot(`.nsh/v5-events-${colorScheme}-${name}.png`);
    await app.waitFor("text:咖啡 +1 杯");
    await app.press("label:Settings");
    await reveal(app, "text:Connections", 530);
    await app.press("text:Extensions");
    await app.press("text:通用事件");
    const candidate = { format: 2, manifest, script: "", contracts: [] };
    app.onPick(() => [{
      name: "events.nwx",
      type: "application/json",
      data: new TextEncoder().encode(JSON.stringify(candidate)),
    }]);
    await app.press("text:Update from file");
    await app.waitFor("text:v1.0.0 → v2.0.1");
    await snap("update");
    await reveal(app, "text:Mounts", 560);
    await app.waitFor("text:New permissions");
    await snap("update-grants");
    await app.press("text:Apply update");
    await app.waitFor("text:Manage event kinds");
    await app.waitFor("text:Export extension & data");
    await reveal(app, "text:Data", colorScheme === "light" ? 850 : 1150);
    await snap("export-action");
    app.onDialog((dialog) => {
      if (dialog.title === "Export extension") return "Extension and data";
      if (dialog.title === "Export readable data?") {
        expect(dialog.message).toContain("unencrypted JSON");
        return "Cancel";
      }
      return null;
    });
    await app.press("text:Export extension & data");
    expect(app.shows("text:Extension data exported")).toBe(false);
    app.onDialog(() => null);
    await reveal(app, "text:Permissions", 620);
    await app.waitFor("text:Rollback to v1.0.0");
    await snap("versions");
    await app.press("text:Rollback to v1.0.0");
    await app.waitFor("text:v2.0.1 → v1.0.0");
    await snap("rollback");
    await app.press("text:Cancel"); // Inspection does not change the current version.
    await app.waitFor("text:Manage event kinds");
    await app.press("label:Back");
    await app.press("label:Back");
    await app.press("label:Back");
    await app.waitFor("text:咖啡 +1 杯");
    await reveal(app, "text:开始记录", 460);
    await snap("quick-log");
    await app.press("text:咖啡 +1 杯");
    await app.waitFor("text:Logged · 咖啡 +1 杯");
    await snap("toast");
    await app.press("label:Records");
    await app.press("text:事件");
    await app.waitFor("text:咖啡");
    await app.press("text:咖啡");
    await app.waitFor("id:extension-action-record-open");
    await app.press("id:extension-action-record-open");
    await app.waitFor("task-sheet >> text:Details");
    await snap("detail");
    await app.press("task-sheet >> label:Close");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.press("label:Back");
    await app.press("label:Review");
    await app.press("text:本周");
    await app.waitFor("id:extension-action-open-events");
    await reveal(app, "id:extension-action-open-finance", 600);
    await snap("review");
    await app.press("label:Today");
    await app.press("label:Settings");
    await reveal(app, "text:Connections", 530);
    await app.press("text:Extensions");
    await app.waitFor("id:extension-events");
    await snap("extensions");
    await app.press("text:通用事件");
    await app.waitFor("text:Manage event kinds");
    await snap("extension-detail");
    await app.press("text:Manage event kinds");
    await app.waitFor("task-sheet >> text:Event kinds");
    await snap("kinds");
    await app.press("text:Add event kind");
    await app.waitFor("label:Event kind name");
    await app.type("label:Event kind name", "Reading");
    await app.press("text:Duration");
    await snap("kind-form");
    await app.press("text:Save event kind");
    await app.waitFor("text:Reading");
    expect(app.shows("text:Duration · +15 min · Quick log")).toBe(true);
  }
}, 180000);
