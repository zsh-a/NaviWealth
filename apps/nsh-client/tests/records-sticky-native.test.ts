import { expect, open, test } from "nsh/test";

// Desktop visual fixture writes actual dated ledger entries and weights.
// NW_PREVIEW=records-sticky NW_PREVIEW_ROUTE=records nsh test --target linux tests/records-sticky-native.test.ts
test("V5 continuous Records keeps the current glass day band while scrolling", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("..", {
      locale: "en-US",
      width: colorScheme === "light" ? 390 : 360,
      height: colorScheme === "light" ? 844 : 640,
      colorScheme,
      reducedMotion: true,
      network: {},
      host: { params: { testMode: true } },
    });
    const snap = (name: string) => app.screenshot(`.nsh/v5-records-sticky-${colorScheme}-${name}.png`);
    await app.waitFor("text:Today purchase 18");
    await app.waitFor("text:Spending ¥180.00");
    await snap("top");
    await app.scroll("id:records-scroll", 590);
    await app.waitFor("text:Spending ¥180.00");
    expect(app.layout("text:Spending ¥180.00")!.y < 80).toBe(true);
    await snap("pinned-today");

    // A real row below the sticky band still opens its read-only task sheet.
    await app.press("text:Today purchase 10");
    await app.waitFor("task-sheet >> text:Details");
    await app.press("task-sheet >> label:Close");
    await app.waitFor("text:Today purchase 10");
    await app.scroll("id:records-scroll", 1200);
    await app.waitFor("text:Spending ¥120.00");
    expect(app.layout("text:Spending ¥120.00")!.y < 80).toBe(true);
    await snap("pinned-yesterday");

    // Move the collapsed section's own measured boundary to the top, rather
    // than guessing an offset across different native row/viewport heights.
    const runSelector = "label:/Show daily records$/";
    if (app.layout(runSelector) === null) await app.scroll("id:records-scroll", 400);
    await app.waitFor(runSelector);
    const run = app.layout(runSelector)!;
    if (run.y > 0) await app.scroll("id:records-scroll", run.y + run.height / 3);
    await app.waitFor("text:/2 weight-only days/");
    await snap("body-run");
    await app.press(runSelector);
    await app.waitFor("text:70.3 kg");
    await snap("expanded-run");
  }
}, 150000);
