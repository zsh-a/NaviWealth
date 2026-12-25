import { expect, open, test } from "nsh/test";

// Run with --target android --fps -v. Keep motion enabled and separate the
// opening and closing samples. Driver timestamps are not rendering latency.
test("Meal detail opens repeatedly before mounting its actions", async () => {
  const time = Date.parse("2026-12-05T12:00:00Z");
  const meals = [1, 12].map((count) => ({
    id: `meal-${count}`,
    day: "2026-12-05",
    logged_at_ms: time + count * 1000,
    title: `Lunch ${count}`,
    slot: "lunch",
    foods: Array.from({ length: count }, (_, i) => ({
      id: i + 1,
      name: `Food ${i}`,
      grams: 100,
      per_100g: { kcal: 200, protein: 10, carbs: 30, fat: 4 },
      source: { kind: "manual" },
    })),
  }));
  const app = await open("../..", {
    locale: "en-US",
    colorScheme: "light",
    reducedMotion: false,
    clock: { time },
    storage: { "fixture.meals": JSON.stringify({ version: 1, meals }) },
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("label:Records");
  await app.press("label:Records");
  await app.waitFor("text:Lunch 1");
  await app.wait(1400);
  for (const count of [1, 1, 12, 12, 1, 12]) {
    console.log("OPEN", count, Date.now());
    await app.press(`text:Lunch ${count}`);
    await app.waitFor("task-sheet >> text:Nutrition");
    await app.wait(1050);
    expect(app.count("id:record-menu")).toBe(0);
    console.log("CLOSE", count, Date.now());
    await app.press("task-sheet >> label:Close");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.wait(1050);
  }
  await app.press("text:Lunch 1");
  await app.waitFor("id:record-more");
  await app.screenshot(".nsh/meal-sheet.png");
  await app.press("id:record-more");
  await app.waitFor("id:record-menu >> text:Save as favorite");
  await app.back();
  await app.waitFor("task-sheet >> text:Nutrition");
  expect(app.count("id:record-menu")).toBe(0);
}, 120000);
