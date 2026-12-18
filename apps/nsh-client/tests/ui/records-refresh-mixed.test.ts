import { expect, open, test } from "nsh/test";

const fixtureTime = Date.parse("2026-12-05T12:00:00Z");
const meals = Array.from({ length: 40 }, (_, index) => ({
  id: `refresh-meal-${index + 1}`,
  day: "2026-12-05",
  logged_at_ms: fixtureTime + index * 1000,
  slot: "lunch",
  title: `Refresh meal ${String(index + 1).padStart(2, "0")}`,
  foods: [
    {
      id: 1,
      name: "Pasta",
      grams: 100,
      per_100g: { kcal: 400, protein: 10, carbs: 75, fat: 7 },
      source: { kind: "manual" },
    },
  ],
}));

test("record deletion refreshes the loaded native prefix without losing older rows", async () => {
  const app = await open("../..", {
    locale: "en-US",
    clock: { time: fixtureTime },
    reducedMotion: true,
    storage: { "fixture.meals": JSON.stringify({ version: 1, meals }) },
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("id:native-today-overview");
  await app.press("label:Records");
  await app.waitFor("text:Refresh meal 40");
  const first = "id:extension-action-record-0";
  const second = "id:extension-action-record-1";
  const edit = "id:extension-action-record-edit";
  await app.longPress(first);
  await app.waitFor(edit);
  expect(app.shows("task-sheet")).toBe(false);
  await app.drag(second, { x: -90, y: 3 });
  await app.waitFor("id:extension-action-record-delete");
  expect(app.count(edit)).toBe(1);
  expect(app.layout(edit)!.y > app.layout(second)!.y).toBe(true);
  await app.drag(second, { x: 90, y: 1 });
  await app.waitFor(edit, { state: "gone" });
  expect(app.shows("task-sheet")).toBe(false);
  const pane = "id:pane-records";
  // Measure the complete touch target, not a fractional text run that can
  // round outside its clip on Android even when the row is fully visible.
  const target = "id:extension-action-record-20";
  const deletion = "text:Refresh meal 20";
  // This record lies in the second 16-row native page; reach it by the
  // same automatic append path as ordinary scrolling.
  for (let step = 0; step < 20; step++) {
    const row = app.layout(target);
    const dock = app.layout("id:floating-dock-bar");
    if (row && !row.clipped && dock && row.y + row.height < dock.y) break;
    await app.scroll(pane, 200);
  }
  // The warm pane must restore the actual row, not just reload its page.
  await app.waitFor(target + " >> " + deletion);
  const anchor = app.layout(target)!;
  expect(anchor.clipped).toBe(false);
  await app.press("label:Assets");
  await app.waitFor("id:native-assets-overview");
  await app.press("label:Records");
  await app.waitFor(target + " >> " + deletion);
  expect(Math.abs(app.layout(target)!.y - anchor.y)).toBeLessThan(1);
  await app.press(target);
  await app.waitFor("task-sheet >> text:Nutrition");
  const deleteAction = "id:task-body-scroll >> label:Delete meal";
  const action = app.layout(deleteAction);
  const sheet = app.layout("id:task-body-scroll");
  if (action && sheet && action.clipped) {
    await app.scroll(
      "id:task-body-scroll",
      action.y + action.height / 2 - sheet.y - sheet.height / 2,
    );
  }
  await app.press(deleteAction);
  await app.waitFor("task-sheet", { state: "gone" });
  await app.waitFor("label:Records calendar · Records: 39");
  expect(app.shows(deletion)).toBe(false);
  // A same-filter source revision should refresh the existing depth and
  // retain the reading location, even while the detail sheet covered it.
  await app.waitFor(target + " >> text:Refresh meal 19");
  const neighbor = app.layout(target)!;
  expect(neighbor.clipped).toBe(false);
  expect(Math.abs(neighbor.y - anchor.y)).toBeLessThan(1);
  expect(neighbor.y + neighbor.height < app.layout("id:floating-dock-bar")!.y).toBe(true);

  await app.press("label:Records");
  await app.waitFor("text:Refresh meal 40");
  const seen = new Set<string>();
  for (let step = 0; step < 35; step++) {
    for (const title of app.texts().filter((t) => /^Refresh meal \d\d$/.test(t))) {
      expect(app.count(`text:${title}`)).toBe(1);
      seen.add(title);
    }
    if (seen.has("Refresh meal 01")) break;
    await app.scroll(pane, 260);
  }
  expect([...seen].sort()).toEqual(
    meals
      .map((meal) => meal.title)
      .filter((title) => title !== "Refresh meal 20")
      .sort(),
  );
  expect(app.shows(deletion)).toBe(false);
}, 120000);
