import { open, test } from "nsh/test";

const date = new Date();
const day = `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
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

test("Today device appearance and readable figures", async () => {
  const app = await open("../..", {
    locale: "en-US",
    colorScheme: "dark",
    reducedMotion: true,
    storage: {
      "fixture.settings": JSON.stringify({ appearance: "Light" }),
      "fixture.meals": JSON.stringify({ version: 1, meals }),
    },
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("text:1,720 kcal");
  await app.screenshot(".nsh/appearance-light.png");
  await app.press("label:Settings");
  await app.press("label:/^Appearance, /");
  await app.press("text:Dark");
  await app.back();
  await app.back();
  await app.waitFor("text:1,720 kcal");
  await app.screenshot(".nsh/appearance-dark.png");
  await app.scroll("id:pane-today", 700);
  await app.waitFor("id:extension-action-calorie-goal");
  await app.screenshot(".nsh/appearance-bottom.png");
}, 120000);
