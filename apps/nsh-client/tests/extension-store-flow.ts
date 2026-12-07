import { expect, open } from "nsh/test";

export async function exerciseStore(capture: boolean) {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("..", {
      locale: "en-US",
      colorScheme,
      width: colorScheme === "light" ? 390 : 360,
      height: colorScheme === "light" ? 844 : 640,
      reducedMotion: true,
      network: {},
      host: { params: { testMode: true } },
    });
    const snap = async (name: string) => {
      if (capture) await app.screenshot(`.nsh/store-${colorScheme}-${name}.png`);
    };
    await app.waitFor("label:Settings");
    await app.press("label:Settings");
    await app.waitFor("text:Connections");
    await app.scroll("text:Connections", 500);
    await app.press("text:Extensions");
    await app.waitFor("id:extension-asset-overview");
    expect(app.shows("id:extension-caffeine")).toBe(false);
    await snap("installed");
    await app.press("text:Store");
    await app.waitFor("id:store-asset-history");
    await snap("catalog");
    await app.type("id:extension-store-search", "caffeine");
    await app.waitFor("id:store-caffeine");
    await app.waitFor("id:store-asset-history", { state: "gone" });
    await snap("search");
    await app.back();
    await app.back();
    await app.press("label:Assets");
    await app.waitFor("id:extension-action-tool-asset-history");
    await app.press("id:extension-action-tool-asset-history");
    await app.waitFor("text:Install and open");
    await snap("recovery");
  }
}
