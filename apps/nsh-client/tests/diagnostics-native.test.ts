import { expect, open, test } from "nsh/test";

// The native desktop host does not implement Android diagnostics. Exercise
// the real unavailable state; the populated history and trace interaction
// are covered by tests/diagnostics.rs with the host contract fixture.
test("diagnostics unavailable state on native phone-sized layout", async () => {
  const app = await open("..", {
    locale: "zh-CN",
    width: 390,
    height: 844,
    colorScheme: "dark",
    reducedMotion: true,
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("label:设置");
  await app.press("label:设置");
  await app.waitFor("label:/^诊断与日志/");
  if (app.layout("label:/^诊断与日志/")?.clipped) await app.scroll("text:数据与隐私", 360);
  await app.press("label:/^诊断与日志/");
  await app.waitFor("text:诊断服务暂不可用");
  await app.screenshot(".nsh/diagnostics-settings.png");
  expect(app.shows("text:诊断与日志")).toBe(true);
}, 120000);
