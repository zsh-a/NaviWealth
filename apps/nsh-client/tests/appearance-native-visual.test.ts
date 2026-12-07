import { open, test } from "nsh/test";

const date = new Date();
const day = `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
const meals = [
  {
    id: "appearance-meal",
    day,
    logged_at_ms: Date.parse(`${day}T12:00:00Z`),
    slot: "lunch",
    title: "Lunch",
    foods: [
      {
        id: 1,
        name: "Pasta",
        grams: 430,
        per_100g: { kcal: 400, protein: 10, carbs: 75, fat: 7 },
        source: { kind: "manual" },
      },
    ],
  },
];

test("Today device appearance and readable figures", async () => {
  const app = await open("..", {
    locale: "en-US",
    colorScheme: "dark",
    reducedMotion: true,
    storage: {
      "settings.v1": JSON.stringify({ appearance: "Light" }),
      "meals.v1": JSON.stringify({ version: 1, meals }),
    },
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("text:1720 kcal");
  await app.screenshot(".nsh/appearance-light.png");
  await app.press("label:Settings");
  await app.waitFor("text:Appearance");
  await app.press("text:Dark");
  await app.back();
  await app.waitFor("text:1720 kcal");
  await app.screenshot(".nsh/appearance-dark.png");
  await app.scroll("id:pane-today", 700);
  await app.waitFor("text:配置模型账户");
  await app.screenshot(".nsh/appearance-bottom.png");
}, 120000);
