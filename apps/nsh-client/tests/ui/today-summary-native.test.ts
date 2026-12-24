import { expect, open, test } from "nsh/test";

const time = Date.parse("2026-12-05T12:00:00Z");
const meal = {
  id: "breakfast",
  day: "2026-12-04",
  logged_at_ms: time - 86400000,
  title: "燕麦牛奶",
  slot: "breakfast",
  foods: [
    {
      id: 1,
      name: "燕麦",
      grams: 100,
      per_100g: { kcal: 380, protein: 13, carbs: 67, fat: 7 },
      source: { kind: "manual" },
    },
  ],
};

test("Today distinguishes an empty day from a first visit and keeps shortcuts in place", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const empty = colorScheme === "light";
    const app = await open("../..", {
      locale: "zh-CN",
      colorScheme,
      reducedMotion: true,
      clock: { time },
      network: {},
      storage: {
        "fixture.meals": JSON.stringify({
          version: 1,
          meals: [
            meal,
            ...(empty ? [] : [{ ...meal, id: "today", day: "2026-12-05", logged_at_ms: time }]),
          ],
        }),
      },
      host: { params: { testMode: true } },
    });
    const expense = "id:extension-action-quick-expense";
    const food = "id:extension-action-log-meal";
    const weight = "id:extension-action-log-weight";
    await app.waitFor(food);
    await app.waitFor("id:today-spending >> text:¥0.00");
    if (empty) {
      await app.waitFor("label:尚未记录");
      expect(app.shows("id:today-actions >> text:导入账单")).toBe(false);
    } else {
      await app.waitFor("id:extension-action-latest-record");
      await app.waitFor("id:extension-action-nutrition-details");
    }
    expect(app.layout(expense)?.y).toBe(app.layout(weight)?.y);
    await app.screenshot(`.nsh/today-summary-${colorScheme}.png`);
    await app.press(food);
    await app.waitFor("id:extension-action-meal-text");
    await app.waitFor("id:extension-action-meal-photo");
    await app.screenshot(`.nsh/today-meal-menu-${colorScheme}.png`);
    await app.back();
    await app.waitFor("id:extension-action-meal-photo", { state: "gone" });
    await app.press(weight);
    await app.waitFor("task-sheet >> label:体重");
    await app.type("task-sheet >> label:体重", "70.5");
    await app.press("text:保存体重");
    await app.waitFor("id:extension-action-body >> text:70.5 kg");
    await app.waitFor(weight);
    expect(app.layout(expense)?.y).toBe(app.layout(weight)?.y);
    await app.screenshot(`.nsh/today-weight-${colorScheme}.png`);
    await app.waitFor("task-sheet", { state: "gone" });
    await app.press(expense);
    await app.waitFor("label:金额");
  }
}, 120000);
