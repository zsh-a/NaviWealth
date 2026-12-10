import { expect, open, test } from "nsh/test";

// The native desktop host provides neither Android capture nor diagnostics.
// The populated states and trace drill-down are exercised with the host
// contract fixture in headless tests/incoming.rs and tests/diagnostics.rs.
test("capture and diagnostics unavailable states on native phone layout", async () => {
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
  await app.waitFor("label:/^自动记账, /");
  await app.press("label:/^自动记账, /");
  await app.waitFor("text:仅支持 Android");
  expect(app.shows("label:开启支付通知记账")).toBe(false);
  expect(app.shows("label:开启无障碍自动记账")).toBe(false);
  expect(app.shows("label:开启短信自动记账")).toBe(false);
  await app.screenshot(".nsh/auto-capture-settings.png");
  await app.press("label:/^查看记账诊断, /");
  await app.waitFor("text:诊断服务暂不可用");
  expect(app.shows("text:导出报告")).toBe(false);
  expect(app.shows("text:清除日志")).toBe(false);
  await app.screenshot(".nsh/diagnostics-settings.png");
}, 120000);
