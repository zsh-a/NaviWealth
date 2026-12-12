import { expect, open, test } from "nsh/test";

// The native desktop host provides neither Android capture nor diagnostics.
// The populated states and trace drill-down are exercised with the host
// contract fixture in headless tests/recording/incoming.rs and tests/shell/diagnostics.rs.
test("capture and diagnostics unavailable states on native phone layout", async () => {
  const app = await open("../..", {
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
  await app.waitFor("label:/^凭证采集, /");
  await app.press("label:/^凭证采集, /");
  await app.waitFor("text:此设备暂不可用");
  expect(app.shows("label:开启支付通知采集")).toBe(false);
  expect(app.shows("label:开启支付页面采集")).toBe(false);
  expect(app.shows("label:开启银行短信采集")).toBe(false);
  await app.screenshot(".nsh/auto-capture-settings.png");
  await app.press("label:/^查看采集诊断, /");
  await app.waitFor("text:诊断服务暂不可用");
  expect(app.shows("text:导出报告")).toBe(false);
  expect(app.shows("text:清除日志")).toBe(false);
  await app.screenshot(".nsh/diagnostics-settings.png");
}, 120000);
