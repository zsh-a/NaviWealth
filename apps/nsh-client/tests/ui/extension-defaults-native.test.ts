import { expect, open, test } from "nsh/test";
import { choosePeriod, shownPeriod } from "./review-flow";

// Exercise the same native extension views in headless or Android development hosts.
// The fixture enters through the debug-only SQLite meal seed; it does not
// use desktop-only preview routes, model requests, or production app data.
// The host clock and fixture dates must agree even when the test runner
// and the device are on different sides of local midnight.
const fixtureTime = Date.parse("2026-12-05T12:00:00Z");
const day = (offset: number) => {
  const date = new Date(fixtureTime);
  date.setUTCDate(date.getUTCDate() + offset);
  return date.toISOString().slice(0, 10);
};
const meals = [0, -1, -90].flatMap((offset) =>
  Array.from({ length: offset === -90 ? 1 : 13 }, (_, index) => {
    const date = day(offset);
    const name = offset === 0 ? "today" : offset === -1 ? "yesterday" : "older";
    return {
      id: `android-default-${offset}-${index}`,
      day: date,
      logged_at_ms: Date.parse(`${date}T12:00:00Z`) + index * 60000,
      slot: "lunch",
      title: `Meal ${name} ${String(index + 1).padStart(2, "0")}`,
      foods: [
        {
          id: 1,
          name: "Pasta",
          grams: 300,
          per_100g: { kcal: 100, protein: 4, carbs: 20, fat: 1 },
          source: { kind: "manual" },
        },
      ],
    };
  }),
);

test("bundled extension defaults, safe-area scrolling and exact Records navigation", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("../..", {
      locale: "en-US",
      colorScheme,
      reducedMotion: false,
      clock: { time: fixtureTime },
      storage: { "fixture.meals": JSON.stringify({ version: 1, meals }) },
      network: {},
      host: { params: { testMode: true } },
    });
    await app.waitFor("id:native-today-overview");
    await app.waitFor("text:Today");
    await app.waitFor("text:Meal today 13");
    expect(app.shows("Use default page")).toBe(false);
    await app.press("label:Records");
    await app.waitFor("id:native-records-overview");
    await app.waitFor("id:extension-action-open-calendar");
    await app.waitFor("id:pane-today", { state: "gone" });
    await app.waitFor("text:Meal today 13");
    expect(app.shows("id:extension-action-records-next")).toBe(false);
    // Scroll beyond the first 16 rows and the old 30-day cutoff.
    const oldest = "id:extension-action-record-26";
    const visible = () => {
      const row = app.layout(oldest);
      const dock = app.layout("id:floating-dock-bar");
      return row && dock && !row.clipped && row.y >= 0 && row.y + row.height <= dock.y;
    };
    for (let step = 0; step < 20; step++) {
      if (visible()) break;
      await app.scroll("id:pane-records", 360);
    }
    await app.waitFor(oldest + " >> text:Meal older 01");
    expect(visible()).toBe(true);
    expect(app.layout("id:extension-action-record-0")?.clipped ?? true).toBe(true);
    await app.press("label:Records");
    await app.waitFor("id:extension-action-open-calendar");
    await app.press("id:extension-action-open-calendar");
    await app.waitFor("task-sheet");
    const yesterday = day(-1);
    if (yesterday.slice(0, 7) !== day(0).slice(0, 7)) {
      await app.press("label:Previous month");
    }
    await app.waitFor(`id:date-${yesterday}`);
    expect(app.shows(`id:date-mark-${yesterday}`)).toBe(true);
    expect(app.shows("task-actions >> text:/^Choose /")).toBe(false);
    await app.press(`id:date-${yesterday}`);
    await app.waitFor("text:Through Dec 4");
    await app.waitFor("text:Meal yesterday 13");
    await app.press("id:extension-action-clear-record-filters");
    await app.waitFor("text:Meal today 13");

    // All days clears the date limit even if the Records tab is already mounted.
    await app.press("id:extension-action-open-calendar");
    await app.waitFor(`id:date-${yesterday}`);
    await app.press(`id:date-${yesterday}`);
    await app.waitFor("text:Through Dec 4");
    await app.press("label:Today");
    await app.waitFor("id:extension-action-all-today-records");
    await app.press("id:extension-action-all-today-records");
    await app.waitFor("id:record-day-navigation");
    await app.press("id:extension-action-open-calendar");
    await app.waitFor("id:extension-action-all-days");
    await app.press("id:extension-action-all-days");
    await app.waitFor("id:native-records-overview");
    await app.waitFor("id:extension-action-record-0 >> text:Meal today 13");
    expect(app.shows("text:Through Dec 4")).toBe(false);
    const search = app.layout("id:extension-action-toggle-filters");
    expect(search && !search.clipped && search.y >= 0).toBe(true);
    await app.press("label:Assets");
    await app.waitFor("id:native-assets-overview");
    await app.waitFor("text:Assets");
    await app.waitFor("id:extension-action-tool-create-account");
    await app.waitFor("id:pane-records", { state: "gone" });
    await app.press("label:Review");
    await app.waitFor("id:native-review-overview");
    await app.waitFor("id:pane-assets", { state: "gone" });
    await choosePeriod(app, "Week to date");
    await app.waitFor("text:Week to date");
    expect(shownPeriod(app)).toEqual({ unit: "week", back: 0 });
    await app.back();
    await app.waitFor("id:pane-today");
    await app.waitFor("id:pane-review", { state: "gone" });
    await app.press("label:Settings");
    await app.waitFor("text:6 extensions");
    expect(app.shows("label:/^Garmin, /")).toBe(false);
    expect(app.shows("label:Garmin 健康")).toBe(false);
    await app.waitUntil(() => app.layout("text:Extensions") !== null);
    const extensions = app.layout("text:Extensions")!;
    if (extensions.clipped) await app.scroll("text:Personal Agent", 500);
    await app.press("text:Extensions");
    await app.waitFor("id:built-in-features");
    expect(app.shows("id:extension-today-overview")).toBe(false);
    await app.press("id:built-in-features");
    await app.waitFor("id:extension-today-overview");
    for (const id of [
      "today-overview",
      "records-overview",
      "asset-overview",
      "review-overview",
      "valuation-maintenance",
      "statement-importers",
    ]) {
      expect(app.shows(`id:extension-${id}`)).toBe(true);
    }
    for (const id of [
      "subs",
      "events",
      "garmin-health",
      "afu-wl-scale",
      "recorded-net-worth",
      "asset-history",
      "ccb",
    ]) {
      expect(app.shows(`id:extension-${id}`)).toBe(false);
    }
    await app.back();
    await app.back();
    await app.press("label:Personal Agent");
    await app.waitFor("label:Message");
  }
}, 150000);
