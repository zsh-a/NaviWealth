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

test("The year view opens a recorded day without loading a year of rows", async () => {
  const app = await open("../..", {
    locale: "en-US",
    clock: { time: fixtureTime },
    reducedMotion: true,
    storage: {
      "fixture.meals": JSON.stringify({
        version: 1,
        meals: [
          meals[0],
          { ...meals[1], day: "2026-02-15", logged_at_ms: Date.parse("2026-02-15T12:00:00Z") },
        ],
      }),
    },
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("id:native-today-overview");
  await app.press("label:Records");
  await app.waitFor("text:Refresh meal 01");
  const action = (id: string) => `id:extension-action-${id}`;
  await app.press(action("open-calendar"));
  await app.waitFor(action("year-overview"));
  // Opening the year grid follows the month being browsed, without
  // replacing the actual journal cursor until a day is picked.
  await app.press("id:calendar-heading");
  await app.press("label:Previous year");
  await app.waitFor("id:month-2025-12");
  await app.press(action("year-overview"));
  await app.waitFor(action("year-month-2"));
  await app.waitFor("text:2025");
  await app.press(action("next-year"));
  await app.waitFor("text:2026");
  await app.waitFor(action("year-month-2"));
  await app.press(action("year-month-2"));
  await app.waitFor(action("year-day-2026-02-15"));
  expect(app.shows(action("year-day-2026-02-14"))).toBe(false);
  await app.press(action("next-month"));
  await app.waitFor("text:Mar 2026");
  await app.keyboard.press("escape");
  await app.waitFor(action("year-month-2"));
  await app.press(action("year-month-2"));
  await app.waitFor(action("year-day-2026-02-15"));
  await app.press(action("year-day-2026-02-15"));
  await app.waitFor("text:Refresh meal 02");
  await app.waitFor("text:Refresh meal 01", { state: "gone" });
  expect(app.shows("id:record-year")).toBe(false);
}, 60000);

test("Calendar dots, year view and timeline use one filtered day index", async () => {
  const app = await open("../..", {
    locale: "en-US",
    clock: { time: fixtureTime },
    reducedMotion: true,
    storage: {
      "fixture.meals": JSON.stringify({
        version: 1,
        meals: [
          meals[0],
          { ...meals[1], day: "2026-12-03", logged_at_ms: Date.parse("2026-12-03T12:00:00Z") },
        ],
      }),
    },
    network: {},
    host: { params: { testMode: true } },
  });
  const action = (id: string) => `id:extension-action-${id}`;
  await app.waitFor("label:Records");
  await app.press("label:Records");
  await app.waitFor("text:Refresh meal 02");
  await app.press(action("toggle-filters"));
  await app.type("label:Search records", "meal 02");
  await app.submit("label:Search records");
  await app.waitFor("text:Refresh meal 01", { state: "gone" });
  await app.press(action("open-calendar"));
  await app.waitFor("id:date-mark-2026-12-03");
  expect(app.shows("id:date-mark-2026-12-05")).toBe(false);
  expect(app.accessibility("label:Next month")?.disabled).toBe(true);
  await app.press(action("year-overview"));
  await app.waitFor(action("year-month-12"));
  await app.press(action("year-month-12"));
  await app.waitFor(action("year-day-2026-12-03"));
  expect(app.shows(action("year-day-2026-12-05"))).toBe(false);
  await app.press(action("close-year"));
  await app.waitFor("id:record-year", { state: "gone" });
  await app.press(action("open-calendar"));
  await app.waitFor("id:date-2026-12-04");
  await app.press("id:date-2026-12-04");
  await app.waitFor("id:records-empty-selection >> text:Dec 4");
  expect(
    app.shows("id:records-empty-selection >> text:No records on this date match the filters."),
  ).toBe(true);
  await app.waitFor("text:Refresh meal 02");
}, 60000);

test("Custom dates are an inclusive range, separate from the day jump", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    clock: { time: fixtureTime },
    reducedMotion: true,
    storage: { "fixture.meals": JSON.stringify({ version: 1, meals: [meals[0]] }) },
    network: {},
    host: { params: { testMode: true } },
  });
  const action = (id: string) => `id:extension-action-${id}`;
  await app.waitFor("label:记录");
  await app.press("label:记录");
  await app.waitFor("text:Refresh meal 01");
  await app.press(action("toggle-filters"));
  await app.press(action("toggle-record-period"));
  await app.waitFor(action("period-custom"));
  expect(app.shows("id:filter-range")).toBe(false);
  await app.press(action("period-custom"));
  await app.waitFor("id:date-2026-12-05");
  await app.press("id:date-2026-12-05");
  expect(app.accessibility(action("apply-filters"))?.disabled).toBe(true);
  await app.press("label:上个月");
  await app.waitFor("id:date-2026-11-27");
  await app.press("id:date-2026-11-27");
  expect(app.accessibility("id:date-2026-11-28")?.selected).toBe(true);
  await app.press(action("period-custom"));
  await app.waitFor("id:filter-range", { state: "gone" });
  await app.waitFor(action("period-custom") + " >> text:11月27日 – 12月5日");
  await app.press(action("period-custom"));
  await app.waitFor("id:date-2026-12-03");
  await app.press("id:date-2026-12-03");
  expect(app.accessibility(action("apply-filters"))?.disabled).toBe(true);
  // Cancel only the unfinished change, not the previously complete range.
  await app.keyboard.press("escape");
  await app.waitFor(action("period-custom") + " >> text:11月27日 – 12月5日");
  await app.press(action("apply-filters"));
  await app.waitFor("text:11月27日 – 12月5日");
  await app.press(action("open-calendar"));
  await app.waitFor("id:date-2026-12-03");
  await app.press("label:上个月");
  await app.waitFor("id:date-2026-11-26");
  expect(app.accessibility("id:date-2026-11-26")?.disabled).toBe(true);
  expect(app.accessibility("label:上个月")?.disabled).toBe(true);
  await app.press("id:date-2026-11-28");
  await app.waitFor("id:records-empty-selection >> text:11月28日");
  await app.waitFor("id:records-empty-selection >> text:补记 11月28日");
  await app.press("text:完整区间");
  await app.waitFor("text:Refresh meal 01");
  expect(app.shows("text:11月27日 – 12月5日")).toBe(true);
}, 60000);

test("Today corrects recent records without opening details or losing the tab", async () => {
  const recent = meals.slice(-3);
  recent[2] = {
    ...recent[2],
    title: "Pasta with roasted tomatoes, basil and mushrooms, with a side salad",
  };
  const app = await open("../..", {
    locale: "en-US",
    clock: { time: fixtureTime },
    reducedMotion: true,
    storage: { "fixture.meals": JSON.stringify({ version: 1, meals: recent }) },
    network: {},
    host: { params: { testMode: true } },
  });
  const latest = "id:extension-action-latest-record";
  const previous = "id:extension-action-previous-record";
  const edit = "id:extension-action-record-edit";
  const tray = "id:journal-actions";
  await app.waitFor(latest);
  const titleRowHeight = app.layout(latest)!.height;
  await app.longPress(latest);
  await app.waitFor(edit);
  expect(app.layout(latest)!.height).toBe(titleRowHeight);
  expect(app.shows("task-sheet")).toBe(false);
  await app.back();
  await app.waitFor(tray, { state: "gone" });
  await app.drag(previous, { x: -90, y: 3 });
  await app.waitFor("id:extension-action-record-delete");
  expect(app.count(edit)).toBe(1);
  await app.waitUntil(() => {
    const panel = app.layout(tray);
    const dock = app.layout("id:floating-dock-bar");
    return !!panel && !!dock && !panel.clipped && panel.y + panel.height < dock.y;
  });
  await app.press(edit);
  await app.waitFor("text:Edit meal");
  await app.back();
  await app.waitFor(previous);
  expect(app.shows(tray)).toBe(false);
  await app.longPress(latest);
  await app.waitFor(tray);
  await app.press("label:Records");
  await app.waitFor("id:native-records-overview");
  // With no local actions open, Back still returns to Today.
  await app.back();
  await app.waitFor(latest);
  expect(app.shows(tray)).toBe(false);
  await app.press(previous);
  await app.waitFor("task-sheet >> text:Refresh meal 39");
}, 60000);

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
  const anchorY = app.layout(second)!.y;
  const height = app.layout(first)!.height;
  await app.drag(first, { x: -24, y: 1 });
  expect(app.shows(edit)).toBe(false);
  expect(app.shows("task-sheet")).toBe(false);
  await app.longPress(first);
  await app.waitFor(edit);
  expect(app.layout(first)!.height).toBe(height);
  expect(app.layout(second)!.y).toBe(anchorY);
  expect(app.shows("task-sheet")).toBe(false);
  await app.drag(second, { x: -90, y: 3 });
  await app.waitFor("id:extension-action-record-delete");
  expect(app.count(edit)).toBe(1);
  const active = app.layout(second)!;
  const button = app.layout(edit)!;
  expect(active.y).toBe(anchorY);
  expect(button.y >= active.y && button.y + button.height <= active.y + active.height).toBe(true);
  expect(button.x > active.x + active.width / 2).toBe(true);
  await app.drag(second, { x: 90, y: 1 });
  await app.waitFor(edit, { state: "gone" });
  expect(app.shows("task-sheet")).toBe(false);
  await app.drag(first, { x: -150, y: 2 });
  await app.waitFor(edit);
  await app.press(first);
  await app.waitFor(edit, { state: "gone" });
  expect(app.shows("task-sheet")).toBe(false);
  await app.longPress(second);
  await app.waitFor(edit);
  await app.drag("id:extension-action-record-3", { x: 1, y: -72 });
  await app.waitFor(edit, { state: "gone" });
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
  // A partially obscured row should uncover its controls above the dock.
  const row = app.layout(target)!;
  const edge = app.layout("id:floating-dock-bar")!.y;
  const offset = row.y + 36 - edge;
  if (Math.abs(offset) > 1) await app.scroll(pane, offset);
  await app.longPress(target);
  await app.waitFor(edit);
  await app.waitUntil(() => {
    const panel = app.layout("id:journal-actions");
    return !!panel && !panel.clipped && panel.y + panel.height <= edge;
  });
  await app.back();
  await app.waitFor(edit, { state: "gone" });
  await app.waitFor(target + " >> " + deletion);
  const anchor = app.layout(target)!;
  expect(anchor.clipped).toBe(false);
  // Background suspension must not discard the accepted second page.
  await app.setLifecycle("background");
  await app.setLifecycle("active");
  expect(app.shows(target + " >> " + deletion)).toBe(true);
  expect(Math.abs(app.layout(target)!.y - anchor.y)).toBeLessThan(1);
  await app.press("label:Assets");
  await app.waitFor("id:native-assets-overview");
  await app.press("label:Records");
  await app.waitFor(target + " >> " + deletion);
  expect(Math.abs(app.layout(target)!.y - anchor.y)).toBeLessThan(1);
  await app.press(target);
  await app.waitFor("task-sheet >> text:Nutrition");
  await app.press("id:record-more");
  const deleteAction = "id:record-menu >> label:Delete meal";
  await app.waitFor(deleteAction);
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
