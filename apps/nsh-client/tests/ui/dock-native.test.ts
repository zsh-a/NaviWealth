import { expect, open, test } from "nsh/test";

const fixtureTime = Date.parse("2026-12-05T12:00:00Z");
// The first 16-row page ends halfway through a dense day. The next
// ends on a single record: both paging owners must reach the oldest row.
const timestamps = Array.from({ length: 36 }, (_, index) =>
  index >= 17 && index <= 22
    ? fixtureTime - 13 * 86_400_000 - (22 - index) * 60_000
    : fixtureTime - (35 - index) * 86_400_000,
);
const meals = timestamps.map((time, index) => ({
  id: `dock-meal-${index}`,
  day: new Date(time).toISOString().slice(0, 10),
  logged_at_ms: time,
  slot: "lunch",
  title: `Dock meal ${String(index + 1).padStart(2, "0")}`,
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

// Actual native backdrop capture over a moving timeline, not a screenshot of
// a static empty canvas. Runs with the Android or Linux development host.
for (const colorScheme of ["light", "dark"] as const) {
  test(`floating dock preserves geometry, selection and scroll clearance (${colorScheme})`, async () => {
    const app = await open("../..", {
      locale: "en-US",
      colorScheme,
      clock: { time: fixtureTime },
      reducedMotion: false,
      storage: { "fixture.meals": JSON.stringify({ version: 1, meals }) },
      network: {},
      host: { params: { testMode: true } },
    });
    await app.waitFor("id:native-today-overview");
    const today = app.layout("label:Today")!;
    // A release just across the boundary must not also press the starting tab.
    await app.dragAndHold("label:Today", { x: today.width * 0.68, y: 0 });
    expect(app.accessibility("label:Today")?.selected).toBe(true);
    await app.drop();
    await app.waitFor("id:native-records-overview");
    expect(app.accessibility("label:Records")?.selected).toBe(true);
    await app.press("label:Today");
    await app.waitFor("id:native-today-overview");
    const assets = app.layout("label:Assets")!;
    await app.drag("label:Today", {
      x: assets.x + assets.width / 2 - today.x - today.width / 2,
      y: 0,
    });
    await app.waitFor("id:native-assets-overview");
    expect(app.accessibility("label:Assets")?.selected).toBe(true);
    await app.press("label:Records");
    await app.waitFor("id:native-records-overview");
    await app.waitFor("text:Dock meal 36");
    const bar = app.layout("id:floating-dock-bar")!;
    const agent = app.layout("id:floating-dock-agent")!;
    expect(agent.height).toBe(bar.height);
    expect(agent.width).toBe(agent.height);
    expect(bar.x + bar.width).toBeLessThan(agent.x);
    expect(bar.clipped || agent.clipped).toBe(false);
    await app.screenshot(`.nsh/dock-floating-${colorScheme}-expanded.png`);
    await app.scroll("id:pane-records", 350);
    // Reading down keeps the bar's size and its labels.
    expect(app.layout("id:floating-dock-bar")?.height).toBe(bar.height);
    expect(app.shows("text:Records")).toBe(true);
    await app.screenshot(`.nsh/dock-floating-${colorScheme}-scrolled.png`);
    // The same pane appends more records and preserves bottom dock clearance.
    for (let step = 0; step < 20 && !app.shows("text:Dock meal 01"); step++) {
      await app.scroll("id:pane-records", 360);
    }
    await app.waitFor("text:Dock meal 01");
    // Check the entire press target, including the timestamp and subtitle.
    // A fractional text run can round differently from its clipping rectangle.
    const oldest = "id:extension-action-record-35";
    await app.waitFor(oldest + " >> text:Dock meal 01");
    const item = app.layout(oldest)!;
    const dock = app.layout("id:floating-dock-bar")!;
    if (item.clipped || item.y + item.height > dock.y) {
      await app.scroll("id:pane-records", Math.max(48, item.y + item.height - dock.y + 16));
    }
    await app.waitUntil(() => {
      const row = app.layout(oldest);
      const currentDock = app.layout("id:floating-dock-bar");
      return (
        !!row && !!currentDock && !row.clipped && row.y >= 0 && row.y + row.height <= currentDock.y
      );
    });
    expect(app.shows("id:extension-action-records-next")).toBe(false);
    // Check the full-width footer as well: the last row can clear the dock
    // while the return action is still behind it.
    const clear = () => {
      const footer = app.layout("id:extension-records-footer");
      return !!footer && !footer.clipped && footer.y + footer.height <= dock.y - 15;
    };
    if (!clear()) await app.scroll("id:pane-records", 360);
    await app.waitUntil(clear);
    const back = app.layout("id:extension-action-records-return-today")!;
    expect(back.y + back.height <= dock.y - 15).toBe(true);
    await app.screenshot(`.nsh/dock-floating-${colorScheme}-timeline-end.png`);
    await app.press(oldest);
    await app.waitFor("task-sheet >> text:Dock meal 01");
    await app.screenshot(`.nsh/dock-floating-${colorScheme}-last-meal.png`);
    await app.back();
    await app.waitFor("task-sheet", { state: "gone" });
    await app.press("label:Personal Agent");
    await app.waitFor("label:Message");
    await app.back();
    await app.waitFor("id:native-records-overview");
    await app.press("label:Records");
    await app.waitFor("text:Dock meal 36");
    expect(app.accessibility("label:Records")?.selected).toBe(true);
  }, 120000);
}
