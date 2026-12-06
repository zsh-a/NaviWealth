import { expect, open, test } from "nsh/test";

// Run against the isolated Android development host on an ADB emulator.
// The fixture enters through the real local meal migration; it does not
// use desktop-only preview routes, model requests, or production app data.
const day = (offset: number) => {
  const date = new Date();
  date.setDate(date.getDate() + offset);
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
};
const meals = [0, -1, -7].flatMap((offset) =>
  Array.from({ length: offset === -7 ? 1 : 13 }, (_, index) => {
    const date = day(offset);
    const name = offset === 0 ? "today" : offset === -1 ? "yesterday" : "last week";
    return {
      id: `android-v5-${offset}-${index}`,
      day: date,
      logged_at_ms: Date.parse(`${date}T12:00:00`) + index * 60000,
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

test("V5 Android native panes, scroll, date confirmation and Back", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("..", {
      locale: "en-US",
      colorScheme,
      reducedMotion: false,
      storage: { "meals.v1": JSON.stringify({ version: 1, meals }) },
      network: {},
      host: { params: { testMode: true } },
    });
    const shot = (name: string) => app.screenshot(`.nsh/v5-android-${colorScheme}-${name}.png`);
    await app.waitFor("id:pane-today");
    await app.waitFor("text:Meal today 13");
    await shot("today");
    // A stable, populated frame window for ADB gfxinfo sampling.
    await app.wait(7000);
    await app.press("label:Records");
    await app.waitFor("id:pane-records");
    await app.waitFor("id:pane-today", { state: "gone" });
    await app.wait(950);
    await app.scroll("id:records-scroll", 510);
    await shot("records-scrolled");
    // Retap brings the actual list back to its toolbar.
    await app.press("label:Records");
    await app.waitFor("label:Go to a day");
    await app.press("label:Go to a day");
    await app.waitFor("text:Go to a day");
    await app.press("task-body-scroll >> text:Yesterday");
    const confirm = "task-actions >> text:/^Choose /";
    await app.waitFor(confirm);
    expect(app.layout(confirm)?.clipped).toBe(false);
    await shot("date-picker");
    await app.press(confirm);
    await app.waitFor("text:All days");
    await app.waitFor("text:Meal yesterday 13");
    await shot("focused-day");
    await app.back();
    await app.waitFor("text:All days", { state: "gone" });
    await app.press("label:Assets");
    await app.waitFor("id:pane-assets");
    await app.waitFor("id:pane-records", { state: "gone" });
    await app.wait(950);
    await shot("assets");
    await app.press("label:Review");
    await app.waitFor("id:pane-review");
    await app.waitFor("id:pane-assets", { state: "gone" });
    await app.waitFor("text:Let AI read the selected period and say what changed.");
    await app.wait(950);
    await shot("review");
    await app.press("id:period-strip >> text:This week");
    await app.waitFor("text:This week is still in progress.");
    await app.wait(300);
    await shot("review-current");
    // Android's scroll clip flag can include the enclosing pane; compare
    // the measured label to its own strip and inspect the actual screenshot.
    const status = app.layout("id:period-strip >> text:In progress")!;
    const strip = app.layout("id:period-strip")!;
    expect(!status.hidden && status.width > 0 && status.height > 0).toBe(true);
    expect(status.y >= strip.y - 1 && status.y + status.height <= strip.y + strip.height + 1).toBe(
      true,
    );
    await app.back();
    await app.waitFor("id:pane-today");
    await app.waitFor("id:pane-review", { state: "gone" });
    await app.press("label:Conversation");
    await app.waitFor("label:Message");
    await shot("conversation");
    await app.back();
    await app.waitFor("id:pane-today");
    await app.press("label:Settings");
    await app.waitFor("id:settings-status");
    await shot("settings");
    await app.press("label:/^Connect a model account, /");
    await app.waitFor("label:Back");
    await app.back();
    await app.waitFor("id:settings-status");
    await app.back();
    await app.waitFor("id:pane-today");
  }
}, 240000);
