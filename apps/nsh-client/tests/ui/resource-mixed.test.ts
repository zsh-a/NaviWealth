import { expect, open, test } from "nsh/test";

test("continuous resource preserves chart instance and plot geometry through pending and empty results", async () => {
  const app = await open("../fixtures/resource-view.tsx", { locale: "zh-CN", reducedMotion: true });
  await app.waitFor("text:Mount 1");
  await app.waitFor("label:CNY 20.00");
  const initial = app.layout("id:trend-inspector");
  if (!initial) throw new Error("Missing chart");
  const after = app.layout("id:after-resource")?.y;
  await app.press("Request");
  await app.waitFor("text:正在更新…");
  expect(app.shows("text:Mount 1")).toBe(true);
  expect(app.shows("label:CNY 20.00")).toBe(true);
  expect(app.layout("id:trend-inspector")?.y).toBe(initial.y);
  expect(app.layout("id:trend-inspector")?.height).toBe(initial.height);
  expect(app.layout("id:after-resource")?.y).toBe(after);
  await app.press("Fail");
  await app.waitFor("text:读取失败");
  expect(app.shows("text:正在更新…")).toBe(false);
  expect(app.shows("label:CNY 20.00")).toBe(true);
  await app.press("重试");
  await app.waitFor("text:正在更新…");
  expect(app.shows("text:读取失败")).toBe(false);
  await app.press("Publish");
  await app.waitFor("label:CNY 35.00");
  expect(app.shows("text:Mount 1")).toBe(true);
  expect(app.layout("id:trend-inspector")?.y).toBe(initial.y);
  expect(app.layout("id:trend-inspector")?.height).toBe(initial.height);
  expect(app.layout("id:after-resource")?.y).toBe(after);
  expect(app.shows("text:最高")).toBe(true);
  expect(app.shows("text:最低")).toBe(true);
  await app.press("Flat");
  await app.waitFor("label:CNY 8.00");
  expect(app.shows("text:最高")).toBe(false);
  expect(app.shows("text:最低")).toBe(false);
  expect(app.layout("id:trend-inspector")?.y).toBe(initial.y);
  expect(app.layout("id:after-resource")?.y).toBe(after);
  await app.press("Empty");
  await app.waitFor("text:暂无完整估值");
  expect(app.shows("text:Mount 1")).toBe(true);
  expect(app.shows("text:/^—$/")).toBe(false);
  expect(app.layout("id:trend-inspector")?.y).toBe(initial.y);
  expect(app.layout("id:trend-inspector")?.height).toBe(initial.height);
  expect(app.layout("id:after-resource")?.y).toBe(after);
  await app.press("Clear");
  await app.waitFor("id:trend-inspector", { state: "gone" });
  await app.press("Publish");
  await app.waitFor("text:Mount 2");
  await app.waitFor("label:CNY 35.00");
});

test("a chart keeps its cursor on refresh but does not restore it across periods", async () => {
  const app = await open("../fixtures/resource-view.tsx", { locale: "zh-CN", reducedMotion: true });
  const read = (amount: string) =>
    app.waitUntil(() => app.accessibility("id:extension-trend-readout")?.label === amount);
  await read("CNY 20.00");
  const chart = app.layout("id:trend-inspector")!;
  await app.press("id:trend-inspector", {
    position: { x: chart.width * 0.05, y: chart.height / 2 },
  });
  await read("CNY 10.00");
  await app.press("Short");
  await read("CNY 10.00");
  await app.press("Request");
  await app.press("Fail");
  await read("CNY 10.00");
  await app.press("Publish");
  await read("CNY 35.00");
  await app.press("Short");
  await read("CNY 20.00");
});
