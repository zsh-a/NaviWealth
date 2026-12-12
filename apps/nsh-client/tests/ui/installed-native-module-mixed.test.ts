import { expect, open, test } from "nsh/test";
import fixture from "../fixtures/native-page.json";
import update from "../fixtures/native-page-update.json";
import type { App } from "nsh/test";

function pickSigned(app: App, fixture: { package: string; root: string }, name: string) {
  app.onPick((request) =>
    request.filters.some((filter) => filter.extensions.includes("pub"))
      ? [{ name: "publisher.pub", data: new TextEncoder().encode(fixture.root) }]
      : [
          {
            name,
            type: "application/octet-stream",
            data: Uint8Array.from(atob(fixture.package), (char) => char.charCodeAt(0)),
          },
        ],
  );
}

// The fixture is compiled separately with nsh build --split and enters
// through the actual package picker/owner review. No module API is replaced.
test("installed native TSX module loads in NSH and retains local component state", async () => {
  const app = await open("../..", {
    locale: "en-US",
    platform: "android",
    reducedMotion: true,
    clock: { time: Date.parse("2026-12-05T12:30:00Z") },
    network: {},
    host: { params: { testMode: true } },
  });
  pickSigned(app, fixture, "native-page.nshpkg");
  await app.waitFor("id:native-today-overview");
  await app.press("label:Settings");
  await app.waitFor("text:Personal Agent");
  await app.scroll("text:Personal Agent", 500);
  await app.press("text:Extensions");
  await app.press("Import from file");
  await app.waitFor("text:Review extension");
  expect(app.shows("id:installed-native-page")).toBe(false);
  await app.waitFor("text:/^Read Today overview/");
  await app.press("text:/^Read Today overview/");
  await app.press("Install and enable");
  await app.waitFor("id:extension-native-page-fixture");
  await app.press("text:Native page fixture");
  await app.waitFor("text:Open extension page");
  await app.press("Open extension page");
  await app.waitFor("id:installed-native-page");
  await app.press("Increment native state");
  await app.waitFor("text:Count: 1");
  await app.press("Read native day");
  await app.waitFor("text:Day: 2026-12-05");
  await app.press("Open native detail");
  await app.waitFor("id:installed-native-detail");
  await app.press("Increment native state");
  await app.waitFor("id:installed-native-detail >> text:Count: 1");
  await app.back();
  await app.waitFor("id:installed-native-page >> text:Count: 1");
  await app.back();
  await app.press("Use as main page · Today");
  await app.back();
  await app.back();
  await app.back();
  await app.waitFor("id:installed-native-page");
  await app.press("Increment native state");
  await app.waitFor("text:Count: 1");
  await app.press("label:Assets");
  await app.waitFor("id:native-assets-overview");
  await app.press("label:Today");
  await app.waitFor("id:installed-native-page >> text:Count: 1");

  // A different approved revision must load a new namespace, retain the
  // provider selection and use the previous grant, not stale local state.
  pickSigned(app, update, "native-page-update.nshpkg");
  await app.press("label:Settings");
  await app.waitFor("text:Personal Agent");
  await app.scroll("text:Personal Agent", 500);
  await app.press("text:Extensions");
  await app.press("Import from file");
  await app.waitFor("Apply update");
  await app.press("Apply update");
  await app.waitFor("id:extension-native-page-fixture >> text:v1.1.0");
  await app.waitFor("id:extension-native-page-fixture >> text:Running");
  await app.back();
  await app.back();
  await app.waitFor("text:Updated native page");
  await app.waitFor("id:installed-native-page >> text:Count: 0");
  await app.press("Read native day");
  await app.waitFor("text:Day: 2026-12-05");
}, 120000);
