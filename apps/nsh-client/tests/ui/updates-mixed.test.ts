import { expect, open, test } from "nsh/test";

const latest = {
  version: "99.0.0",
  notes: "A newer release, with notes worth reading.",
  url: "https://github.com/zsh-a/NaviWealth/releases/download/nsh-v99.0.0/NaviWealth.apk",
  canInstall: true,
};

async function start(
  check: () => typeof latest | null,
  storage: Record<string, string> = {},
  actions = {},
) {
  const app = await open("../..", {
    locale: "en-US",
    platform: "android",
    reducedMotion: true,
    width: 390,
    height: 2400,
    storage,
    network: {},
    host: { params: { testMode: true }, handlers: {} },
    modules: {
      "nsh/updater": { shellInfo: { version: "1.0.0" }, checkForUpdate: check, ...actions },
    },
  });
  await app.waitFor("label:Settings");
  return app;
}

test("the NSH updater drives automatic and manual checks and keeps the last successful answer", async () => {
  let requests = 0;
  let answer: typeof latest | Error | null = latest;
  const check = () => {
    requests++;
    if (answer instanceof Error) throw answer;
    return answer;
  };
  const app = await start(check);
  await app.press("label:Settings");
  await app.waitFor("label:/^Version & updates, v.+ · Update available · v99.0.0$/");
  await app.press("label:/^Version & updates, v.+ · Update available · v99.0.0$/");
  await app.waitFor("text:A newer release, with notes worth reading.");
  await app.waitFor("text:Download update");
  expect(requests).toBe(1);

  const kept = app.storage()["nw.1.updates"];
  expect(JSON.parse(kept).release.url).toBe(latest.url);
  answer = { ...latest, url: "https://github.com/zsh-a/NaviWealth/releases/tag/asset-catalog" };
  await app.press("Check for updates");
  await app.waitFor("text:The check failed. Showing the last answer.");
  expect(app.storage()["nw.1.updates"]).toBe(kept);

  answer = new Error("temporarily unavailable");
  await app.press("Check for updates");
  await app.waitFor("text:The check failed. Showing the last answer.");
  await app.waitFor("text:Download update");
  expect(app.storage()["nw.1.updates"]).toBe(kept);
  expect(requests).toBe(3);

  app.dispose();
  const reopened = await start(check, { "nw.1.updates": kept });
  await reopened.press("label:Settings");
  await reopened.press("label:/^Version & updates, v.+ · Update available · v99.0.0$/");
  await reopened.waitFor("text:Download update");
  expect(requests).toBe(3);

  answer = null;
  await reopened.press("Check for updates");
  await reopened.waitFor("text:Up to date");
  await reopened.waitFor("text:/^v[0-9]+[.][0-9]+[.][0-9]+$/");
  await reopened.waitFor("text:Download update", { state: "gone" });
  expect(requests).toBe(4);
});

test("only the chosen APK can download and Android installation needs a separate tap", async () => {
  let offer = latest;
  let downloads = 0;
  let installs = 0;
  const app = await start(
    () => offer,
    {},
    {
      downloadUpdate: () => {
        downloads++;
        if (downloads === 1) throw new Error("verification failed");
        return null;
      },
      installAndRestart: () => {
        installs++;
        return null;
      },
    },
  );
  await app.press("label:Settings");
  await app.press("label:/^Version & updates, v.+ · Update available · v99.0.0$/");
  expect(downloads).toBe(0);
  offer = { ...latest, version: "99.0.1", url: latest.url.replace("99.0.0", "99.0.1") };
  await app.press("Download update");
  await app.waitFor("text:Update available · v99.0.1");
  expect(downloads).toBe(0);
  await app.press("Download update");
  await app.waitFor("text:Download or verification failed. Try again.");
  expect(installs).toBe(0);
  await app.press("Download update");
  await app.waitFor("text:Install update");
  expect(installs).toBe(0);
  await app.press("Install update");
  await app.waitUntil(() => installs === 1);
  expect(downloads).toBe(2);
});

test("cancel prevents a late download completion from enabling installation", async () => {
  let finish!: () => void;
  const pending = new Promise<void>((resolve) => {
    finish = resolve;
  });
  const app = await start(() => latest, {}, { downloadUpdate: () => pending });
  await app.press("label:Settings");
  await app.press("label:/^Version & updates, v.+ · Update available · v99.0.0$/");
  await app.press("Download update");
  await app.waitFor("text:Cancel download");
  await app.press("Cancel download");
  finish();
  await app.waitFor("text:Download update");
  expect(app.shows("text:Install update")).toBe(false);
});
