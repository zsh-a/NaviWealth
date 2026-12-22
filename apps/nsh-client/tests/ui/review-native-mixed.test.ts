import { expect, open, test } from "nsh/test";
import type { App } from "nsh/test";
import { shownPeriod } from "./review-flow";

// A real local meal migration exercises the same Rust review service as the
// installed app. No mocked NativePages responses or old View protocol.
const meals = [
  { day: "2026-12-04", title: "本周午餐", grams: 300 },
  { day: "2026-12-03", title: "周四晚餐", grams: 500 },
  { day: "2026-11-24", title: "前周午餐", grams: 180 },
].map((meal, index) => ({
  id: `native-review-${index}`,
  day: meal.day,
  logged_at_ms: Date.parse(`${meal.day}T12:00:00Z`),
  slot: meal.day === "2026-12-03" ? "dinner" : "lunch",
  title: meal.title,
  foods: [
    {
      id: 1,
      name: "米饭",
      grams: meal.grams,
      per_100g: { kcal: 100, protein: 4, carbs: 20, fat: 1 },
      source: { kind: "manual" },
    },
  ],
}));

/** Days are chosen on the plot: one column for each day shown. */
async function inspect(app: App, column: number, count = 7) {
  const plot = app.layout("id:review-day-inspector");
  if (!plot) throw new Error("daily plot missing");
  await app.press("id:review-day-inspector", {
    position: { x: (plot.width * (column + 0.5)) / count, y: plot.height / 2 },
  });
}

test("native TSX Review queries, exact days, retained period and feature navigation", async () => {
  const app = await open("../..", {
    locale: "en-US",
    clock: { time: Date.parse("2026-12-05T12:00:00Z") },
    colorScheme: "light",
    platform: "android",
    reducedMotion: true,
    storage: { "fixture.meals": JSON.stringify({ version: 1, meals }) },
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("label:Personal Agent");
  await app.press("label:Review");
  await app.waitFor("id:native-review-overview");
  await app.waitFor("id:extension-action-toggle-unrecorded");
  expect(app.shows("id:extension-action-open-body")).toBe(false);
  const reveal = async (id: string) => {
    const selector = "id:extension-action-" + id;
    if (!app.shows(selector)) {
      await app.press("id:extension-action-toggle-unrecorded");
    }
    await app.waitFor(selector);
  };
  // Releasing a swipe over the title must not also open the date picker.
  await app.drag("id:review-presented-period", { x: 64, y: 2 });
  await app.waitFor("text:2 weeks ago");
  expect(app.shows("label:Jump to date")).toBe(false);
  await app.press("id:review-choose-period");
  await app.waitFor("label:Jump to date");
  await app.press("label:Jump to date");
  await app.waitFor("task-sheet >> id:date-2026-11-21");
  await app.press("task-sheet >> label:Close");
  await app.waitFor("task-sheet", { state: "gone" });
  expect(shownPeriod(app)).toEqual({ unit: "week", back: 2 });
  await app.press("label:Jump to date");
  await app.waitFor("task-sheet >> text:Yesterday");
  await app.press("task-sheet >> text:Yesterday");
  await app.waitFor("task-sheet", { state: "gone" });
  await app.waitFor("label:Jump to date", { state: "gone" });
  await app.waitFor("text:Week to date");
  expect(shownPeriod(app)).toEqual({ unit: "week", back: 0 });
  await app.waitFor("id:review-metric-intake >> text:400 kcal");
  await app.waitFor("id:review-daily-plot >> label:2026-12-04");
  await app.waitFor("id:review-daily-plot >> text:300 kcal");
  await inspect(app, 6);
  await app.waitFor("id:review-daily-plot >> label:2026-12-05");
  await app.waitFor("id:review-daily-plot >> text:No entry");
  await inspect(app, 5);
  await app.waitFor("id:review-daily-plot >> label:2026-12-04");
  await app.waitFor("id:review-metric-intake >> text:300 kcal");
  await app.press("id:review-daily-plot >> id:extension-action-chart-range");
  await app.waitFor("id:review-daily-plot >> id:chart-anchor");
  await app.waitFor("id:review-metric-intake >> text:Average logged intake · 400 kcal");
  await inspect(app, 4);
  await app.waitFor("id:review-daily-plot >> label:2026-12-03");
  await app.waitFor("id:review-daily-plot >> text:1 d apart");
  expect(app.accessibility("id:chart-anchor")?.label).toBe("2026-12-04");
  await app.press("id:review-daily-plot >> id:extension-action-chart-range");
  await app.waitFor("id:chart-anchor", { state: "gone" });
  // The day readout opens that exact day. The period headline opens the
  // full detail with the same cursor, not the latest recorded meal.
  await app.press("id:extension-action-open-plot-day");
  await app.waitFor("id:native-records-record-day");
  await app.waitFor("text:周四晚餐");
  expect(app.shows("text:本周午餐")).toBe(false);
  await app.back();
  await app.waitFor("id:review-daily-plot >> label:2026-12-03");
  await app.press("id:extension-action-open-intake");
  await app.waitFor("id:native-review-body");
  await app.waitFor("text:Meals and intake");
  const mealsHeading = "text:Meals and intake";
  const weightHeading = "text:Weight and body composition";
  expect(app.layout(mealsHeading)!.y).toBeLessThan(app.layout(weightHeading)!.y);
  await app.waitFor("text:400 kcal/day");
  await app.waitFor("id:review-intake-week >> label:2026-12-03");
  expect(app.shows("id:review-intake-week >> label:2026-11-24")).toBe(false);
  expect(app.shows("label:Currency: CNY")).toBe(false);
  await app.waitFor("id:review-intake-week >> text:500 kcal");
  await app.press("id:extension-action-open-intake-day");
  await app.waitFor("text:周四晚餐");
  expect(app.shows("text:本周午餐")).toBe(false);
  await app.back();
  await app.waitFor("id:native-review-body");
  await app.waitFor("id:review-intake-week >> label:2026-12-03");
  await app.back();
  await reveal("open-body");
  await app.press("id:extension-action-open-body");
  await app.waitFor(weightHeading);
  expect(app.layout(weightHeading)!.y).toBeLessThan(app.layout(mealsHeading)!.y);
  await app.press("id:extension-action-open-body-trends");
  await app.waitFor("id:native-review-body-trends");
  await app.waitFor("text:Weight & body fat");
  expect(app.shows("text:Weight and body fat trends")).toBe(false);
  await app.waitFor("label:Trend window: Last 90 days");
  await app.press("label:Trend window: Last 90 days");
  await app.waitFor("text:Sep 7 – Dec 5, 2026");
  await app.back();
  await app.waitFor("text:400 kcal/day");
  await app.back();
  await app.waitFor("text:Week to date");
  expect(shownPeriod(app)).toEqual({ unit: "week", back: 0 });
  await app.press("label:Today");
  await app.press("label:Review");
  await app.waitFor("text:Week to date");
  expect(shownPeriod(app)).toEqual({ unit: "week", back: 0 });
  await app.waitFor("id:review-daily-plot >> label:2026-12-03");
  await app.waitFor("id:review-metric-intake >> text:500 kcal");
  await app.press("text:Back to period");
  await app.waitFor("id:review-metric-intake >> text:400 kcal");
  await reveal("open-net-worth");
  await app.press("id:extension-action-open-net-worth");
  await app.waitFor("text:Net worth change (CNY)");
  expect(app.layout("text:Net worth change (CNY)")!.y).toBeLessThan(
    app.layout("text:Cash flow")!.y,
  );
  await app.back();
  await reveal("open-finance");
  await app.press("id:extension-action-open-finance");
  await app.waitFor("id:native-review-finance");
  await app.waitFor("text:No income or spending in this currency");
  expect(app.shows("text:Recorded spending")).toBe(false);
  expect(app.shows("text:Recorded income")).toBe(false);
  await app.waitFor("text:Cash flow");
  expect(app.layout("text:Cash flow")!.y).toBeLessThan(
    app.layout("text:Net worth change (CNY)")!.y,
  );
  await app.back();
  await app.waitFor("text:Week to date");
  expect(shownPeriod(app)).toEqual({ unit: "week", back: 0 });
  const notes = "id:extension-action-open-notes";
  await app.waitFor(notes);
  const row = app.layout(notes)!;
  const dock = app.layout("id:floating-dock-bar")!;
  if (row.y + row.height > dock.y) {
    await app.scroll("id:pane-review", row.y + row.height - dock.y + 16);
  }
  expect(app.layout(notes)!.y + row.height).toBeLessThan(dock.y);
  await app.press(notes);
  await app.waitFor("id:native-review-notes");
  await app.waitFor("text:Notes this period");
  await app.waitFor("id:extension-action-edit-note");
  await app.back();
  await app.press("id:extension-action-open-reading");
  await app.waitFor("id:native-review-reading");
  await app.waitFor("id:extension-control-reading-question");
  await app.type("id:extension-control-reading-question", "How does it compare with last period?");
  await app.waitFor("id:extension-action-reading-ask");
}, 120000);

test("rapid Review switches keep the chart mounted and show only matching readings", async () => {
  const app = await open("../..", {
    locale: "en-US",
    clock: { time: Date.parse("2026-12-05T12:00:00Z") },
    platform: "android",
    reducedMotion: false,
    storage: { "fixture.meals": JSON.stringify({ version: 1, meals }) },
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("label:Review");
  await app.press("label:Review");
  const plot = "id:review-daily-plot";
  await app.waitFor(plot);
  const initial = app.layout(plot)!;
  for (const action of ["period-month", "period-week", "period-month", "period-week", "newer"]) {
    await app.press("id:extension-action-" + action);
    expect(app.shows(plot)).toBe(true);
    expect(app.shows("id:extension-action-open-reading")).toBe(true);
  }
  await app.waitFor("text:Week to date");
  expect(app.shows("id:review-metric-intake >> text:400 kcal")).toBe(true);
  expect(app.shows("id:review-daily-plot >> label:2026-12-04")).toBe(true);
  expect(app.shows("id:extension-action-generate-reading")).toBe(false);
  await app.waitFor("text:Readings are available once this period ends.");
  expect(app.layout(plot)!.width).toBe(initial.width);
}, 60000);

test("one calendar day opens records without a chart or a synthetic peak", async () => {
  const day = "2026-12-07";
  const time = Date.parse(day + "T12:00:00Z");
  const lunch = { ...meals[0], day, logged_at_ms: time };
  const app = await open("../..", {
    // Android keeps the device's first weekday even when the test language
    // changes. Chinese Review always starts on Monday, including Dec 7.
    locale: "zh-CN",
    clock: { time },
    reducedMotion: true,
    storage: { "fixture.meals": JSON.stringify({ version: 1, meals: [lunch] }) },
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("label:回顾");
  await app.press("label:回顾");
  await app.waitFor("id:native-review-overview");
  await app.press("id:review-choose-period");
  await app.waitFor("id:extension-action-jump-0");
  await app.press("id:extension-action-jump-0");
  await app.waitFor("id:review-metric-intake >> text:300 kcal");
  expect(app.shows("id:review-daily-plot")).toBe(false);
  expect(app.shows("id:review-day-inspector")).toBe(false);
  expect(app.shows("id:extension-action-highlight-peak-intake")).toBe(false);
  await app.press("id:extension-action-open-plot-day");
  await app.waitFor("id:native-records-record-day");
  await app.waitFor("text:本周午餐");
  await app.back();
  await app.press("label:记录");
  await app.waitFor("text:本周午餐");
  expect(app.shows("id:extension-action-records-return-today")).toBe(false);
}, 90000);
