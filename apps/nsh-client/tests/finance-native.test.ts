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
    await app.waitFor("label:/^Lunch, −¥31.50/");
    await app.press("label:/^Lunch, −¥31.50/");
    await app.waitFor("task-sheet >> text:Details");
    expect(app.shows("label:Amount")).toBe(false);
    await app.screenshot(`.nsh/v5-money-${colorScheme}.png`);
    await app.press("task-sheet >> text:Edit");
    await app.waitFor("label:Amount");
    await app.press("task-sheet >> text:Cancel");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.press("label:Beef noodle soup, 572 kcal");
    await app.waitFor("task-sheet >> text:Nutrition");
    await app.screenshot(`.nsh/v5-meal-${colorScheme}.png`);
    await app.press("task-sheet >> label:Close");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.press("label:Assets");
    await app.waitFor("text:Holdings");
    await app.scroll("text:Net worth", 360);
    await app.press("label:/^Wallet, ¥/");
    await app.waitFor("text:Info");
    await app.screenshot(`.nsh/v5-account-${colorScheme}.png`);
    await app.press("label:Back");
    await app.waitFor("text:Holdings");
    await app.press("label:/^CSI 300 ETF, ¥/");
    await app.waitFor("text:Record trade");
    await app.screenshot(`.nsh/v5-holding-${colorScheme}.png`);
  }
});
