import { expect, open, test } from "nsh/test";

// NW_PREVIEW=extension-charts nsh test --target linux tests/extension-charts-native.test.ts
// Uses the same .nwx package as the headless permission/schema regression.
test("V5 native read-only extension charts", async () => {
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
    await app.waitFor("text:Habit dashboard");
    await app.scroll("text:Start recording", 510);
    await app.waitFor("label:Daily limit");
    expect(app.accessibility("label:Daily limit")?.role).toBe("progressbar");
    await app.screenshot(`.nsh/v5-extension-charts-${colorScheme}.png`);
    if (colorScheme === "dark") {
      await app.scroll("text:Habit dashboard", 250);
      await app.screenshot(`.nsh/v5-extension-charts-${colorScheme}-tail.png`);
    }
    await app.scroll("text:Habit dashboard", 600);
    await app.waitFor("text:Chart examples · sample data");
    await app.screenshot(`.nsh/v5-advanced-charts-${colorScheme}.png`);
    await app.scroll("text:Chart examples · sample data", 460);
    await app.waitFor("text:Example flows");
    await app.screenshot(`.nsh/v5-advanced-flows-${colorScheme}.png`);
  }
}, 90000);
