import { expect, open, test } from "nsh/test";
import { choosePeriod, shownPeriod } from "./review-flow";

// A real local meal migration exercises the same Rust review service as the
// installed app. No mocked NativePages responses or old View protocol.
const meals = [
  { day: "2026-12-04", title: "本周午餐", grams: 300 },
  { day: "2026-11-24", title: "前周午餐", grams: 180 },
].map((meal, index) => ({
  id: `native-review-${index}`,
  day: meal.day,
  logged_at_ms: Date.parse(`${meal.day}T12:00:00Z`),
  slot: "lunch",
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

test("native TSX Review queries, exact days, retained period and feature navigation", async () => {
  const app = await open("..", {
    locale: "en-US",
    clock: { time: Date.parse("2026-12-05T12:00:00Z") },
    colorScheme: "light",
    platform: "android",
    reducedMotion: true,
    storage: { "meals.v1": JSON.stringify({ version: 1, meals }) },
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("label:Personal Agent");
  await app.press("label:Review");
  await app.waitFor("id:native-review-overview");
  await app.waitFor("id:extension-action-open-body");
  await choosePeriod(app, "This week");
  await app.waitFor("text:/This week.*In progress/");
  expect(shownPeriod(app)).toEqual({ unit: "week", back: 0 });
  await app.waitFor("id:review-metric-intake >> text:300 kcal");
  await app.press("id:extension-action-open-body");
  await app.waitFor("id:native-review-body");
  await app.waitFor("text:Meals and intake");
  await app.waitFor("text:300 kcal/day");
  await app.waitFor("id:extension-action-day-2026-12-04");
  expect(app.shows("id:extension-action-day-2026-11-24")).toBe(false);
  expect(app.shows("label:Currency: CNY")).toBe(false);
  await app.press("id:extension-action-day-2026-12-04");
  await app.waitFor("text:2026-12-04 · 300 kcal");
  await app.press("id:extension-action-open-intake-day");
  await app.waitFor("text:本周午餐");
  await app.back();
  await app.waitFor("id:native-review-body");
  await app.press("id:extension-action-open-body-trends");
  await app.waitFor("id:native-review-body-trends");
  await app.waitFor("text:Weight and body fat trends");
  await app.waitFor("label:Trend window: Last 90 days");
  await app.press("label:Trend window: Last 90 days");
  await app.waitFor("text:2026-09-07 — 2026-12-05");
  await app.back();
  await app.waitFor("text:300 kcal/day");
  await app.back();
  await app.waitFor("text:/This week.*In progress/");
  expect(shownPeriod(app)).toEqual({ unit: "week", back: 0 });
  await app.press("label:Today");
  await app.press("label:Review");
  await app.waitFor("text:/This week.*In progress/");
  expect(shownPeriod(app)).toEqual({ unit: "week", back: 0 });
  await app.waitFor("id:review-metric-intake >> text:300 kcal");
  await app.press("id:extension-action-open-finance");
  await app.waitFor("id:native-review-finance");
  await app.waitFor("text:Recorded spending");
  await app.waitFor("text:Cash flow");
  await app.back();
  await app.waitFor("text:/This week.*In progress/");
  expect(shownPeriod(app)).toEqual({ unit: "week", back: 0 });
  // The detail rows follow the reading; bring them above the floating dock
  // when the short report does not already fit.
  try {
    await app.scroll("id:pane-review", 80);
  } catch (error) {
    if (!String(error).includes("cannot scroll by")) throw error;
  }
  await app.press("id:extension-action-open-notes");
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
