import { expect, open, test } from "nsh/test";

test("segmented controls preview without committing until release", async () => {
  const app = await open("../..", {
    locale: "en-US",
    // Last week ends in this month. Switching units must preserve that day.
    clock: { time: Date.parse("2026-12-16T12:00:00Z") },
    platform: "android",
    colorScheme: "light",
    reducedMotion: true,
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("label:Records");
  await app.press("label:Records");
  const all = "id:extension-action-kind-all";
  const body = "id:extension-action-kind-body";
  await app.waitFor(body);
  const center = (selector: string) => {
    const frame = app.layout(selector)!;
    return frame.x + frame.width / 2;
  };
  const to = (from: string, target: string) => ({ x: center(target) - center(from), y: 1 });
  const selected = (selector: string) => app.accessibility(selector)?.selected;
  const accent = app.spanStyle(all + " >> text:All").color;
  const muted = app.spanStyle(body + " >> text:Body").color;
  await app.dragAndHold(all, to(all, body));
  expect(app.spanStyle(body + " >> text:Body").color).toBe(accent);
  expect(app.spanStyle(all + " >> text:All").color).toBe(muted);
  expect(selected(all)).toBe(true);
  expect(selected(body)).toBe(false);
  await app.drop();
  expect(selected(body)).toBe(true);

  await app.drag(body, { x: 1, y: 90 });
  expect(selected(body)).toBe(true);
  await app.touch([
    {
      id: 1,
      actions: [
        { type: "down", target: body },
        { type: "move", position: { x: 0, y: 24 } },
        { type: "move", position: { x: -100, y: 24 } },
        { type: "cancel" },
      ],
    },
  ]);
  expect(selected(body)).toBe(true);
  expect(app.spanStyle(body + " >> text:Body").color).toBe(accent);
  await app.drag(body, to(body, all));
  expect(selected(all)).toBe(true);
  await app.press("label:Review");
  const week = "id:extension-action-period-week";
  const month = "id:extension-action-period-month";
  await app.waitFor("id:review-presented-period >> text:Last week");
  await app.drag(week, to(week, month));
  await app.waitFor("id:review-presented-period >> text:Month to date");
  expect(selected(month)).toBe(true);
  await app.press(week);
  await app.waitFor("id:review-presented-period >> text:Last week");
  expect(selected(week)).toBe(true);

  // Settings opens from Today.
  await app.press("label:Today");
  await app.waitFor("label:Settings");
  await app.press("label:Settings");
  await app.press("label:/^Appearance, /");
  const lightInk = app.spanStyle("text:Appearance").color;
  await app.drag("text:Match system", to("text:Match system", "text:Dark"));
  await app.waitUntil(() => app.spanStyle("text:Appearance").color !== lightInk);
});
