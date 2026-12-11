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
  const app = await open("..", {
    locale: "en-US",
    colorScheme: "dark",
    clock: { time: Date.parse(`${day}T12:30:00Z`) },
    storage: {
      "settings.v1": JSON.stringify({ appearance: "Light" }),
      "meals.v1": JSON.stringify({ version: 1, meals }),
    },
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("text:1,720 kcal");
  expect(app.spanStyle("id:pane-today >> text:/^Today$/").color.toLowerCase()).toBe("#0c0c0eff");
  const figure = app.layout("text:1,720 kcal")!;
  // The intake card uses the Lead figure (34 pt on a 40 pt line), never shortened.
  expect(figure.height >= 40).toBe(true);
  expect(figure.clipped).toBe(false);
  await app.press("label:Settings");
  await app.press("label:/^Appearance, /");
  await app.press("text:Dark");
  await app.back();
  await app.back();
  await app.waitFor("text:1,720 kcal");
  expect(app.spanStyle("id:pane-today >> text:/^Today$/").color.toLowerCase()).toBe("#f3f5f9ff");
  await app.press("label:Settings");
  await app.press("label:/^Appearance, /");
  await app.press("text:Match system");
  await app.back();
  await app.back();
  await app.setColorScheme("light");
  await app.waitFor("text:1,720 kcal");
  expect(app.spanStyle("id:pane-today >> text:/^Today$/").color.toLowerCase()).toBe("#0c0c0eff");
  // Scroll to the last row when Today is taller than the viewport.
  try {
    await app.scroll("id:pane-today", 700);
  } catch (error) {
    if (!String(error).includes("cannot scroll by")) throw error;
  }
  await app.waitFor("text:Set up a model account");
  const last = app.layout("text:Set up a model account")!;
  const dock = app.layout("label:Personal Agent")!;
  expect(last.clipped).toBe(false);
  expect(last.y + last.height < dock.y).toBe(true);
});
