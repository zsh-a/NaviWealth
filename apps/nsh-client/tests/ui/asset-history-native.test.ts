import { open, test } from "nsh/test";

// NW_PREVIEW=finance,assets,holdings,history,snapshots NW_PREVIEW_ROUTE=asset-history nsh test --target linux tests/ui/asset-history-native.test.ts
// Inspect the installed first-party providers, using the desktop preview's
// dated ledger/price data and immutable valuation capture.
test("asset history and snapshot visual hierarchy", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("../..", {
      locale: "zh-CN",
      width: colorScheme === "light" ? 390 : 360,
      height: 844,
      fontScale: colorScheme === "dark" ? 1.25 : 1,
      colorScheme,
      reducedMotion: colorScheme === "dark",
      network: {},
      host: { params: { testMode: true } },
    });
    const snap = async (name: string) => {
      if (colorScheme === "light") await app.wait(220);
      await app.screenshot(`.nsh/asset-history-${colorScheme}-${name}.png`);
    };
    await app.waitFor("id:native-asset-history");
    await app.waitFor("id:extension-control-history-period-all");
    await app.waitFor("id:extension-sparkline");
    await app.waitFor("text:变化来源");
    await snap("history");
    await app.press("id:extension-control-analysis-allocation");
    await app.waitFor("id:allocation-slice-0");
    await app.press("id:allocation-slice-0");
    await snap("distribution");
    await app.press("id:extension-control-analysis-performance");
    await app.waitFor("label:时间加权收益率");
    await snap("performance");
    await app.press("id:extension-control-analysis-trend");
    await app.waitFor("id:native-asset-history");
    await app.press("id:extension-control-history-period-month");
    await app.waitFor("text:变化来源");
    await app.waitFor("id:extension-action-source-holding");
    await app.press("id:extension-action-source-holding");
    await app.waitFor("text:沪深300ETF");
    await snap("holding-source");
    await app.press("id:extension-action-source-holding");
    await app.press("id:extension-action-history-daily");
    await app.waitFor("id:extension-action-history-day-0");
    await snap("daily");
    await app.press("id:extension-action-history-day-0");
    await app.waitFor("text:快照明细");
    await snap("snapshot-detail");
    const position = "id:holdings >> text:沪深300ETF";
    await app.waitFor(position);
    await app.press(position);
    await app.waitFor("text:估值来源");
    await snap("snapshot-valuation");
  }
}, 180000);
