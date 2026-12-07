import { expect, open, test } from "nsh/test";

// Desktop visual acceptance with the app's synthetic, private preview ledger:
// NW_PREVIEW=finance,assets,holdings,meals nsh test --target linux tests/finance-native.test.ts
// Accounting and edit/undo assertions live in the Rust headless suites.
test("V5 native record and asset details", async () => {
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
    await app.press("label:Records");
    await app.waitFor("text:Lunch");
    await app.press("text:Lunch");
    await app.waitFor("id:extension-action-record-open");
    await app.press("id:extension-action-record-open");
    await app.waitFor("task-sheet >> text:Details");
    expect(app.shows("label:Amount")).toBe(false);
    await app.screenshot(`.nsh/v5-money-${colorScheme}.png`);
    await app.press("task-sheet >> text:Edit");
    await app.waitFor("label:Amount");
    await app.press("task-sheet >> text:Cancel");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.back();
    await app.waitFor("text:Beef noodle soup");
    await app.press("text:Beef noodle soup");
    await app.waitFor("id:extension-action-record-open");
    await app.press("id:extension-action-record-open");
    await app.waitFor("task-sheet >> text:Nutrition");
    await app.screenshot(`.nsh/v5-meal-${colorScheme}.png`);
    await app.press("task-sheet >> label:Close");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.back();
    await app.press("label:Assets");
    await app.waitFor("text:持仓");
    await app.scroll("text:净资产", 360);
    await app.press("text:Wallet");
    await app.waitFor("id:native-assets-account");
    await app.screenshot(`.nsh/v5-account-${colorScheme}.png`);
    await app.press("label:Back");
    await app.waitFor("text:持仓");
    await app.press("text:CSI 300 ETF");
    await app.waitFor("id:native-assets-holding");
    await app.screenshot(`.nsh/v5-holding-${colorScheme}.png`);
  }
});
