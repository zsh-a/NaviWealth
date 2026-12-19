import { expect, open, test } from "nsh/test";

// NW_PREVIEW=statement-review NW_PREVIEW_ROUTE=statement-import nsh test --target linux tests/ui/statement-native.test.ts
// The real file parser and saved manual transaction support these visual states.
test("V5 native statement review, duplicate, confirmation and receipt", async () => {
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
    const snap = (name: string) => app.screenshot(`.nsh/v5-import-${colorScheme}-${name}.png`);
    await app.waitFor("id:import-summary >> text:Selected 2");
    await snap("review");
    await app.press("text:/^Matched .*Compare$/");
    await app.waitFor("text:/^CNY .*File net/");
    await snap("audit");
    await app.press("text:/^Matched .*Compare$/");
    await app.press("label:Map 花呗");
    await app.waitFor("task-sheet >> text:Credit wallet");
    await snap("mapping");
    await app.press("task-sheet >> label:/^Credit wallet, /");
    await app.waitFor("id:import-summary >> text:Selected 3");
    await app.scroll("text:Statement check", 235);
    await app.press("text:Duplicates 1");
    await app.press("label:Select Duplicate cafe");
    await app.waitFor("task-sheet >> text:Kept cafe");
    await snap("duplicate");
    await app.press("task-sheet >> text:Keep unselected");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.press("id:import-summary >> text:Import 3");
    await app.waitFor("task-sheet >> text:Includes 3 selected records outside this filter.");
    await snap("confirm");
    await app.press("task-sheet >> text:Confirm import");
    await app.waitFor("3 records saved");
    await snap("done");
    await app.press("Undo import");
    await app.waitFor("label:Records");
    expect(app.shows("3 records saved")).toBe(false);
  }
}, 120000);
