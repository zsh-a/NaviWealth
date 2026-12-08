import { expect, open } from "nsh/test";

export async function exerciseStore(capture: boolean, fixedViewport = true) {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("..", {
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
    await app.waitFor("text:Connections");
    await app.scroll("text:Connections", 500);
    await app.press("text:Extensions");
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
    await app.waitFor("id:store-asset-history");
    await snap("catalog");
    await app.type("id:extension-store-search", "subs");
    await app.waitFor("id:store-subs");
    await app.waitFor("id:store-asset-history", { state: "gone" });
    await snap("search");
    await app.back();
    await app.back();
    await app.press("label:Assets");
    await app.waitFor("id:extension-action-tool-asset-history");
    const tool = app.layout("id:extension-action-tool-asset-history");
    const dock = app.layout("label:Assets");
    if (tool && dock && (tool.clipped || tool.y + tool.height > dock.y)) {
      await app.scroll("id:pane-assets", Math.max(48, tool.y + tool.height - dock.y + 16));
    }
    await app.press("id:extension-action-tool-asset-history");
    await app.waitFor("text:Install and open");
    await snap("recovery");
  }
}
