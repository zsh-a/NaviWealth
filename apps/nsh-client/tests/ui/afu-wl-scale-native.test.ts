import { expect, open, test } from "nsh/test";

// Run in the native Linux development host with NW_PREVIEW=afu-wl-scale.
test("Installed AFU-WL provider renders in both appearances", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("../..", {
      locale: "zh-CN",
      colorScheme,
      width: 390,
      height: 844,
      reducedMotion: true,
      network: {},
      storage: { "fixture.settings": JSON.stringify({ height_cm: 170, birth_date: "2003-01-01", sex: "male" }) },
      host: { params: { testMode: true } },
    });
    await app.waitFor("id:extension-action-scale");
    try {
      await app.scroll("id:extension-action-scale", 500);
    } catch (error) {
      if (!String(error).includes("cannot scroll by")) throw error;
    }
    await app.press("id:extension-action-scale");
    await app.waitFor("id:scale-panel");
    await app.screenshot(`.nsh/afu-wl-scale-${colorScheme}-measurement.png`);
    await app.back();
    await app.press("label:设置");
    await app.waitFor("label:AFU-WL 体脂秤");
    await app.press("label:AFU-WL 体脂秤");
    await app.waitFor("id:extension-action-scale");
    expect(app.shows("id:extension-action-scale")).toBe(true);
    await app.screenshot(`.nsh/afu-wl-scale-${colorScheme}-settings.png`);
  }
}, 120000);
