import { open, test } from "nsh/test";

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
    await snap("pinned-today");

    // A real row below the sticky band still opens its read-only task sheet.
    await app.press("text:Today purchase 10");
    await app.waitFor("task-sheet >> text:Details");
    await app.press("task-sheet >> label:Close");
    await app.waitFor("text:Today purchase 10");
    await app.scroll("id:records-scroll", 900);
    await app.waitFor("text:Spending ¥120.00");
    await snap("pinned-yesterday");

    // Further scrolling reaches the collapsed body span, then the normal
    // older ledger day: it never leaves Yesterday floating over the span.
    await app.scroll("id:records-scroll", 780);
    await app.waitFor("text:/2 weight-only days/");
    await snap("body-run");
    await app.press("label:/Show daily records$/");
    await app.waitFor("text:70.3 kg");
    await snap("expanded-run");
  }
}, 150000);
