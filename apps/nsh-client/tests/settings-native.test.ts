import { expect, open, test } from "nsh/test";
import type { App } from "nsh/test";

async function reveal(app: App, selector: string, distance: number) {
  try {
    await app.scroll(selector, distance);
  } catch (error) {
    if (!String(error).includes("cannot scroll by")) throw error;
  }
}

test("V5 native Settings and connection details", async () => {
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
    const snap = (name: string) => app.screenshot(`.nsh/v5-settings-${colorScheme}-${name}.png`);
    await app.press("label:Settings");
    await app.waitFor("id:settings-status");
    await snap("root");
    await app.press("label:/^Body profile · Goals · Budget, /");
    await app.waitFor("label:Height");
    await snap("you");
    await reveal(app, "text:Goals", 650);
    await app.waitFor("text:Daily calorie goal");
    await snap("goals");
    await app.press("label:Back");
    await reveal(app, "text:Connections", 460);
    await app.waitFor("text:Data & privacy");
    await app.press("label:/^Data flow, /");
    await app.waitFor("text:This phone");
    await snap("data-flow");
    await reveal(app, "text:Web search (Brave)", 260);
    await app.press("label:Adjust Web search (Brave)");
    await app.waitFor("label:Brave Search API key");
    await snap("search");
    await app.press("label:Back");
    await reveal(app, "text:Garmin", 350);
    await app.press("label:Adjust Garmin");
    await app.waitFor("label:Personal API key");
    await snap("garmin");
    await app.press("label:Back");
    await reveal(app, "text:Smart scale", 350);
    await app.press("label:Adjust Smart scale");
    await app.waitFor("text:No confirmed measurement");
    await snap("scale");
    await app.press("label:Back");
    await app.press("label:Back");
    await reveal(app, "text:AI & extensions", 480);
    await app.press("label:/^Saved memories, /");
    await app.waitFor("label:Memory text");
    expect(app.shows("Save memory")).toBe(true);
    await snap("memories");
  }
}, 120000);
