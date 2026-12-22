import { expect, open } from "nsh/test";

// Runs on the Android development host as well as headless: real tap/drag
// events exercise the production chart's responder and the surrounding scroll.
export async function verifyCharts(capture: boolean) {
  const app = await open("../fixtures/native-chart.tsx", {
    locale: "zh-CN",
    colorScheme: "light",
    reducedMotion: true,
  });
  const read = (amount: string, day: string) =>
    app.waitUntil(
      () =>
        app.accessibility("id:extension-trend-readout")?.label === amount &&
        app.accessibility("id:trend-date")?.label === day,
    );
  await read("CNY 200.97", "2026-12-05");
  const chart = app.layout("id:trend-inspector");
  if (!chart) throw new Error("chart layout missing");
  await app.press("id:trend-inspector", {
    position: { x: chart.width * 0.03, y: chart.height * 0.5 },
  });
  await read("CNY 100.23", "2026-12-01");
  await app.press("id:extension-action-chart-range");
  await app.waitFor("id:chart-anchor");
  await app.press("id:extension-action-chart-next");
  await read("CNY 125.41", "2026-12-02");
  await app.waitFor("text:相隔 1 天 · +¥25.18");
  expect(app.accessibility("id:chart-anchor")?.label).toBe("2026-12-01");
  await app.press("id:extension-action-chart-prev");
  await read("CNY 100.23", "2026-12-01");
  // From the middle to the right hand sample. Exact values, not coordinates,
  // survive release; diagonal/vertical movements belong to the page instead.
  await app.drag("id:trend-inspector", { x: chart.width * 0.23, y: 0 });
  await read("CNY 180.12", "2026-12-04");
  if (capture) await app.screenshot(".nsh/chart-native-selected.png");
  await app.drag("id:trend-inspector", { x: 0, y: -85 });
  await read("CNY 180.12", "2026-12-04");
  // GTK's native test agent drives a mouse, not a finger: even an ordinary
  // row does not pan with a mouse drag. Verify non-interception by scrolling
  // the containing native Scroll there. Android/headless must pan on drag.
  if (app.accessibility("id:chart-fixture-scroll")?.label === "linux") {
    await app.scroll("id:chart-fixture-scroll", 85);
  }
  expect(app.layout("id:trend-inspector")?.y).toBeLessThan(chart.y);
  await app.scroll("id:chart-fixture-scroll", -120);
  await read("CNY 180.12", "2026-12-04");
  // Selection of a missing day is explicit, not the nearest observed amount.
  await app.press("id:trend-inspector", {
    position: { x: chart.width * 0.5, y: chart.height * 0.5 },
  });
  await read("—", "2026-12-03");
  await app.press("id:extension-action-trend-reset");
  await read("CNY 200.97", "2026-12-05");
  await app.waitFor("id:chart-anchor", { state: "gone" });
  const flow = app.layout("id:allocation-flow-canvas");
  if (!flow) throw new Error("allocation chart missing");
  await app.press("id:allocation-flow-canvas", {
    position: { x: flow.width * 0.5, y: flow.height * 0.24 },
  });
  await app.waitUntil(() => app.accessibility("id:chart-allocation-selected")?.label === "holding");
  if (capture) await app.screenshot(".nsh/chart-native-allocation.png");
  await app.press("id:allocation-node-cash");
  await app.waitUntil(() => app.accessibility("id:chart-allocation-selected")?.label === "cash");
}
