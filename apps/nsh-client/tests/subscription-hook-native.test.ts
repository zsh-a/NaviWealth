import { expect, open, test } from "nsh/test";

// Feature-enabled native build. The desktop flag seeds two real preceding
// ledger charges, a granted hook and checked enricher, and opens a parsed CSV.
// NW_PREVIEW=subscription-hook NW_PREVIEW_ROUTE=statement-import nsh test --target linux tests/subscription-hook-native.test.ts
test("V5 statement enrichment and subscription account-move proposal", async () => {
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
    const snap = (name: string) => app.screenshot(`.nsh/v5-subscription-hook-${colorScheme}-${name}.png`);
    await app.waitFor("id:import-summary >> text:Selected 2");
    await app.press("label:Review FRESH MARKET #0457");
    await app.press("text:Get extension suggestions");
    await app.waitFor("text:Merchant → Fresh Market");
    await snap("enrichment");
    await app.press("text:Apply suggestion");
    // The row editor is a task sheet. Save the current row and separately
    // confirm the statement; an extension suggestion never writes the book.
    await app.press("task-sheet >> text:Done");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.waitFor("label:Review Fresh Market");
    await app.press("id:import-summary >> text:Import 2");
    await app.waitFor("task-sheet >> text:Confirm import");
    await app.press("task-sheet >> text:Confirm import");
    await app.waitFor("2 records saved");
    if (colorScheme === "dark") {
      await app.press("Undo import");
      await app.press("label:Today");
      await app.waitFor("text:订阅");
      expect(app.shows("text:Apple Music 换了扣款账户？")).toBe(false);
      return;
    }
    await app.press("Done");
    await app.press("label:Today");
    await app.waitFor("text:Apple Music 换了扣款账户？");
    await app.scroll("text:Apple Music 换了扣款账户？", 350);
    await snap("suggestion");
    await app.press("text:Update");
    await app.waitFor("text:Apple Music 换了扣款账户？", {state:"gone"});
    await app.waitFor("text:New wallet");
    await snap("updated");
  }
}, 150000);
