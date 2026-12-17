import { expect, open } from "nsh/test";

export async function exerciseStore(capture: boolean, fixedViewport = true) {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("../..", {
      locale: "en-US",
      colorScheme,
      ...(fixedViewport
        ? {
            width: colorScheme === "light" ? 390 : 360,
            height: colorScheme === "light" ? 844 : 640,
          }
        : {}),
      reducedMotion: true,
      network: {},
      host: { params: { testMode: true } },
    });
    const snap = async (name: string) => {
      if (capture)
        await app.screenshot(
          `.nsh/store-${fixedViewport ? "" : "android-"}${colorScheme}-${name}.png`,
        );
    };
    await app.waitFor("label:Settings");
    await app.press("label:Settings");
    await app.waitFor("text:Personal Agent");
    await app.scroll("text:Personal Agent", 500);
    await app.press("text:Extensions");
    await app.waitFor("id:built-in-features");
    await app.press("id:built-in-features");
    await app.waitFor("id:extension-asset-overview");
    expect(app.shows("id:extension-subs")).toBe(false);
    await snap("installed");
    await app.press("id:extension-asset-overview >> text:资产概览");
    await app.waitFor("text:Open extension page");
    await app.waitFor("text:Disable");
    expect(app.enabled("text:Open extension page")).toBe(true);
    await snap("detail");
    await app.back();
    await app.waitFor("id:extension-asset-overview");
    await app.press("text:Store");
    await app.waitFor("id:store-garmin-health");
    await snap("catalog");
    // The English keyword appears only in the listing's display metadata.
    await app.type("id:extension-store-search", "reminders");
    await app.waitFor("id:store-subs");
    await app.waitFor("id:store-garmin-health", { state: "gone" });
    await snap("search");
    await app.press("label:Clear search");
    await app.waitFor("id:store-garmin-health");
    await app.back();
    await app.back();
    await app.press("label:Assets");
    await app.waitFor("id:extension-action-tool-prices-and-rates");
    await snap("assets");
  }
}
