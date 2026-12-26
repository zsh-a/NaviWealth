import { expect, open, test } from "nsh/test";
import { choosePeriod } from "./review-flow";

// NW_PREVIEW=account,meals,finance,assets,holdings,goal,weights,event-review nsh test --target linux tests/ui/design-system-native.test.ts
// Exercise the actual tab providers with the app’s synthetic local preview data.
test("shared visual system across tabs and asset details", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("../..", {
      locale: "zh-CN",
      width: colorScheme === "light" ? 390 : 360,
      height: colorScheme === "light" ? 844 : 780,
      colorScheme,
      reducedMotion: true,
      network: {},
      host: { params: { testMode: true } },
    });
    await app.waitFor("id:extension-action-calorie-goal");
    await app.waitFor("id:extension-action-body");
    expect(app.shows("id:extension-action-garmin")).toBe(false);
    expect(app.layout("label:今天")?.clipped).toBe(false);
    await app.screenshot(`.nsh/design-system-today-${colorScheme}.png`);
    await app.press("label:记录");
    await app.waitFor("id:extension-action-record-0");
    await app.screenshot(`.nsh/design-system-records-${colorScheme}.png`);
    await app.press("label:资产");
    await app.waitFor("id:asset-net-worth");
    await app.waitFor("id:trend-inspector");
    await app.screenshot(`.nsh/design-system-assets-${colorScheme}.png`);
    await app.scroll("id:pane-assets", 360);
    await app.press("text:沪深300ETF");
    await app.waitFor("id:asset-holding-value");
    await app.waitFor("id:extension-action-holding-record");
    await app.screenshot(`.nsh/design-system-holding-${colorScheme}.png`);
    await app.back();
    await app.waitFor("id:asset-net-worth");
    await app.press("label:回顾");
    // The local preview seeds its meals today, not in the default prior week.
    await choosePeriod(app, "本周");
    await app.waitFor("id:extension-action-show-intake");
    await app.waitFor("id:extension-action-show-weight");
    expect(app.layout("label:回顾")?.clipped).toBe(false);
    await app.screenshot(`.nsh/design-system-review-${colorScheme}.png`);
    await app.press("id:extension-action-show-intake");
    await app.waitFor("id:extension-action-open-intake");
    await app.press("id:extension-action-open-intake");
    await app.waitFor("id:extension-action-open-calorie-goal");
    await app.screenshot(`.nsh/review-body-${colorScheme}.png`);
    await app.press("id:review-choose-period");
    await app.waitFor("text:/^前期完整区间/");
    await app.press("id:extension-action-close-review-calendar");
    await app.waitFor("id:review-calendar", {state: "gone"});
    await app.back();
    await app.waitFor("id:extension-action-show-spending");
    await app.press("id:extension-action-show-spending");
    await app.waitFor("id:extension-action-open-finance");
    await app.press("id:extension-action-open-finance");
    await app.waitFor("id:extension-action-open-spending-categories");
    await app.screenshot(`.nsh/review-finance-${colorScheme}.png`);
    await app.press("id:review-choose-period");
    await app.waitFor("text:/^对比期间/");
  }
}, 180000);
