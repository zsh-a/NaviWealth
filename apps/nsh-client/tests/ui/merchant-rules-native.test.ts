import { expect, open, test } from "nsh/test";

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
