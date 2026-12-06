import { expect, open, test } from "nsh/test";

// Android development host; no preview data or system credential access.
// nsh test --target android --device emulator-5554 tests/v5-back-native.test.ts
test("V5 Back first closes the current surface, then returns to Today", async () => {
  const app = await open("..", {
    locale: "en-US",
    reducedMotion: true,
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("id:pane-today");
  await app.press("label:Records");
  await app.waitFor("id:pane-records");
  await app.press("label:Go to a day");
  await app.waitFor("text:Go to a day");
  await app.back();
  await app.waitFor("text:Go to a day", { state: "gone" });
  await app.press("text:Money");
  await app.back();
  expect(app.shows("id:pane-records")).toBe(true);
  await app.back();
  await app.waitFor("id:pane-today");
  await app.press("label:Conversation");
  await app.waitFor("label:Message");
  await app.back();
  await app.waitFor("id:pane-today");
  await app.press("label:Settings");
  await app.waitFor("id:settings-status");
  await app.press("label:/^Connect a model account, /");
  await app.waitFor("label:Back");
  await app.back();
  await app.waitFor("id:settings-status");
  await app.back();
  await app.waitFor("id:pane-today");
  await app.screenshot(".nsh/v5-back-android.png");
}, 120000);
