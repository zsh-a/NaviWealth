import { expect, open, test } from "nsh/test";

// Desktop visual acceptance with the app's synthetic, private preview ledger:
// NW_PREVIEW=finance,assets,holdings,meals nsh test --target linux tests/ui/finance-native.test.ts
// Accounting and edit/undo assertions live in the Rust headless suites.
test("V5 native record and asset details", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("../..", {
      locale: "en-US",
      width: colorScheme === "light" ? 390 : 360,
      height: colorScheme === "light" ? 844 : 640,
      colorScheme,
      reducedMotion: true,
      network: {},
      host: { params: { testMode: true } },
    });
    await app.waitFor("id:extension-action-quick-expense");
    await app.press("id:extension-action-quick-expense");
    await app.waitFor("label:Amount");
    await app.screenshot(`.nsh/finance-quick-${colorScheme}.png`);
    await app.back();
    await app.waitFor("task-sheet", { state: "gone" });
    await app.waitFor("label:Records");
    await app.press("label:Records");
    await app.waitFor("text:−¥31.50");
    await app.press("text:−¥31.50");
    await app.waitFor("task-sheet >> text:Spending");
    expect(app.shows("label:Amount")).toBe(false);
    await app.screenshot(`.nsh/v5-money-${colorScheme}.png`);
    await app.press("id:record-edit");
    await app.waitFor("label:Amount");
    await app.screenshot(`.nsh/finance-edit-${colorScheme}.png`);
    await app.press("task-sheet >> label:Back");
    await app.waitFor("task-sheet >> text:Spending");
    expect(app.shows("label:Amount")).toBe(false);
    await app.press("task-sheet >> label:Close");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.waitFor("text:Beef noodle soup");
    await app.press("text:Beef noodle soup");
    await app.waitFor("task-sheet >> text:Nutrition");
    await app.screenshot(`.nsh/v5-meal-${colorScheme}.png`);
    await app.press("task-sheet >> label:Close");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.press("label:Assets");
    await app.waitFor("id:extension-action-group-holdings >> text:Holdings");
    await app.scroll("id:pane-assets", 360);
    await app.press("text:Wallet");
    await app.waitFor("id:native-assets-account");
    await app.screenshot(`.nsh/v5-account-${colorScheme}.png`);
    await app.press("label:Back");
    await app.waitFor("id:extension-action-group-holdings >> text:Holdings");
    const holding = "id:extension-action-holding-0";
    await app.waitFor(holding + " >> text:CSI 300 ETF");
    const row = app.layout(holding)!;
    const dock = app.layout("id:floating-dock-bar")!;
    if (row.y + row.height > dock.y) {
      await app.scroll("id:pane-assets", row.y + row.height - dock.y + 16);
    }
    expect(app.layout(holding)!.y + row.height).toBeLessThan(dock.y);
    await app.press(holding);
    await app.waitFor("id:native-assets-holding");
    await app.screenshot(`.nsh/v5-holding-${colorScheme}.png`);
    await app.back();
    await app.press("label:Records");
    await app.waitFor("text:Bank → Wallet");
    await app.press("text:Bank → Wallet");
    await app.waitFor("task-sheet >> text:From account · Bank");
    await app.waitFor("task-sheet >> text:To account · Wallet");
    await app.screenshot(`.nsh/finance-movement-${colorScheme}.png`);
    await app.press("id:record-edit");
    await app.waitFor("label:Swap accounts");
    await app.screenshot(`.nsh/finance-transfer-${colorScheme}.png`);
    await app.press("label:Swap accounts");
    await app.waitFor("label:From account >> text:Wallet");
  }
});
