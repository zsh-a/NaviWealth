import { expect, open, test } from "nsh/test";
import type { App } from "nsh/test";

async function reveal(app: App, selector: string, distance: number) {
  try {
    await app.scroll(selector, distance);
  } catch (error) {
    if (!String(error).includes("cannot scroll by")) throw error;
  }
}

test("Unified native settings and connection details", async () => {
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
    const snap = (name: string) => app.screenshot(`.nsh/settings-${colorScheme}-${name}.png`);
    await app.waitFor("label:Settings");
    await app.press("label:Settings");
    await app.waitFor("id:settings-index");
    expect(app.shows("label:Garmin 健康")).toBe(false);
    expect(app.shows("label:/^Garmin, /")).toBe(false);
    await snap("root");
    await app.press("label:/^Body profile & goals, /");
    await app.waitFor("label:Height");
    await snap("you");
    await reveal(app, "text:Goals", 650);
    await app.waitFor("text:Daily calorie goal");
    await snap("goals");
    await app.press("label:Back");
    await reveal(app, "text:Personal Agent", 460);
    expect(app.shows("text:Data flow")).toBe(false);
    await reveal(app, "id:settings-scroll", -400);
    await app.press("label:Web search");
    await app.waitFor("task-sheet >> label:API key");
    expect(app.shows("task-sheet >> text:Not set up")).toBe(false);
    await snap("search");
    await app.press("task-sheet >> label:Close");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.press("label:Saved memories");
    await app.press("text:Add memory");
    await app.waitFor("label:Memory text");
    expect(app.shows("Save memory")).toBe(true);
    await snap("memories-editor");
    await app.press("task-sheet >> label:Close");
    await app.waitFor("task-sheet", { state: "gone" });
    await snap("memories");
    await app.press("label:Back");
    await reveal(app, "id:settings-scroll", 900);
    await app.press("label:/^Appearance, /");
    await app.waitFor("id:theme-option-iris");
    await snap("appearance");
    await app.press("id:theme-option-jade");
    await app.press("id:theme-option-iris");
    await app.press("label:Back");
    await reveal(app, "id:settings-scroll", 600);
    await app.press("label:/^About NaviWealth, /");
    await app.waitFor("text:NaviWealth");
    await app.waitFor("label:/^Diagnostics & logs/");
    await snap("updates");
    await app.press("label:Back");
  }
}, 120000);
