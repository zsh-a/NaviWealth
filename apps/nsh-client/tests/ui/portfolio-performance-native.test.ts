import { open, test } from "nsh/test";

async function portfolio(fixture: string) {
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "light",
    reducedMotion: true,
    clock: { time: Date.parse("2026-12-05T12:00:00Z") },
    network: {},
    storage: { "fixture.finance": fixture },
    host: { params: { testMode: true } },
  });
  const tap = async (id: string) => {
    await app.waitFor(id);
    await app.press(id);
  };
  await tap("label:资产");
  return { app, tap };
}

test("Contributions and daily profit", async () => {
  const { app, tap } = await portfolio("investments");
  await tap("id:extension-action-hero-full-history");
  await tap("id:extension-control-history-period-week");
  await tap("id:extension-action-performance");
  await app.waitFor("id:extension-control-returns-impact");
  await app.scroll("id:native-asset-history", 490);
  await app.wait(350);
  await tap("id:extension-control-returns-impact");
  await app.waitFor("text:期末集中度");
  await app.scroll("id:native-asset-history", 260);
  await app.screenshot(".nsh/contributors.png");
  await tap("id:extension-control-returns-days");
  await app.waitFor("id:profit-selected");
  await tap("id:extension-action-profit-2026-12-04");
  await app.waitFor("text:12月4日");
  await app.screenshot(".nsh/profit.png");
}, 150000);

test("Allocation target validation and drift", async () => {
  const { app, tap } = await portfolio("investment-bars");
  await tap("id:extension-action-asset-analysis");
  await app.waitFor("id:extension-action-targets");
  await tap("id:extension-action-targets");
  await tap("id:extension-action-target-edit");
  await app.waitFor("id:target-cn_a");
  await app.scroll("id:pane-assets", 490);
  const weight = "id:target-us_stock";
  await app.type("id:target-cn_a", "80");
  await app.type(weight, "25");
  await tap("id:extension-action-target-save");
  await app.waitFor("text:目标合计不能超过 100%");
  await app.clear(weight);
  await app.type(weight, "20");
  await tap("id:extension-action-target-save");
  await app.waitFor("text:/目标 80.0%/");
  await app.waitFor("text:/目标 20.0%/");
  await app.screenshot(".nsh/targets.png");
  await tap("id:extension-action-targets");
  await tap("id:extension-action-targets");
  await app.waitFor("text:/目标 80.0%/");
}, 150000);
