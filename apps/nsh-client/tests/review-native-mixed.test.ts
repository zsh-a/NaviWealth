import { expect, open, test } from "nsh/test";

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
  await app.press("id:extension-action-period-week-0");
  await app.waitFor("id:extension-action-period-week-0 >> text:/进行中/");
  expect(app.accessibility("id:extension-action-period-week-0")?.selected).toBe(true);
  await app.waitFor("id:review-metric-intake >> text:300");
  await app.press("id:extension-action-open-body");
  await app.waitFor("id:native-review-body");
  await app.waitFor("text:饮食与摄入");
  await app.waitFor("text:300 kcal/日");
  await app.waitFor("id:extension-action-day-2026-12-04");
  expect(app.shows("id:extension-action-day-2026-11-24")).toBe(false);
  expect(app.shows("label:金额币种: CNY")).toBe(false);
  await app.press("id:extension-action-day-2026-12-04");
  await app.waitFor("text:2026-12-04 · 300 kcal");
  await app.press("id:extension-action-open-intake-day");
  await app.waitFor("text:本周午餐");
  await app.back();
  await app.waitFor("id:native-review-body");
  await app.press("id:extension-action-open-body-trends");
  await app.waitFor("id:native-review-body-trends");
  await app.waitFor("text:体重与体脂趋势");
  await app.waitFor("label:趋势窗口: 近 90 天");
  await app.press("label:趋势窗口: 近 90 天");
  await app.waitFor("text:2026-09-07 — 2026-12-05");
  await app.back();
  await app.waitFor("text:300 kcal/日");
  await app.back();
  await app.waitFor("id:extension-action-period-week-0 >> text:/进行中/");
  expect(app.accessibility("id:extension-action-period-week-0")?.selected).toBe(true);
  await app.press("label:Today");
  await app.press("label:Review");
  await app.waitFor("id:extension-action-period-week-0 >> text:/进行中/");
  expect(app.accessibility("id:extension-action-period-week-0")?.selected).toBe(true);
  await app.waitFor("id:review-metric-intake >> text:300");
  await app.press("id:extension-action-open-finance");
  await app.waitFor("id:native-review-finance");
  await app.waitFor("text:已记录支出");
  await app.waitFor("text:资金流向");
  await app.back();
  await app.waitFor("id:extension-action-period-week-0 >> text:/进行中/");
  expect(app.accessibility("id:extension-action-period-week-0")?.selected).toBe(true);
  await app.press("id:extension-action-open-notes");
  await app.waitFor("id:native-review-notes");
  await app.waitFor("text:本期笔记");
  await app.waitFor("id:extension-action-edit-note");
  await app.back();
  await app.scroll("id:pane-review", 360);
  await app.press("id:extension-action-open-reading");
  await app.waitFor("id:native-review-reading");
  await app.waitFor("id:extension-control-reading-question");
  await app.type("id:extension-control-reading-question", "和上一期比呢？");
  await app.waitFor("id:extension-action-reading-ask");
}, 120000);
