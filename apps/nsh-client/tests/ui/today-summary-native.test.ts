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
      expect(app.shows("id:today-intake")).toBe(false);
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
    // This is a popover, not a navigation stack or a task sheet.
    await app.keyboard.press("escape");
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

test("今日待办不会把展开按钮换成完成，支持原地撤销和回到草稿", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "dark",
    reducedMotion: true,
    clock: { time: Date.parse("2026-12-05T20:50:00Z") },
    localeSettings: { timeZone: "UTC", hourCycle: "h23" },
    network: {},
    storage: { "fixture.finance": "lunch-draft" },
    host: { params: { testMode: true } },
  });
  const tap = async (id: string) => {
    await app.waitFor(id);
    await app.press(id);
  };
  const draft = "id:extension-action-review-draft";
  const other = "id:today-attention-more";
  await app.waitFor("text:待确认");
  await app.back();
  await app.waitFor(draft);
  await tap("id:extension-action-alerts");
  await tap("id:reminder-new");
  await tap("text:记一下晚饭");
  await tap("task-sheet >> text:系统通知");
  await tap("id:reminder-confirm");
  await app.waitFor("id:reminder-row >> text:每天 21:00");
  await app.back();
  await app.waitFor("task-sheet", { state: "gone" });
  await app.clock.fastForward(660000);
  await app.waitFor("id:today-reminder >> text:记一下晚饭");
  await app.waitFor("id:today-attention-more >> text:还有 1 条");
  expect(app.shows(draft)).toBe(false);
  expect(app.shows("id:today-reminder-done")).toBe(false);
  const y = app.layout("id:today-actions")?.y;
  await app.screenshot(".nsh/today-due.png");
  await tap(other);
  await app.waitFor("id:today-task-list >> " + draft);
  await app.screenshot(".nsh/today-tasks.png");
  await tap("task-sheet >> id:today-reminder-done");
  await app.waitFor("id:today-reminder", { state: "gone" });
  await tap("task-sheet >> text:撤销");
  await app.waitFor("task-sheet >> id:today-reminder");
  await app.back();
  await app.waitFor("task-sheet", { state: "gone" });
  await app.waitFor(other);
  expect(app.layout("id:today-actions")?.y).toBe(y);
  await tap(other);
  await tap("task-sheet >> " + draft);
  await app.waitFor("text:待确认");
  expect(app.requests().length).toBe(0);
}, 120000);
