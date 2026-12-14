import { expect, open, test } from "nsh/test";

// Use an extension-enabled development build and the actual checked sample package:
// NW_PREVIEW=ccb-import NW_PREVIEW_ROUTE=statement-import nsh test --target linux tests/ui/extension-import-native.test.ts
// The Rust integration test covers explicit owner package/file selection, revoke, restart and restore.
test("V5 native CCB extension import review", async () => {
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
    const snap = (name: string) => app.screenshot(`.nsh/v5-ccb-${colorScheme}-${name}.png`);
    await app.waitFor("text:/^Parsed locally by extension 建设银行导入 · /");
    await snap("review");
    await app.press("label:Map 建设银行储蓄卡(0457)");
    await app.waitFor("task-sheet >> label:Account name");
    await app.type("task-sheet >> label:Account name", "CCB checking");
    await app.press("task-sheet >> text:Use account");
    await app.waitFor("id:import-summary >> text:Selected 5");
    expect(app.shows("id:import-summary >> text:Spending ¥806.40")).toBe(true);
    expect(app.shows("id:import-summary >> text:Income ¥12,003.12")).toBe(true);
    await snap("ready");
    await app.press("id:import-summary >> text:Import 5");
    await app.waitFor("task-sheet >> text:Confirm import");
    await snap("confirm");
    await app.press("task-sheet >> text:Confirm import");
    await app.waitFor("5 records saved");
    await snap("done");
    await app.press("Undo import");
    await app.press("Import statement");
    await app.press("id:choose-reader");
    await app.waitFor("label:Choose 建设银行导入");
    if (colorScheme === "dark") await app.scroll("text:Choose a statement reader", 260);
    await snap("reader");
  }
}, 120000);
