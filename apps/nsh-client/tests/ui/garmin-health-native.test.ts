import { expect, open, test } from "nsh/test";
import { choosePeriod } from "./review-flow";
import type { App } from "nsh/test";

async function reveal(app: App, selector: string, distance: number) {
  const target = app.layout(selector);
  if (!target?.clipped) return;
  try {
    await app.scroll(selector, distance);
  } catch (error) {
    if (!String(error).includes("cannot scroll by")) throw error;
  }
}

// NW_PREVIEW=garmin-health nsh test --target linux tests/ui/garmin-health-native.test.ts
// The desktop preview installs the optional signed module and stores two dated Garmin days.
test("Garmin contribution, dated observations and retained health trend", async () => {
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
    const snap = (name: string) => app.screenshot(`.nsh/garmin-health-${colorScheme}-${name}.png`);
    await app.waitFor("id:garmin-today-contribution");
    const action = "id:extension-action-garmin";
    await app.waitFor(action);
    const item = app.layout(action);
    const dock = app.layout("id:floating-dock-bar");
    if (item && dock && (item.clipped || item.y + item.height > dock.y)) {
      await app.scroll("id:pane-today", Math.max(48, item.y + item.height - dock.y + 16));
    }
    await snap("today");
    await app.press(action);
    await app.waitFor("id:native-garmin-day");
    await app.waitFor("id:garmin-metric-sleep_seconds >> text:7 时 30 分");
    await app.waitFor("id:garmin-metric-active_burned_kcal");
    await snap("day");
    await app.press("id:extension-action-garmin-day-prev");
    await app.waitFor("id:garmin-metric-sleep_seconds >> text:7 时 0 分");
    await app.press("id:extension-action-garmin-day-prev");
    await app.waitFor("id:garmin-empty-day");
    await snap("missing");
    await app.press("id:extension-action-garmin-day-next");
    await app.waitFor("id:garmin-metric-sleep_seconds >> text:7 时 0 分");
    await app.press("id:extension-action-garmin-tab-dashboard");
    await app.waitFor("id:native-garmin-dashboard");
    await app.waitFor("id:extension-sparkline");
    await app.waitFor("id:garmin-trend-average >> text:7 时 15 分");
    const chart = app.layout("id:extension-sparkline")!;
    await snap("dashboard");
    await app.press("id:extension-action-garmin-period-30");
    await app.waitFor("id:extension-sparkline");
    expect(app.layout("id:extension-sparkline")?.height).toBe(chart.height);
    await app.press("id:extension-action-garmin-trend-hrv");
    await app.waitFor("text:平均HRV");
    await app.waitFor("id:garmin-trend-average >> text:49.0 ms");
    await snap("hrv");
    await reveal(app, "id:extension-action-garmin-chart-day", 320);
    await app.press("id:extension-action-garmin-chart-day");
    await app.waitFor("id:native-garmin-day");
    await app.waitFor("id:garmin-metric-hrv_ms >> text:47 ms");
    await app.back();
    await app.waitFor("id:garmin-trend-average >> text:49.0 ms");
    expect(app.accessibility("id:extension-action-garmin-period-30")?.selected).toBe(true);
    await app.back();
    await app.press("label:回顾");
    await choosePeriod(app, "本周");
    await app.waitFor("id:garmin-review-contribution");
    await app.waitFor("text:睡眠评分");
    await reveal(app, "id:extension-action-garmin-review-dashboard", 620);
    await snap("review");
    // The extension-owned Settings slot is also indexed by the native Settings page.
    await app.press("label:今天");
    await app.press("label:设置");
    await app.waitFor("label:Garmin 健康");
    await reveal(app, "label:Garmin 健康", 580);
    await snap("settings-index");
    await app.press("label:Garmin 健康");
    await app.waitFor("id:extension-action-garmin-settings");
    await reveal(app, "id:extension-action-garmin-settings", 620);
    await snap("extension-settings");
    await app.press("id:extension-action-garmin-settings");
    await app.waitFor("label:个人 API 密钥");
    expect(app.shows("text:同步近90天")).toBe(false);
    await snap("credentials");
  }
}, 180000);
