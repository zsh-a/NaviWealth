import { expect, open, test } from "nsh/test";
import type { App } from "nsh/test";

async function reveal(app: App, selector: string, distance: number) {
  try {
    await app.scroll(selector, distance);
  } catch (error) {
    if (!String(error).includes("cannot scroll by")) throw error;
  }
}

// NW_PREVIEW=extension-scopes,holdings nsh test --target linux tests/extension-scopes-native.test.ts
// Native scoped contributions, actual synthetic ledger values; extensions feature required.
test("Scoped extension contributions and owner dismissal", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("..", {
      locale: "en-US",
      width: colorScheme === "light" ? 390 : 360,
      height: colorScheme === "light" ? 844 : 640,
      colorScheme, reducedMotion: true, network: {}, host: {params:{testMode:true}},
    });
    const snap = (name: string) => app.screenshot(`.nsh/v5-scoped-${colorScheme}-${name}.png`);
    await app.waitFor("text:¥44.00");
    await app.waitFor("text:Renewal service 预计 2 天后续费");
    await reveal(app,"text:订阅",colorScheme === "light" ? 380 : 620);
    await snap("suggestion");
    await app.press("text:Dismiss");
    await app.waitFor("text:Renewal service 预计 2 天后续费", {state:"gone"});
    await app.press("text:Open extension page");
    await app.waitFor("text:订阅明细");
    await snap("page");
    expect(app.shows("text:Open extension page")).toBe(false);
    await app.press("label:Back");
    await app.press("label:Records");
    await app.press("label:/^Recorded lunch, −¥31.50/");
    await app.waitFor("text:Confirmed expense");
    await reveal(app,"text:Confirmed expense",360);
    await snap("record");
    await app.press("task-sheet >> label:Close");
    await app.waitFor("task-sheet", {state:"gone"});
    await app.press("label:Assets");
    await app.press("label:/^Renewal card, /");
    await app.waitFor("text:订阅扣款");
    await reveal(app,"text:订阅扣款",360);
    await snap("account");
    await app.press("label:Back");
    await app.press("label:/ETF, /");
    await app.waitFor("text:Position snapshot");
    await reveal(app,"text:Position snapshot",420);
    await snap("holding");
    await app.press("label:Back");
    await app.press("label:Review");
    await app.press("text:This week");
    await app.waitFor("text:Selected period");
    await reveal(app,"text:Selected period",620);
    await snap("review");
    await app.press("label:Today");
    await app.press("label:Settings");
    await reveal(app,"text:Connections",530);
    await app.press("text:Extensions");
    await app.press("text:订阅追踪");
    await app.waitFor("text:订阅分布");
    await reveal(app,"text:订阅分布",colorScheme === "light" ? 630 : 930);
    await snap("settings");
  }
}, 180000);
