import { expect, open, test } from "nsh/test";

// Exercise the same native extension views in headless or Android development hosts.
// The fixture enters through the real local meal migration; it does not
// use desktop-only preview routes, model requests, or production app data.
// The host clock and fixture dates must agree even when the test runner
// and the device are on different sides of local midnight.
const fixtureTime = Date.parse("2026-12-05T12:00:00Z");
const day = (offset: number) => {
  const date = new Date(fixtureTime);
  date.setUTCDate(date.getUTCDate() + offset);
  return date.toISOString().slice(0, 10);
};
const meals = [0, -1, -7].flatMap((offset) =>
  Array.from({ length: offset === -7 ? 1 : 13 }, (_, index) => {
    const date = day(offset);
    const name = offset === 0 ? "today" : offset === -1 ? "yesterday" : "last week";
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
    const app = await open("..", {
      locale: "en-US",
      colorScheme,
      reducedMotion: false,
      clock: { time: fixtureTime },
      storage: { "meals.v1": JSON.stringify({ version: 1, meals }) },
      network: {},
      host: { params: { testMode: true } },
    });
    await app.waitFor("id:native-today-overview");
    await app.waitFor("text:今日");
    await app.waitFor("text:Meal today 13");
    expect(app.shows("Use default page")).toBe(false);
    await app.press("label:Records");
    await app.waitFor("id:native-records-overview");
    await app.waitFor("id:extension-action-open-calendar");
    await app.waitFor("id:pane-today", { state: "gone" });
    // A page may fit entirely in the headless viewport. Exercise scrolling
    // only when the last action is clipped or covered by the floating dock.
    const nextPage = "id:extension-action-records-next";
    await app.waitUntil(() => app.layout(nextPage) !== null);
    const next = app.layout(nextPage)!;
    const dock = app.layout("label:Records")!;
    if (next.clipped || next.y + next.height > dock.y) {
      const distance = Math.max(48, next.y + next.height - dock.y + 16);
      await app.scroll("id:pane-records", distance);
      await app.waitUntil(() => {
        const item = app.layout(nextPage);
        const tab = app.layout("label:Records");
        return !!item && !!tab && !item.clipped && item.y + item.height <= tab.y;
      });
      await app.scroll("id:pane-records", -distance);
    } else {
      expect(next.clipped).toBe(false);
    }
    await app.press("label:Records");
    await app.waitFor("id:extension-action-open-calendar");
    await app.press("id:extension-action-open-calendar");
    await app.waitFor("task-sheet");
    const yesterday = day(-1);
    if (yesterday.slice(0, 7) !== day(0).slice(0, 7)) {
      await app.press("label:Previous month");
    }
    await app.waitFor(`id:date-${yesterday}`);
    expect(app.shows(`label:${yesterday}, Has records`)).toBe(true);
    await app.press(`id:date-${yesterday}`);
    expect(app.shows("id:task-sheet")).toBe(true);
    expect(app.shows("id:native-records-record-day")).toBe(false);
    await app.press("task-actions >> text:/^Choose /");
    await app.waitFor("id:native-records-record-day");
    await app.waitFor("text:Meal yesterday 13");
    await app.back();
    await app.waitFor("id:extension-action-open-calendar");
    await app.press("label:Assets");
    await app.waitFor("id:native-assets-overview");
    await app.waitFor("text:资产");
    await app.waitFor("id:extension-action-tool-create-account");
    await app.waitFor("id:pane-records", { state: "gone" });
    await app.press("label:Review");
    await app.waitFor("id:native-review-overview");
    await app.waitFor("id:extension-action-period-week-0");
    await app.waitFor("id:pane-assets", { state: "gone" });
    await app.press("id:extension-action-period-week-0");
    await app.waitFor("id:extension-action-period-week-0 >> text:/进行中/");
    expect(app.accessibility("id:extension-action-period-week-0")?.selected).toBe(true);
    await app.back();
    await app.waitFor("id:pane-today");
    await app.press("label:Settings");
    await app.waitFor("text:6/6 extensions running");
    expect(app.shows("label:/^Garmin, /")).toBe(false);
    expect(app.shows("label:Garmin 健康")).toBe(false);
    await app.waitUntil(() => app.layout("text:Extensions") !== null);
    const extensions = app.layout("text:Extensions")!;
    if (extensions.clipped) await app.scroll("text:Connections", 500);
    await app.press("text:Extensions");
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
