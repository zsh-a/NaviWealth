import { expect, open, test } from "nsh/test";

// Native first-use surfaces; no synthetic business records.
test("V5 first-use surfaces", async () => {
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
    await app.waitFor("text:Start recording");
    await app.screenshot(`.nsh/v5-empty-today-${colorScheme}.png`);
    await app.press("label:Records");
    await app.waitFor("text:Nothing recorded yet");
    await app.screenshot(`.nsh/v5-empty-records-${colorScheme}.png`);
    await app.press("label:Assets");
    await app.waitFor("text:No accounts yet");
    await app.screenshot(`.nsh/v5-empty-assets-${colorScheme}.png`);
    await app.press("label:Review");
    await app.waitFor("text:Build a week of records");
    expect(app.shows("Generate reading")).toBe(false);
    await app.screenshot(`.nsh/v5-empty-review-${colorScheme}.png`);
  }
});
