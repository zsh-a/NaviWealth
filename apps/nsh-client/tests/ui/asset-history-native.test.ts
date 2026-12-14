import { expect, open, test } from "nsh/test";

// NW_PREVIEW=finance,assets,holdings,history,snapshots NW_PREVIEW_ROUTE=asset-history nsh test --target linux tests/ui/asset-history-native.test.ts
// Inspect the installed first-party providers, using the desktop preview's
// dated ledger/price data and immutable valuation capture.
test("asset history and snapshot visual hierarchy", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("../..", {
      locale: "zh-CN",
      width: colorScheme === "light" ? 390 : 360,
      height: 844,
      colorScheme,
      reducedMotion: true,
      network: {},
      host: { params: { testMode: true } },
    });
    const snap = (name: string) => app.screenshot(`.nsh/asset-history-${colorScheme}-${name}.png`);
    await app.waitFor("id:native-asset-history");
    await app.waitFor("id:extension-control-history-period-all");
    await app.waitFor("id:extension-sparkline");
    await snap("history");
    await app.press("id:extension-control-history-period-month");
    await app.waitFor("id:extension-action-history-breakdown");
    await app.press("id:extension-action-history-breakdown");
    await app.waitFor("text:资产变化来源");
    await app.waitFor("id:extension-action-source-holding");
    await snap("breakdown");
    await app.press("id:extension-action-source-holding");
    await app.waitFor("text:沪深300ETF");
    await snap("holding-source");
    await app.press("label:返回");
    await app.waitFor("id:native-asset-history");
    await app.press("label:历史口径: 留存快照");
    await app.waitFor("id:native-snapshot-history");
    await app.waitFor("id:extension-action-snapshot-0");
    expect(app.shows("id:extension-control-snapshot-period-month")).toBe(false);
    await snap("snapshots");
    await app.press("id:extension-action-snapshot-0");
    await app.waitFor("text:快照明细");
    await snap("snapshot-detail");
  }
}, 180000);
