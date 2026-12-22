import { expect, open, test } from "nsh/test";

const day = "2026-12-07";
// Enough saved records to exercise the real scroll viewport after the
// compact Today refactor. Their total is still 1,720 kcal.
const meals = Array.from({ length: 8 }, (_, index) => ({
  id: `appearance-meal-${index}`,
  day,
  logged_at_ms: Date.parse(`${day}T05:00:00Z`) + index * 60 * 60 * 1000,
  slot: "lunch",
  title: `Meal ${index + 1}`,
  foods: [
    {
      id: 1,
      name: "Pasta",
      grams: 430 / 8,
      per_100g: { kcal: 400, protein: 10, carbs: 75, fat: 7 },
      source: { kind: "manual" },
    },
  ],
}));

test("saved appearance drives the native shell and installed extension text together", async () => {
  const app = await open("../..", {
    locale: "en-US",
    colorScheme: "dark",
    clock: { time: Date.parse(`${day}T12:30:00Z`) },
    storage: {
      "fixture.settings": JSON.stringify({ appearance: "Light" }),
      "fixture.meals": JSON.stringify({ version: 1, meals }),
    },
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("text:1,720 kcal");
  expect(app.spanStyle("id:pane-today >> text:/^Today$/").color.toLowerCase()).toBe("#182331ff");
  const figure = app.layout("text:1,720 kcal")!;
  // Single-metric intake uses the Report figure (38 pt on a 46 pt line), never shortened.
  expect(figure.height >= 46).toBe(true);
  expect(figure.clipped).toBe(false);
  await app.press("label:Settings");
  await app.type("id:settings-search", "zzz");
  await app.waitFor("text:No matching settings");
  await app.press("text:Show all settings");
  await app.waitFor("label:/^Monthly budget, /");
  await app.type("id:settings-search", "theme general");
  await app.waitFor("label:/^Appearance, /");
  expect(app.shows("label:/^Monthly budget, /")).toBe(false);
  await app.press("label:/^Appearance, /");
  await app.press("text:Dark");
  await app.back();
  await app.back();
  await app.waitFor("text:1,720 kcal");
  expect(app.spanStyle("id:pane-today >> text:/^Today$/").color.toLowerCase()).toBe("#edf1f6ff");
  await app.press("label:Settings");
  await app.press("label:/^Appearance, /");
  await app.press("text:Match system");
  await app.back();
  await app.back();
  await app.setColorScheme("light");
  await app.waitFor("text:1,720 kcal");
  expect(app.spanStyle("id:pane-today >> text:/^Today$/").color.toLowerCase()).toBe("#182331ff");
  const goal = app.layout("id:extension-action-calorie-goal")!;
  expect(goal.clipped).toBe(false);
  expect(goal.y).toBeLessThan(app.layout("id:extension-action-latest-record")!.y);
  // Scroll to the last row when Today is taller than the viewport.
  try {
    await app.scroll("id:pane-today", 700);
  } catch (error) {
    if (!String(error).includes("cannot scroll by")) throw error;
  }
  await app.waitFor("id:extension-action-earlier-record");
  const last = app.layout("id:extension-action-earlier-record")!;
  const dock = app.layout("label:Personal Agent")!;
  expect(last.clipped).toBe(false);
  expect(last.y + last.height < dock.y).toBe(true);
});

test("the pinned Today date stays aligned through contraction and tab return", async () => {
  const app = await open("../..", {
    locale: "en-US",
    width: 390,
    height: 470,
    clock: { time: Date.parse(`${day}T12:30:00Z`) },
    reducedMotion: true,
    storage: { "fixture.meals": JSON.stringify({ version: 1, meals }) },
    network: {},
    host: { params: { testMode: true } },
  });
  const dateLabel = "label:" + day;
  const reading = "id:today-intake";
  await app.waitFor(dateLabel);
  await app.waitFor("id:extension-action-latest-record");
  const leading = app.layout(dateLabel)!.x;
  const initial = app.layout(reading)!.y;
  await app.scroll("id:pane-today", 64);
  await app.waitUntil(() => app.layout(reading)!.y < initial - 32);
  const scrolled = app.layout(reading)!.y;
  expect(Math.abs(app.layout(dateLabel)!.x - leading)).toBeLessThan(1);
  await app.press("label:Review");
  await app.waitFor("id:review-presented-period");
  await app.press("label:Today");
  await app.waitFor(reading);
  expect(Math.abs(app.layout(reading)!.y - scrolled)).toBeLessThan(1);
  expect(Math.abs(app.layout(dateLabel)!.x - leading)).toBeLessThan(1);
}, 60000);

test("Today recomputes manual BMI after a height edit without another weigh-in", async () => {
  const app = await open("../..", {
    locale: "en-US",
    reducedMotion: true,
    storage: { "fixture.settings": JSON.stringify({ height_cm: 170 }) },
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("id:extension-action-log-weight");
  await app.press("id:extension-action-log-weight");
  await app.waitFor("label:Weight");
  await app.clear("label:Weight");
  await app.type("label:Weight", "70");
  await app.press("text:Save weight");
  const body = "id:extension-action-body";
  await app.waitFor(body);
  await app.press(body);
  await app.waitFor("text:24.2");
  await app.back();
  await app.waitFor("task-sheet", { state: "gone" });
  await app.press("label:Settings");
  await app.waitFor("label:/^Body profile & goals, /");
  await app.press("label:/^Body profile & goals, /");
  await app.waitFor("label:Height");
  await app.clear("label:Height");
  await app.type("label:Height", "180");
  await app.back();
  await app.waitFor("id:settings-index");
  await app.back();
  await app.press(body);
  await app.waitFor("text:21.6");
  expect(app.shows("text:24.2")).toBe(false);
});
