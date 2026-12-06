import { open, test } from "nsh/test";

// NW_PREVIEW=records-sticky,assets,holdings,meals,weights nsh test --target linux --fps tests/v5-motion-native.test.ts
// The fixture is a real local preview ledger and meal history. Motion is on.
test("V5 scrolling and tab crossfades in both themes", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("..", {
      locale: "en-US",
      width: colorScheme === "light" ? 390 : 360,
      height: colorScheme === "light" ? 844 : 640,
      colorScheme,
      reducedMotion: false,
      network: {},
      host: { params: { testMode: true } },
    });
    const shot = (name: string) => app.screenshot(`.nsh/v5-motion-${colorScheme}-${name}.png`);
    await app.waitFor("id:pane-today");
    await shot("today");
    await app.press("label:Records");
    await app.waitFor("id:pane-records");
    await app.waitFor("id:pane-today", { state: "gone" });
    await app.scroll("id:records-scroll", 440);
    await shot("records-scrolled");
    await app.press("label:Assets");
    await app.waitFor("id:pane-assets");
    await app.waitFor("id:pane-records", { state: "gone" });
    await app.wait(950); // the specified 900 ms palette morph has completed
    await shot("assets");
    await app.press("label:Review");
    await app.waitFor("id:pane-review");
    await app.waitFor("id:pane-assets", { state: "gone" });
    await app.wait(950);
    await shot("review");
    await app.press("label:Records");
    await app.waitFor("id:pane-records");
    await shot("records-returned");
  }
}, 150000);
