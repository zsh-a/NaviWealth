import { expect, open, test } from "nsh/test";

const civilDay = (back: number) => {
  const date = new Date();
  date.setDate(date.getDate() - back);
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
};

test("Records uses one marked native date sheet and a retained timeline date anchor", async () => {
  const yesterday = civilDay(1);
  for (const colorScheme of ["light", "dark"] as const) {
    const day = yesterday;
    const app = await open("..", {
      locale: "en-US",
      width: colorScheme === "light" ? 390 : 360,
      height: colorScheme === "light" ? 844 : 640,
      colorScheme,
      reducedMotion: true,
      storage: {
        "meals.v1": JSON.stringify({
          version: 1,
          meals: [{
            id: "date-picker-meal",
            day,
            logged_at_ms: Date.parse(`${day}T12:00:00`),
            slot: "lunch",
            title: "Calendar lunch",
            foods: [{
              id: 1, name: "Pasta", grams: 100,
              per_100g: { kcal: 100, protein: 4, carbs: 20, fat: 1 },
              source: { kind: "manual" },
            }],
          }],
        }),
      },
      network: {},
      host: { params: { testMode: true } },
    });
    await app.waitFor("id:native-today-overview");
    await app.press("label:Records");
    await app.waitFor("id:native-records-overview");
    await app.press("id:extension-action-open-calendar");
    await app.waitFor("id:task-sheet");
    await app.press("task-body-scroll >> text:Yesterday");
    await app.waitFor(`label:${yesterday}, Has records`);
    expect(app.shows("id:native-records-record-day")).toBe(false);
    expect(app.layout("task-actions >> text:/^Choose /")?.clipped).toBe(false);
    await app.screenshot(`.nsh/records-date-${colorScheme}.png`);
    await app.press("task-actions >> text:/^Choose /");
    await app.waitFor("id:task-sheet", { state: "gone" });
    await app.waitFor(`text:从 ${yesterday} 向前`);
    await app.waitFor("text:Calendar lunch");
    await app.screenshot(`.nsh/records-focus-${colorScheme}.png`);
    await app.press("id:extension-action-clear-record-filters");
    await app.waitFor("id:native-records-overview");
    expect(app.shows("id:native-records-record-day")).toBe(false);
  }
}, 120000);
