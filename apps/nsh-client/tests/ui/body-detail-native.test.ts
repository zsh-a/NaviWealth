import { expect, open, test } from "nsh/test";

// NW_PREVIEW=weights nsh test --target linux tests/ui/body-detail-native.test.ts
// The preview fixture is private and synthetic, never the owner's database.
test("V5 saved body record detail", async () => {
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
    await app.waitFor("label:/^Body metrics, /");
    await app.press("label:/^Body metrics, /");
    await app.waitFor("task-sheet >> text:Details");
    expect(app.shows("Save weight")).toBe(false);
    await app.screenshot(`.nsh/v5-body-detail-${colorScheme}.png`);
    await app.press("text:Edit weight");
    await app.waitFor("text:Save weight");
    await app.press("label:Back");
    await app.waitFor("text:Edit weight");
  }
});
