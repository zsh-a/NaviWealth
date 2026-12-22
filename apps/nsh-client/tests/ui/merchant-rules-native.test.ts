import { expect, open, test } from "nsh/test";
import { choosePeriod } from "./review-flow";

// nsh test --target android tests/ui/merchant-rules-native.test.ts
test("Merchant recommendations only apply to the selected exact name", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("../..", {
      locale: "zh-CN",
      colorScheme,
      reducedMotion: true,
      storage: { "fixture.finance": "rules" },
      network: {},
      host: { params: { testMode: true } },
    });
    const snap = (name: string) => app.screenshot(`.nsh/merchant-${colorScheme}-${name}.png`);
    await app.waitFor("id:native-today-overview");
    await app.press("label:设置");
    await app.waitFor("id:settings-search");
    await app.type("id:settings-search", "自动记账");
    await app.waitFor("text:自动记账");
    await app.press("text:自动记账");
    await app.waitFor("text:商户分类");
    await app.press("text:商户分类");
    await app.waitFor("text:建议规则 · 2");
    await app.press("text:建议规则 · 2");
    await app.waitFor("label:/^Coffee ·/");
    await app.press("label:/^Coffee ·/");
    await app.waitFor("text:确认保存规则 · 1");
    await snap("selection");
    await app.press("text:确认保存规则 · 1");
    await app.waitFor("text:建议规则 · 1");
    await app.waitFor("text:Coffee");
    expect(app.shows("text:Tea")).toBe(false);
    await app.press("text:Coffee");
    await app.waitFor("text:/^近 30 天匹配 2 .*36.*与当前规则不同 0/");
    await snap("preview");
    await app.back();
    await app.waitFor("text:建议规则 · 1");
    await app.press("text:建议规则 · 1");
    await app.waitFor("label:/^Tea ·/");
    expect(app.shows("label:/^Coffee ·/")).toBe(false);
  }
}, 240000);

test("A correction remembers only the opted-in rule, and review uses the saved type", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    clock: { time: Date.parse("2026-12-19T12:00:00Z") },
    reducedMotion: true,
    storage: { "fixture.finance": "rules" },
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("id:native-today-overview");
  await app.press("label:记录");
  await app.waitFor("id:extension-action-record-0");
  await app.press("id:extension-action-record-0");
  await app.waitFor("id:record-edit");
  await app.press("id:record-edit");
  await app.waitFor("text:保存账目");
  await app.screenshot(".nsh/correction-editor.png");
  await app.press("task-sheet >> text:支出性质");
  await app.waitFor("task-sheet >> text:一次性");
  await app.press("task-sheet >> text:一次性");
  await app.waitFor("task-sheet >> text:餐饮");
  await app.press("task-sheet >> text:餐饮");
  await app.waitFor("task-sheet >> text:购物");
  await app.press("task-sheet >> text:购物");
  await app.waitFor("label:/^同步记住/");
  await app.press("label:/^同步记住/");
  await app.screenshot(".nsh/correction-opt-in.png");
  await app.press("text:保存账目");
  await app.waitFor("task-sheet", { state: "gone" });
  await app.press("id:extension-action-record-0");
  await app.waitFor("text:一次性 · 已修正分类");
  await app.waitFor("text:商户规则");
  await app.screenshot(".nsh/correction-saved.png");
  await app.press("task-header >> label:关闭");
  await app.waitFor("task-sheet", { state: "gone" });
  await app.press("label:回顾");
  await choosePeriod(app,"本周");
  await app.waitFor("id:extension-action-explain-spending");
  await app.press("id:extension-action-explain-spending");
  await app.waitFor("text:一次性");
  await app.waitFor("text:¥54.00");
  await app.waitFor("text:¥18.00");
  await app.screenshot(".nsh/correction-review.png");
  await app.press("id:extension-action-story-records");
  await app.waitFor("text:/.* · 一次性/");
  await app.screenshot(".nsh/correction-records.png");
}, 120000);
