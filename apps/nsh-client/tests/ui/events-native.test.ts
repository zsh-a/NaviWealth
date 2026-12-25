import { expect, open, test } from "nsh/test";
import { choosePeriod } from "./review-flow";
import type { App } from "nsh/test";

async function reveal(app: App, selector: string, distance: number) {
  try {
    await app.scroll(selector, distance);
  } catch (error) {
    if (!String(error).includes("cannot scroll by")) throw error;
  }
}

// Native controls inside a newly expanded disclosure can be below the fold.
async function revealControl(app: App, selector: string, height: number) {
  await app.waitFor(selector);
  const target = app.layout(selector);
  if (target && (target.clipped || target.y < 60 || target.y + target.height > height - 40)) {
    await reveal(app, selector, target.y + target.height / 2 - height / 2);
  }
}

// NW_PREVIEW=events nsh test --target linux tests/ui/events-native.test.ts
// Sample the installed signed events extension in the real renderer. NSH's
// scripted file picker is headless-only: signed file update and
// export/consent are exercised in extension_versions.rs and extension_export.rs.
test("V5 native event and extension management surfaces", async () => {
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
    const height = colorScheme === "light" ? 844 : 640;
    const snap = (name: string) => app.screenshot(`.nsh/v5-events-${colorScheme}-${name}.png`);
    await app.waitFor("label:咖啡 +1 杯");
    await app.press("label:Settings");
    await reveal(app, "text:Personal Agent", 530);
    await app.press("text:Extensions");
    await app.press("text:日常追踪");
    await app.waitFor("text:Open extension page");
    expect(app.shows("text:Update from file")).toBe(false);
    await snap("extension-detail");
    await revealControl(app, "label:/^Package, /", height);
    await app.press("label:/^Package, /");
    await revealControl(app, "text:Update from file", height);
    await snap("package-actions");
    await revealControl(app, "label:/^Package, /", height);
    await app.press("label:/^Package, /");
    await revealControl(app, "label:/^Data & activity, /", height);
    await app.press("label:/^Data & activity, /");
    await revealControl(app, "text:Export extension & data", height);
    await snap("export-action");
    await app.press("label:Back");
    await app.press("label:Back");
    await app.press("label:Back");
    await app.waitFor("label:咖啡 +1 杯");
    await revealControl(app, "label:咖啡 +1 杯", height - 60);
    await snap("quick-log");
    await app.waitFor("label:理发");
    const sort = "id:extension-action-sort-trackers";
    const handle = "id:tracker-drag-coffee";
    await app.longPress("id:tracker-open-coffee");
    await app.waitFor(handle);
    await app.press(sort);
    await app.waitFor("id:tracker-open-coffee");
    await app.press("id:extension-action-tracker-options");
    await app.waitFor(sort);
    await app.press(sort);
    await revealControl(app, "id:tracker-drag-haircut", height - 60);
    await app.dragAndHold(handle, { x: 0, y: 102 });
    await snap("drag");
    await app.drop();
    await app.waitFor(handle);
    await app.wait(300);
    expect(app.layout(handle)!.y > app.layout("id:tracker-drag-haircut")!.y).toBe(true);
    await snap("sorted");
    const haircut = app.layout("id:tracker-drag-haircut")!.y;
    await app.press("label:Pin · 理发");
    await app.waitFor("label:Unpin · 理发");
    expect(app.layout("id:tracker-drag-haircut")!.y).toBe(haircut);
    await snap("pinned");
    await app.press("label:Unpin · 理发");
    await app.waitFor("label:Pin · 理发");
    expect(app.layout("id:tracker-drag-haircut")!.y).toBe(haircut);
    await app.press(sort);
    await revealControl(app, "label:咖啡 +1 杯", height - 60);
    await app.longPress("label:咖啡 +1 杯");
    await app.waitFor("task-sheet >> label:Value");
    expect(app.shows("text:Logged · 咖啡 +1 杯")).toBe(false);
    const value = "task-sheet >> label:Value";
    await app.clear(value);
    await app.type(value, "0");
    await app.submit(value);
    await app.waitFor("text:Enter a whole number from 1 to 1,000,000.");
    await app.clear(value);
    await app.type(value, "2");
    await app.submit(value);
    await app.waitFor("task-sheet", { state: "gone" });
    await app.waitFor("text:Logged · 咖啡 +2 杯");
    await app.press("text:Undo");
    await app.waitFor("text:Undone");
    await app.press("label:咖啡 +1 杯");
    await app.waitFor("text:Logged · 咖啡 +1 杯");
    await snap("toast");
    await app.press("label:Records");
    await app.press("label:Record type: Event");
    await app.waitFor("text:咖啡");
    await app.press("text:咖啡");
    await app.waitFor("task-header >> text:/日常追踪/");
    await snap("detail");
    await app.press("task-sheet >> label:Close");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.press("label:Review");
    await choosePeriod(app, "Week to date");
    await app.waitFor("id:extension-action-open-events");
    await reveal(app, "id:extension-action-open-events", 600);
    await snap("review");
    await app.press("label:Today");
    await app.press("label:Settings");
    await reveal(app, "text:Personal Agent", 530);
    await app.press("text:Extensions");
    await app.waitFor("id:extension-events");
    await snap("extensions");
    await app.press("text:日常追踪");
    await app.waitFor("text:Open extension page");
    await snap("extension-detail");
    await app.press("text:Open extension page");
    await app.waitFor("id:extension-action-add-tracker");
    await snap("kinds");
    await app.press("id:extension-action-add-tracker");
    await app.waitFor("id:extension-action-template-reading");
    await app.press("id:extension-action-template-reading");
    await app.waitFor("label:Tracker name");
    await snap("kind-form");
    await app.press("text:Save tracker");
    await app.waitFor("text:Reading");
    expect(app.shows("text:+15 min")).toBe(true);
  }
}, 180000);
