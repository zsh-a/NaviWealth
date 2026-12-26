import { expect, open, test } from "nsh/test";

// Feature-enabled native build. The desktop flag seeds two real preceding
// ledger charges, a granted hook, and opens a parsed CSV.
// NW_PREVIEW=subscription-hook NW_PREVIEW_ROUTE=statement-import nsh test --target linux tests/ui/subscription-hook-native.test.ts
test("V5 subscription account-move proposal", async () => {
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
    const snap = (name: string) =>
      app.screenshot(`.nsh/v5-subscription-hook-${colorScheme}-${name}.png`);
    await app.waitFor("id:import-summary >> text:Selected 1");
    await app.press("id:import-summary >> text:Import 1");
    await app.waitFor("task-sheet >> text:Confirm import");
    await app.press("task-sheet >> text:Confirm import");
    await app.waitFor("1 record saved");
    if (colorScheme === "dark") {
      await app.press("Undo import");
      await app.press("label:Today");
      await app.waitFor("text:Fixed expenses");
      expect(app.shows("text:Did Apple Music change its payment account?")).toBe(false);
      return;
    }
    await app.press("Done");
    await app.press("label:Today");
    await app.waitFor("text:Did Apple Music change its payment account?");
    await app.press("id:today-import-check");
    await app.waitFor("task-sheet >> text:Update");
    await snap("suggestion");
    await app.press("text:Update");
    await app.waitFor("text:Did Apple Music change its payment account?", { state: "gone" });
    await app.press("id:extension-action-subscription-page");
    await app.waitFor("text:Plans");
    await app.waitFor("text:/.*New wallet.*/");
    await snap("updated");
  }
}, 150000);
