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

test("warm tabs paint on their first visit after appearance changes", async () => {
  const app = await open("../..", {
    locale: "en-US",
    colorScheme: "light",
    storage: { "fixture.settings": JSON.stringify({ appearance: "Dark" }) },
    network: {},
    host: { params: { testMode: true } },
  });
  const month = "id:extension-action-period-month";
  const body = "id:extension-action-kind-body";
  await app.waitFor("label:Review");
  await app.press("label:Review");
  await app.waitFor(month);
  await app.press("label:Assets");
  await app.waitFor("id:native-assets-overview");
  await app.press("label:Records");
  await app.waitFor(body);
  await app.press("label:Today");
  await app.press("label:Settings");
  await app.press("label:/^Appearance, /");
  await app.press("id:theme-option-jade");
  await app.press("text:Match system");
  await app.press("id:theme-option-iris");
  await app.press("text:Simple");
  await app.screenshot(".nsh/appearance-simple.png");
  await app.press("text:Frosted");
  await app.screenshot(".nsh/appearance-frosted.png");
  await app.back();
  await app.back();

  // A blank viewport still has a working dock. Exercise the page itself.
  await app.press("label:Assets");
  await app.waitFor("id:native-assets-overview");
  await app.press("label:Review");
  await app.press(month);
  await app.waitUntil(() => app.accessibility(month)?.selected === true);
  await app.press("label:Records");
  await app.press(body);
  await app.waitUntil(() => app.accessibility(body)?.selected === true);
}, 120000);
