import { expect, open, test } from "nsh/test";

const latest = {
  version: "99.0.0",
  notes: "A newer release, with notes worth reading.",
  url: "https://github.com/zsh-a/NaviWealth/releases/tag/nsh-v99.0.0",
  canInstall: false,
};

async function start(check: () => typeof latest | null, storage: Record<string, string> = {}) {
  const app = await open("../..", {
    locale: "en-US",
    platform: "android",
    reducedMotion: true,
    width: 390,
    height: 2400,
    storage,
    network: {},
    host: { params: { testMode: true }, handlers: {} },
    modules: { "nsh/updater": { shellInfo: { version: "1.0.0" }, checkForUpdate: check } },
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
  await app.waitFor("text:Open the release page");
  expect(requests).toBe(1);

  const kept = app.storage()["updates.v3"];
  expect(JSON.parse(kept).release.url).toBe(latest.url);
  answer = { ...latest, url: "https://github.com/zsh-a/NaviWealth/releases/tag/asset-catalog" };
  await app.press("Check for updates");
  await app.waitFor("text:The check failed. Showing the last answer.");
  expect(app.storage()["updates.v3"]).toBe(kept);

  answer = new Error("temporarily unavailable");
  await app.press("Check for updates");
  await app.waitFor("text:The check failed. Showing the last answer.");
  await app.waitFor("text:Open the release page");
  expect(app.storage()["updates.v3"]).toBe(kept);
  expect(requests).toBe(3);

  app.dispose();
  const reopened = await start(check, { "updates.v3": kept });
  await reopened.press("label:Settings");
  await reopened.press("label:/^Version & updates, v.+ · Update available · v99.0.0$/");
  await reopened.waitFor("text:Open the release page");
  expect(requests).toBe(3);

  answer = null;
  await reopened.press("Check for updates");
  await reopened.waitFor("text:/^Up to date · v/");
  await reopened.waitFor("text:Open the release page", { state: "gone" });
  expect(requests).toBe(4);
});

test("a recent cache from the previous app survives the updater migration", async () => {
  const oldCache = JSON.stringify({
    checked_at_ms: Date.now(),
    manifest: JSON.stringify({
      id: "com.naviwealth.app",
      version: latest.version,
      notes: latest.notes,
      platforms: { android: { url: latest.url } },
    }),
  });
  let requests = 0;
  const app = await start(
    () => {
      requests++;
      return null;
    },
    { "updates.v2": oldCache },
  );
  await app.press("label:Settings");
  await app.waitFor("label:/^Version & updates, v.+ · Update available · v99.0.0$/");
  await app.press("label:/^Version & updates, v.+ · Update available · v99.0.0$/");
  await app.waitFor("text:Open the release page");
  expect(requests).toBe(0);
});
