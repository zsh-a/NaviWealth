import { expect, open, test } from "nsh/test";

// The preview seeds a local pending card without contacting a model:
// NW_PREVIEW=finance,account NW_PREVIEW_ROUTE=assistant-missing nsh test --target linux tests/ui/assistant-card-native.test.ts
test("V5 pending conversation card", async () => {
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
    await app.waitFor("Review before saving");
    await app.waitFor("text:−¥32.00");
    await app.waitFor("Which account was used?");
    expect(app.enabled("text:Confirm and save")).toBe(false);
    await app.screenshot(`.nsh/assistant-${colorScheme}-card.png`);
    await app.press("label:Account, Choose account");
    await app.press("text:Wallet");
    await app.waitUntil(() => app.enabled("text:Confirm and save"));
    await app.screenshot(`.nsh/assistant-${colorScheme}-card-ready.png`);
    await app.press("label:Edit amount");
    await app.waitFor("label:Amount");
    await app.waitFor("label:Account, Wallet");
    expect(app.shows("text:Confirm and save")).toBe(false);
    await app.screenshot(`.nsh/assistant-${colorScheme}-edit.png`);
    await app.press("text:Cancel");
    await app.waitFor("text:−¥32.00");
    await app.press("label:Edit amount");
    await app.waitFor("label:Time · HH:MM");
    await app.type("label:Time · HH:MM", "07:35");
    await app.press("text:Done editing");
    await app.waitFor("text:/.*07:35.*/");
    await app.screenshot(`.nsh/assistant-${colorScheme}-time.png`);
    // The updated card must stay actionable above the composer without an
    // extra scroll, including on the narrow dark viewport.
    await app.press("text:Confirm and save");
    await app.waitFor("Saved 1 record");
  }
});
