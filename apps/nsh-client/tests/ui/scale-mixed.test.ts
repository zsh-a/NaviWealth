import { expect, open, test } from "nsh/test";
import type { App, Dialog, HostMessage, HostOptions, OpenOptions } from "nsh/test";
import type {
  MeasurementAlgorithmId as AlgorithmId,
  MeasurementPreview as Preview,
} from "naviwealth-sdk/measurements";

// Independently attributed captures from Mzdyl/ant-afu-welland-scale's
// test_protocol_and_bodycomp.py. They exercise the signed extension packet decoder and host estimators.
const STABLE = "rCmAaOLCAgAFQAAAAAAAAAAp1RE=";
const IMPEDANCE = "rCkCAAIFAdgBgGjiwgAAAAAp1g4=";
const PROFILE = { height_cm: 170, age_years: 23, sex: "male" as const };
const DEVICE = {
  address: "12:34:56:78:9A:BC",
  name: "AFU-WL-TZ-A1",
  rssi: -48,
  // Company ID 0x27AC is encoded separately by Android. The six device
  // bytes and observed protocol revision 2 follow it in the advertisement.
  manufacturerData: { "10156": "AQIDBAUGAg==" },
  serviceUuids: [],
  serviceData: {},
};
const handlers = {
  "ble.bind": { bound: true },
  "ble.status": { available: true, enabled: true },
  "ble.scan.start": { started: true },
  "ble.scan.stop": { stopped: true },
  "ble.connect": { connected: true },
  "ble.disconnect": { disconnected: true },
  "ble.write": { written: true },
};
function calls(app: App, name: string): HostMessage[] {
  return app.host.calls().filter((call) => call.name === name);
}
function data(call: HostMessage): Record<string, unknown> {
  return call.data as Record<string, unknown>;
}
function decodeBase64(value: string): number[] {
  const alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  let bits = 0,
    held = 0;
  const bytes: number[] = [];
  for (const char of value) {
    if (char === "=") break;
    const number = alphabet.indexOf(char);
    if (number < 0) throw new Error("Invalid base64 command");
    held = (held << 6) | number;
    bits += 6;
    if (bits >= 8) {
      bits -= 8;
      bytes.push((held >> bits) & 255);
    }
  }
  return bytes;
}
// NW_PREVIEW=afu-wl-scale installs the actual signed Store module before navigation.
async function openScalePage(app: App) {
  await app.waitFor("id:extension-action-scale");
  await reveal(app, "id:extension-action-scale", 500);
  await app.press("id:extension-action-scale");
  await app.waitFor("id:scale-panel");
}
function hardwareCalls(app: App) {
  return app.host.calls().filter((call) => call.name !== "ble.bind");
}
function acceptMeasurement(dialog: Dialog) {
  if (dialog.title !== "Confirm measurement") return null;
  return dialog.buttons.includes("Replace measurement")
    ? "Replace measurement"
    : "Save measurement";
}
async function start(
  profile = true,
  withHost = true,
  status: { available: boolean; enabled: boolean; permissionGranted?: boolean } = {
    available: true,
    enabled: true,
  },
  overrides: NonNullable<HostOptions["handlers"]> = {},
  manualClock = false,
  preferences: Record<string, string> = {},
  openScale = true,
  modules: OpenOptions["modules"] = undefined,
): Promise<App> {
  const app = await open("../..", {
    clock: manualClock ? {} : undefined,
    locale: "en-US",
    platform: "android",
    reducedMotion: true,
    width: 390,
    height: 844,
    storage: {
      "fixture.settings": JSON.stringify(
        profile ? { height_cm: 170, birth_date: "2003-01-01", sex: "male" } : {},
      ),
      ...preferences,
    },
    network: {},
    modules,
    host: {
      params: { testMode: true },
      handlers: withHost
        ? { ...handlers, "ble.status": status, ...overrides }
        : { "ble.bind": { bound: true }, "ble.status": { available: false, enabled: false } },
    },
  });
  app.onDialog(acceptMeasurement);
  // The navigation shell mounts before the Today provider has linked.
  await app.waitFor("label:Settings");
  if (!openScale) return app;
  await openScalePage(app);
  return app;
}
async function connect(app: App, waitForAcknowledgement = true): Promise<string> {
  if (
    app.shows("Connecting to the scale…") ||
    app.shows("Connected. Step onto the scale and stand still.")
  ) {
    await app.waitFor("Connected. Step onto the scale and stand still.");
    const connected = calls(app, "ble.connect").at(-1);
    if (!connected) throw new Error("Expected the foreground auto-connection");
    return data(connected).sessionId as string;
  }
  const previousScans = calls(app, "ble.scan.start").length;
  const previousWrites = calls(app, "ble.write").length;
  const previousConnections = calls(app, "ble.connect").length;
  const direct = app.shows("Connect saved scale");
  let target = "Connect saved scale";
  if (!direct) {
    await app.press("Find scale");
    await app.waitUntil(() => calls(app, "ble.scan.start").length === previousScans + 1);
    const scanId = data(calls(app, "ble.scan.start")[previousScans]).sessionId;
    await app.host.send("ble.device", { ...DEVICE, sessionId: scanId });
    target = "label:Connect AFU-WL-TZ-A1";
  }
  const pressed = app.press(target);
  // The test server awaits a function handler while serving this press.
  // Pending-write tests deliberately keep that host reply unresolved.
  if (waitForAcknowledgement) await pressed;
  else void pressed.catch(() => {});
  if (waitForAcknowledgement) {
    await app.waitUntil(() => calls(app, "ble.write").length === previousWrites + 2);
  } else {
    await waitForNative(app, () => calls(app, "ble.write").length === previousWrites + 2);
  }
  const connected = data(calls(app, "ble.connect")[previousConnections]);
  expect(connected.address).toBe(DEVICE.address);
  const traceId = connected.diagnosticTraceId as string;
  expect(/^[0-9a-f]{32}$/.test(traceId)).toBe(true);
  expect(traceId === connected.sessionId).toBe(false);
  if (!direct) {
    expect(data(calls(app, "ble.scan.start")[previousScans]).diagnosticTraceId).toBe(traceId);
  }
  expect(calls(app, "ble.scan.start").length).toBe(previousScans + (direct ? 0 : 1));
  const write = data(calls(app, "ble.write")[previousWrites]);
  expect(write.sessionId).toBe(connected.sessionId);
  expect(write.diagnosticTraceId).toBe(traceId);
  const command = decodeBase64(write.dataBase64 as string);
  expect(command.length).toBe(20);
  expect(command[0]).toBe(0xac);
  expect(command[1]).toBe(0x27);
  expect(command[2]).toBe(0x08);
  // The extension uses the local time zone (UTC on CI, UTC+8 locally).
  const offsetQuarters = command[7] > 127 ? command[7] - 256 : command[7];
  expect(offsetQuarters >= -48 && offsetQuarters <= 56).toBe(true);
  expect(command.slice(8, 18)).toEqual([0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
  expect(command[18]).toBe(0xdf);
  expect(command[19]).toBe(command.slice(2, 19).reduce((sum, byte) => (sum + byte) & 255, 0));
  const profile = data(calls(app, "ble.write")[previousWrites + 1]);
  expect(profile.sessionId).toBe(connected.sessionId);
  expect(profile.diagnosticTraceId).toBe(traceId);
  const profileCommand = decodeBase64(profile.dataBase64 as string);
  expect(profileCommand.length).toBe(20);
  expect(profileCommand[6]).toBe(command[7]);
  expect(profileCommand[18]).toBe(0xd0);
  expect(profileCommand[16] & 1).toBe(1);
  expect(profileCommand[19]).toBe(
    profileCommand.slice(2, 19).reduce((sum, byte) => (sum + byte) & 255, 0),
  );
  if (waitForAcknowledgement) {
    await app.waitFor("Connected. Step onto the scale and stand still.");
  }
  return connected.sessionId as string;
}
async function packet(app: App, sessionId: string, dataBase64: string): Promise<void> {
  await app.host.send("ble.notification", {
    sessionId,
    dataBase64,
    serviceUuid: "0000ffb0-0000-1000-8000-00805f9b34fb",
    characteristicUuid: "0000ffb2-0000-1000-8000-00805f9b34fb",
  });
}
async function home(app: App): Promise<void> {
  await app.back();
  await app.waitFor("id:scale-panel", { state: "gone" });

  await app.waitFor("label:Personal Agent");
}

async function confirmHost(app: App, replace = false) {
  await app.waitUntil(() => app.dialogs().at(-1)?.title === "Confirm measurement");
  const dialog = app.dialogs().at(-1)!;
  expect(dialog.buttons).toContain(replace ? "Replace measurement" : "Save measurement");
  expect(dialog.message).toContain(DEVICE.name);
}

async function chooseAlgorithm(app: App, name: string): Promise<void> {
  await app.waitFor("id:scale-algorithms");
  if (!app.shows("id:scale-algorithm-options")) {
    await app.press("id:scale-algorithms >> label:Choose estimation algorithm");
  }
  await app.press(`label:Choose estimation algorithm: ${name}`);
  await app.waitFor("Updating estimate…", { state: "gone" });
  await app.waitFor(`id:scale-algorithms >> text:${name}`);
}

// Brings content up by scrolling when the page still overflows. The Body
// profile page fits the test viewport in the Instrument layout, so it can
// have nothing to scroll; the harness' scroll fails hard in that case.
async function reveal(app: App, selector: string, distance: number) {
  if (!app.layout(selector)?.clipped) return;
  try {
    await app.scroll(selector, distance);
  } catch (error) {
    if (!String(error).includes("cannot scroll by")) {
      throw error;
    }
  }
}

function deferred<T>() {
  let resolve: (value: T) => void = () => {
    throw new Error("Deferred response is not initialized");
  };
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}

// These boundary tests hold native responses to reproduce interleavings that
// synchronous Rust operations normally hide. The existing integration cases
// below still exercise the real decoder, estimators and confirmed writes.
function raceBridge() {
  let current: Preview | null = null;
  const feeds: ReturnType<typeof deferred<Preview | null>>[] = [];
  const measurementId = "race-measurement";
  const pending: ReturnType<typeof deferred<Preview | null>>[] = [];
  const estimate = deferred<Preview>();
  const confirmed: string[] = [];
  let estimating = false;
  function draft(
    sessionId: string,
    token: string,
    id: AlgorithmId = "segal",
    grams = 58050,
  ): Preview {
    return {
      source: { extension: "afu-wl-scale", version: "1.0.0" },
      session_id: sessionId,
      token,
      day: "2026-11-19",
      measured_at_ms: 1795046400000,
      device: { id: DEVICE.address, name: DEVICE.name },
      existing_kg: null,
      algorithm: {
        id,
        name: { segal: "Segal BIA", wu2015: "Wu 2015", sun2003: "Sun 2003" }[id],
        description: "Controlled response ordering",
        experimental: id !== "segal",
      },
      algorithm_unavailable: false,
      measurement: {
        weight_grams: grams,
        resistance_ohm: null,
        metrics: null,
        profile: PROFILE,
        algorithm_version: {
          segal: "segal_bia_v1",
          wu2015: "wu2015_ffm_v1",
          sun2003: "sun2003_ffm_tbw_v1",
        }[id],
      },
      summary: {
        bmi: null,
        fat_mass_kg: null,
        fat_free_mass_kg: null,
        muscle_mass_kg: null,
        water_mass_kg: null,
      },
    };
  }
  const modules: OpenOptions["modules"] = {
    "naviwealth/native": {
      "Measurements.open": () => "race-lease",
      "Measurements.close": () => null,
      "Measurements.request": (
        _lease: string,
        request: {
          type: string;
          session_id?: string;
          token?: string;
          id?: AlgorithmId;
        },
      ) => {
        switch (request.type) {
          case "algorithms":
            return {
              selected: "segal",
              options: ["segal", "wu2015", "sun2003"].map(
                (id) => draft(measurementId, "", id as AlgorithmId).algorithm,
              ),
            };
          case "profile":
            return PROFILE;
          case "begin":
            return { session_id: measurementId, profile: PROFILE };
          case "publish": {
            expect(request.session_id).toBe(measurementId);
            const response = deferred<Preview | null>();
            feeds.push(response);
            return response.promise;
          }
          case "pending": {
            if (!current) return null;
            const response = deferred<Preview | null>();
            pending.push(response);
            return response.promise;
          }
          case "reestimate": {
            expect(request.session_id).toBe(measurementId);
            expect(current?.token).toBe(request.token);
            current = draft(measurementId, "estimate-token", request.id);
            estimating = true;
            return estimate.promise;
          }
          case "confirm": {
            expect(current?.session_id).toBe(request.session_id);
            expect(current?.token).toBe(request.token);
            if (request.token) confirmed.push(request.token);
            return null;
          }
          case "pause":
          case "cancel":
          case "invalidate":
            return null;
          default:
            throw new Error(`Unexpected measurement operation ${request.type}`);
        }
      },
    },
  };
  return {
    modules,
    measurementId,
    feeds,
    pending,
    estimate,
    confirmed,
    draft,
    current: () => current!,
    estimating: () => estimating,
    publish: (reading: Preview) => {
      current = reading;
    },
  };
}

async function startRace() {
  const bridge = raceBridge();
  const app = await start(true, true, undefined, {}, false, {}, true, bridge.modules);
  const sessionId = await connect(app);
  const delivery = packet(app, sessionId, STABLE);
  await waitForNative(app, () => bridge.feeds.length === 1);
  const original = bridge.draft(bridge.measurementId, "original-token");
  bridge.publish(original);
  bridge.feeds[0].resolve(original);
  await delivery;
  await app.waitFor("Save weight only");
  return { app, bridge, sessionId };
}

async function beginRaceEstimate(app: App, bridge: ReturnType<typeof raceBridge>) {
  await app.press("id:scale-algorithms >> label:Choose estimation algorithm");
  await reveal(app, "label:Choose estimation algorithm: Sun 2003", 300);
  const selection = app.press("label:Choose estimation algorithm: Sun 2003");
  void selection.catch(() => {});
  await waitForNative(app, bridge.estimating);
  expect(app.shows("Save weight only") && app.enabled("Save weight only")).toBe(false);
  return { selection };
}

async function waitForNative(app: App, condition: () => boolean) {
  // Pump the headless transport without awaiting its idle acknowledgement:
  // a pump can itself be serving the native response we deliberately hold.
  // If it finishes before the next request arrives, start another; a single
  // zero-duration pump can leave that later request with no server.
  let pumping = false;
  let failed = false;
  let failure: unknown;
  const deadline = Date.now() + 5000;
  while (!condition()) {
    if (failed) throw failure;
    if (Date.now() > deadline)
      throw new Error(`Native response ordering barrier timed out: ${condition}`);
    if (!pumping) {
      pumping = true;
      void app.wait(0).then(
        () => {
          pumping = false;
        },
        (error: unknown) => {
          failure = error;
          failed = true;
          pumping = false;
        },
      );
    }
    await new Promise<void>((resolve) => setTimeout(resolve, 5));
  }
  if (failed) throw failure;
}

async function dispatchLifecycle(app: App, state: "active" | "background") {
  // A native stand-in keeps the app non-idle. Dispatch the transition now;
  // await its idle acknowledgement only after releasing the held response.
  const transition = app.setLifecycle(state);
  void transition.catch(() => {});
  // Serve the transport for each transition while a native response is held,
  // before dispatching another lifecycle state that could overtake it.
  void app.wait(0).catch(() => {});
  // Let the lifecycle effect run while the controlled native response is held.
  await new Promise<void>((resolve) => setTimeout(resolve, 50));
  return { transition };
}

test("scale mixed: background during an in-flight feed recovers its newer token before saving", async () => {
  const { app, bridge, sessionId } = await startRace();
  const delivery = packet(app, sessionId, IMPEDANCE);
  await waitForNative(app, () => bridge.feeds.length === 2);
  const newer = bridge.draft(bridge.measurementId, "newer-feed-token", "segal", 61000);
  bridge.publish(newer);
  expect(app.shows("Save weight only") && app.enabled("Save weight only")).toBe(false);
  const transitions = [
    await dispatchLifecycle(app, "background"),
    await dispatchLifecycle(app, "active"),
  ];
  bridge.feeds[1].resolve(newer);
  await waitForNative(app, () => bridge.pending.length === 1);
  expect(app.shows("Save weight only") && app.enabled("Save weight only")).toBe(false);
  bridge.pending[0].resolve(newer);
  await delivery;
  await Promise.all(transitions.map((item) => item.transition));
  await app.waitFor("label:Weight 61.00 kg");
  await app.waitUntil(() => app.shows("Save weight only") && app.enabled("Save weight only"));
  await app.press("Save weight only");
  await app.waitFor("Measurement saved");
  expect(bridge.confirmed).toEqual(["newer-feed-token"]);
}, 30000);

test("scale mixed: notifications arriving during an in-flight feed are retained and drained", async () => {
  const { app, bridge, sessionId } = await startRace();
  const first = packet(app, sessionId, "rCmAaO5IAgAFQAAAAAAAAAAp1QM=");
  await waitForNative(app, () => bridge.feeds.length === 2);
  const second = packet(app, sessionId, "rCkCAAIFAdgBgGjuSAAAAAAp1gA=");
  // The host acknowledgement proves the notification reached the app while
  // the first feed is held, rather than racing its delivery with the release.
  await second;
  expect(bridge.feeds.length).toBe(2);
  expect(app.shows("Save weight only") && app.enabled("Save weight only")).toBe(false);
  bridge.feeds[1].resolve(bridge.current());
  await waitForNative(app, () => bridge.feeds.length === 3);
  const newer = bridge.draft(bridge.measurementId, "queued-feed-token", "segal", 61000);
  bridge.publish(newer);
  bridge.feeds[2].resolve(newer);
  await first;
  await second;
  await app.waitFor("label:Weight 61.00 kg");
  await waitForNative(app, () => app.shows("Save weight only") && app.enabled("Save weight only"));
  await app.press("Save weight only");
  await app.waitFor("Measurement saved");
  expect(bridge.confirmed).toEqual(["queued-feed-token"]);
}, 30000);

test("scale mixed: repeatedly invalidated recovery safely clears an unverified preview", async () => {
  const { app, bridge } = await startRace();
  const { selection } = await beginRaceEstimate(app, bridge);
  const transitions = [
    await dispatchLifecycle(app, "background"),
    await dispatchLifecycle(app, "active"),
  ];
  bridge.estimate.resolve(bridge.current());
  for (let request = 0; request < 4; request++) {
    await waitForNative(app, () => bridge.pending.length === request + 1);
    expect(app.shows("Save weight only") && app.enabled("Save weight only")).toBe(false);
    transitions.push(
      await dispatchLifecycle(app, "background"),
      await dispatchLifecycle(app, "active"),
    );
    bridge.pending[request].resolve(bridge.current());
  }
  await selection;
  await Promise.all(transitions.map((item) => item.transition));
  await app.waitFor("id:scale-preview", { state: "gone" });
  expect(app.shows("Save weight only")).toBe(false);
  expect(bridge.confirmed).toEqual([]);
}, 30000);

test("scale mixed: three Rust models recompute one live draft without reconnecting or changing the default", async () => {
  const app = await start();
  const sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  await packet(app, sessionId, IMPEDANCE);
  await app.waitFor("label:Estimated body fat 11.8%");
  await chooseAlgorithm(app, "Wu 2015");
  await app.waitFor("label:Estimated body fat 10.6%");
  await app.press("Choose estimation algorithm");
  expect(app.texts().join(" ")).toContain("Changes this draft only.");
  await chooseAlgorithm(app, "Sun 2003");
  await app.waitFor("label:Estimated body fat 12.0%");
  // New impedance and weight packets must retain the draft's chosen model.
  await packet(app, sessionId, IMPEDANCE);
  await packet(app, sessionId, STABLE);
  await app.waitFor("label:Estimated body fat 12.0%");
  expect(app.shows("id:scale-algorithms >> text:Sun 2003")).toBe(true);
  expect(calls(app, "ble.connect").length).toBe(1);
  expect(calls(app, "ble.write").length).toBe(2);
  expect(calls(app, "ble.disconnect").length).toBe(0);
  if (app.shows("Hide estimation algorithms")) await app.press("Hide estimation algorithms");
  expect(app.shows("id:scale-algorithms >> text:Sun 2003")).toBe(true);
  await reveal(app, "Measurement details", 300);
  await app.press("Measurement details");
  await app.waitFor("text:Sun 2003 · sun2003_table5_male_ffm_tbw");
  await app.waitFor("text:170 cm · 23 years");
  await app.press("Confirm and save");
  await confirmHost(app, false);
  await app.waitFor("Measurement saved");
  await home(app);
  await app.waitFor("text:58.1 kg");
  await app.press("id:extension-action-body");
  // The native overview reads the confirmed Measurement's algorithm version.
  await app.waitFor("text:Sun 2003 · Experimental");
  await app.waitFor("text:12.0%");
}, 30000);

test("scale mixed: pre-connection selection persists when reopening the scale page", async () => {
  const app = await start();
  await app.press("id:scale-algorithms >> label:Choose estimation algorithm");
  expect(app.accessibility("label:Choose estimation algorithm: Segal BIA")?.pressed).toBe("true");
  expect(app.accessibility("label:Choose estimation algorithm: Wu 2015")?.pressed).toBe("false");
  // Activating the selected choice still dismisses the picker without writing a preference.
  await chooseAlgorithm(app, "Segal BIA");
  expect(app.shows("id:scale-algorithm-options")).toBe(false);
  await chooseAlgorithm(app, "Wu 2015");
  expect(app.shows("id:scale-algorithm-options")).toBe(false);
  await app.press("id:scale-algorithms >> label:Choose estimation algorithm");
  expect(app.accessibility("label:Choose estimation algorithm: Segal BIA")?.pressed).toBe("false");
  expect(app.accessibility("label:Choose estimation algorithm: Wu 2015")?.pressed).toBe("true");
  await chooseAlgorithm(app, "Wu 2015");
  expect(app.shows("id:scale-algorithm-options")).toBe(false);
  expect(hardwareCalls(app)).toEqual([]);
  await home(app);
  await openScalePage(app);
  await app.waitFor("id:scale-algorithms >> text:Wu 2015");
  const sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  await packet(app, sessionId, IMPEDANCE);
  await app.waitFor("label:Estimated body fat 10.6%");
  await app.press("Confirm and save");
  await confirmHost(app, false);
  await app.waitFor("Measurement saved");
}, 30000);

test("scale mixed: a remembered scale uses the default from settings or an explicitly pinned draft", async () => {
  const app = await start();
  await connect(app);
  await home(app);

  // A saved device reconnects on entry. Changing the default must not require
  // catching the picker before that happens or starting another BLE session.
  await app.press("label:Settings");
  const settings = "label:AFU-WL 体脂秤";
  await app.waitFor(settings);
  await reveal(app, settings, 550);
  await app.press(settings);
  await app.waitFor("text:Default algorithm");
  await chooseAlgorithm(app, "Wu 2015");
  expect(calls(app, "ble.connect").length).toBe(1);
  await app.back();
  await app.back();
  await openScalePage(app);
  await app.waitFor("Connected. Step onto the scale and stand still.");
  const session = await connect(app);
  await packet(app, session, STABLE);
  await packet(app, session, IMPEDANCE);
  await app.waitFor("label:Estimated body fat 10.6%");
  await chooseAlgorithm(app, "Sun 2003");
  await app.waitFor("text:Default algorithm · Wu 2015");
  await app.press("label:Set as default");
  await app.waitFor("label:Set as default", { state: "gone" });
  await app.waitFor("label:Estimated body fat 12.0%");
  expect(calls(app, "ble.connect").length).toBe(2);
  // A subsequent comparison must not silently overwrite the pinned choice.
  await chooseAlgorithm(app, "Segal BIA");
  await app.waitFor("text:Default algorithm · Sun 2003");
  await app.press("Confirm and save");
  await confirmHost(app);
  await app.waitFor("Measurement saved");
  await home(app);
  await openScalePage(app);
  await app.waitFor("Connected. Step onto the scale and stand still.");
  const next = await connect(app);
  await packet(app, next, STABLE);
  await packet(app, next, IMPEDANCE);
  await app.waitFor("label:Estimated body fat 12.0%");
  await app.waitFor("id:scale-algorithms >> text:Sun 2003");
  expect(app.shows("label:Set as default")).toBe(false);
}, 60000);

test("scale mixed: retained draft keeps its chosen algorithm and frozen profile after body profile change", async () => {
  const app = await start();
  const sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  await packet(app, sessionId, IMPEDANCE);
  await chooseAlgorithm(app, "Wu 2015");
  await home(app);
  await app.press("label:Settings");
  await app.waitFor("text:Body profile & goals");
  await app.press("text:Body profile & goals");
  await app.waitFor("label:Height");
  await app.clear("label:Height");
  await app.type("label:Height", "180");
  expect(app.value("label:Height")).toBe("180");
  await app.press("label:Back");
  await app.press("label:Back");
  await openScalePage(app);
  await app.waitFor("id:scale-algorithms >> text:Wu 2015");
  await app.waitFor("label:Estimated body fat 10.6%");
  await reveal(app, "Measurement details", 300);
  await app.press("Measurement details");
  await app.waitFor("text:170 cm · 23 years");
  expect(calls(app, "ble.connect").length).toBe(1);
  await reveal(app, "Hide measurement details", -2000);
  await chooseAlgorithm(app, "Sun 2003");
  await app.waitFor("label:Estimated body fat 12.0%");
  await app.waitFor("text:170 cm · 23 years");
  expect(calls(app, "ble.write").length).toBe(2);
  await app.press("Confirm and save");
  await confirmHost(app, false);
  await app.waitFor("Measurement saved");
}, 30000);

test("scale mixed: unsupported model is recoverable and never claims missing impedance or completion", async () => {
  const app = await start(true, true, undefined, {}, true, {
    "fixture.settings": JSON.stringify({
      height_cm: 170,
      sex: "male",
      birth_date: "1946-01-01",
      scale_algorithm: "wu2015",
    }),
  });
  const sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  await app.waitFor("Reading body composition…");
  await packet(app, sessionId, IMPEDANCE);
  await app.waitFor("This algorithm cannot estimate this measurement");
  if (!app.clock) throw new Error("Expected a manual clock");
  await app.clock.fastForward(30_000);
  expect(app.shows("Your measurement is ready")).toBe(false);
  expect(app.shows("Reading body composition…")).toBe(false);
  expect(app.shows("Still waiting for body composition")).toBe(false);
  expect(app.shows("id:scale-composition")).toBe(false);
  expect(app.enabled("Save weight only")).toBe(true);
  await chooseAlgorithm(app, "Sun 2003");
  await app.waitFor("Your measurement is ready");
  await app.waitFor("label:Estimated body fat 12.0%");
  await chooseAlgorithm(app, "Wu 2015");
  await app.waitFor("This algorithm cannot estimate this measurement");
  expect(calls(app, "ble.connect").length).toBe(1);
  expect(calls(app, "ble.write").length).toBe(2);
  await app.press("Save weight only");
  await confirmHost(app, false);
  await app.waitFor("Measurement saved");
  await home(app);
  await app.waitFor("text:58.1 kg");
}, 30000);

test("scale mixed: changing the model resets replacement confirmation for the new review token", async () => {
  const app = await start();
  let sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  await packet(app, sessionId, IMPEDANCE);
  await app.press("Confirm and save");
  await confirmHost(app, false);
  await app.waitFor("Measurement saved");
  await home(app);
  await openScalePage(app);
  sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  await packet(app, sessionId, IMPEDANCE);
  await app.press("Confirm and save");
  await app.waitFor("Replace and save");
  await chooseAlgorithm(app, "Sun 2003");
  await app.waitFor("Confirm and save");
  expect(app.shows("Replace and save")).toBe(false);
  await app.press("Confirm and save");
  await app.waitFor("Replace and save");
  await packet(app, sessionId, IMPEDANCE);
  expect(app.shows("Replace and save")).toBe(true);
  await app.press("Replace and save");
  await confirmHost(app, true);
  await app.waitFor("Measurement saved");
}, 30000);

test("scale mixed: signed scale page sends protocol initialization and confirmed measurement updates Today", async () => {
  const app = await start();
  const sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  await app.waitFor("id:scale-actions >> label:Save weight only");
  expect(app.shows("Confirm and save")).toBe(false);
  await packet(app, sessionId, IMPEDANCE);
  await app.waitFor("Confirm and save");
  expect(app.shows("label:Weight 58.05 kg")).toBe(true);
  expect(app.texts().join(" ")).toContain("Estimated body fat");
  expect(app.shows("id:scale-bmi >> text:20.1")).toBe(true);
  expect(app.shows("id:scale-fat >> text:6.85 kg")).toBe(true);
  expect(app.shows("id:scale-muscle >> text:48.59 kg")).toBe(true);
  expect(app.shows("id:scale-water >> text:35.82 kg")).toBe(true);
  expect(app.shows("id:scale-stages")).toBe(false);
  expect(app.shows("id:scale-evidence")).toBe(false);
  await reveal(app, "Measurement details", 300);
  await app.press("Measurement details");
  await app.waitFor("text:Segal BIA");
  await app.waitFor("text:170 cm · 23 years");
  await app.press("Hide measurement details");
  expect(app.shows("id:scale-evidence")).toBe(false);
  await packet(app, sessionId, IMPEDANCE);
  expect(app.count("id:scale-preview")).toBe(1);
  expect(calls(app, "ble.write").length).toBe(2);
  await app.press("id:scale-actions >> label:Confirm and save");
  await confirmHost(app, false);
  await app.waitFor("Measurement saved");
  expect(app.count("id:scale-panel >> label:Close")).toBe(1);
  // Native callbacks queued after confirmation cannot recreate a saved draft.
  await packet(app, sessionId, IMPEDANCE);
  expect(app.shows("id:scale-preview")).toBe(false);
  await home(app);
  await app.waitFor("text:58.1 kg");
  expect(app.texts().join(" ")).toContain("Body fat");
  await app.press("id:extension-action-body");
  await app.waitFor("Scale estimate");
}, 30000);

test("scale mixed: cancelling a reviewed measurement writes no weight and ignores old notifications", async () => {
  const app = await start();
  const sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  await packet(app, sessionId, IMPEDANCE);
  await app.waitFor("Confirm and save");
  await app.press("Discard measurement");
  await app.waitFor("id:scale-panel", { state: "gone" });

  await packet(app, sessionId, IMPEDANCE);
  await app.waitFor("text:No weight logged yet.");
  await app.waitFor("id:extension-action-log-weight");
  expect(calls(app, "ble.disconnect").length).toBe(1);
  // The native weight entry remains usable after TSX cancellation.
  expect(app.shows("id:extension-action-scale")).toBe(true);
  await app.press("id:extension-action-log-weight");
  await app.waitFor("Save weight");
}, 30000);

test("scale mixed: missing body profile opens the dedicated editor before any hardware calls", async () => {
  const app = await start(false);
  await app.waitFor("Open body profile");
  expect(app.shows("Find scale")).toBe(false);
  expect(hardwareCalls(app).length).toBe(0);
  await app.press("Open body profile");
  await app.waitFor("label:Height");
  await app.waitFor("label:Birth date");
  await app.press("label:Back");
  await app.waitFor("Open body profile");
  expect(app.shows("label:Height")).toBe(false);
}, 30000);

test("scale mixed: unavailable hardware host gives a recoverable message without replacing existing Rust UI", async () => {
  const app = await start(true, false);
  await app.press("Find scale");
  await app.waitFor(
    "This environment cannot connect to a Bluetooth scale. Use the Android build with scale support.",
  );
  await home(app);
  await app.waitFor("text:No weight logged yet.");
  await app.waitFor("id:extension-action-log-weight");
}, 30000);

test("scale mixed: a matching device name without verified manufacturer metadata cannot connect or write", async () => {
  const app = await start();
  await app.press("Find scale");
  await app.waitUntil(() => calls(app, "ble.scan.start").length === 1);
  const sessionId = data(calls(app, "ble.scan.start")[0]).sessionId;
  await app.host.send("ble.device", { ...DEVICE, manufacturerData: {}, sessionId });
  expect(app.shows("label:Connect AFU-WL-TZ-A1")).toBe(false);
  expect(calls(app, "ble.connect").length).toBe(0);
  expect(calls(app, "ble.write").length).toBe(0);
  await home(app);
  await app.waitFor("text:No weight logged yet.");
  await app.waitFor("id:extension-action-log-weight");
}, 30000);

test("scale mixed: unrelated service candidates cannot masquerade as AFU-WL scales", async () => {
  const app = await start();
  await app.press("Find scale");
  await app.waitUntil(() => calls(app, "ble.scan.start").length === 1);
  const sessionId = data(calls(app, "ble.scan.start")[0]).sessionId;
  await app.host.send("ble.device", {
    ...DEVICE,
    sessionId,
    name: "Nearby scale",
    manufacturerData: {},
    serviceUuids: ["0000ffb0-0000-1000-8000-00805f9b34fb"],
  });
  expect(app.shows("label:Connect Nearby scale")).toBe(false);
  expect(calls(app, "ble.connect").length).toBe(0);
  expect(calls(app, "ble.write").length).toBe(0);
}, 30000);

test("scale mixed: closing keeps a local draft and reopening does not reconnect", async () => {
  const app = await start();
  const sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  await packet(app, sessionId, IMPEDANCE);
  await app.waitFor("Confirm and save");
  await home(app);
  await app.waitFor("text:No weight logged yet.");
  await app.waitFor("id:extension-action-log-weight");
  await openScalePage(app);
  await app.waitFor("A previous measurement is kept on this device. Review it before saving.");
  expect(calls(app, "ble.connect").length).toBe(1);
  await app.press("Confirm and save");
  await confirmHost(app, false);
  await app.waitFor("Measurement saved");
  await home(app);
  await app.waitFor("text:58.1 kg");
}, 30000);

test("scale mixed: declining the host confirmation keeps the measured draft and writes nothing", async () => {
  const app = await start();
  const sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  await packet(app, sessionId, IMPEDANCE);
  await app.waitFor("Confirm and save");
  app.onDialog((dialog) => (dialog.title === "Confirm measurement" ? "Cancel" : null));
  await app.press("Confirm and save");
  await confirmHost(app);
  await app.waitFor("Confirm and save");
  app.onDialog(acceptMeasurement);
  expect(app.shows("Measurement saved")).toBe(false);
  expect(app.shows("label:Weight 58.05 kg")).toBe(true);
  await home(app);
  await app.waitFor("text:No weight logged yet.");
  await openScalePage(app);
  await app.waitFor("A previous measurement is kept on this device. Review it before saving.");
  await app.press("Confirm and save");
  await confirmHost(app);
  await app.waitFor("Measurement saved");
}, 30000);

test("scale mixed: replacing a same-day measurement requires a second explicit confirmation", async () => {
  const app = await start();
  let sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  await packet(app, sessionId, IMPEDANCE);
  await app.press("Confirm and save");
  await confirmHost(app, false);
  await app.waitFor("Measurement saved");
  await home(app);
  await app.waitFor("text:58.1 kg");
  await openScalePage(app);
  await app.waitFor("Connected. Step onto the scale and stand still.");
  sessionId = await connect(app);
  // Same captured wire shape, original grams changed to 61000, checksum renewed.
  await packet(app, sessionId, "rCmAaO5IAgAFQAAAAAAAAAAp1QM=");
  await packet(app, sessionId, "rCkCAAIFAdgBgGjuSAAAAAAp1gA=");
  await app.waitFor("label:Weight 61.00 kg");
  await app.press("Confirm and save");
  await app.waitFor("Replace and save");
  expect(app.texts().join(" ")).toContain("58.1 kg");
  expect(app.shows("Measurement saved")).toBe(false);
  // The same reviewed token must keep the user's armed replacement choice.
  await packet(app, sessionId, "rCkCAAIFAdgBgGjuSAAAAAAp1gA=");
  expect(app.shows("Replace and save")).toBe(true);
  expect(app.shows("Confirm and save")).toBe(false);
  await app.press("Replace and save");
  await confirmHost(app, true);
  await app.waitFor("Measurement saved");
  await home(app);
  await app.waitFor("text:61.0 kg");
}, 30000);

test("scale mixed: first-use Android permission gate reaches native scan authorization", async () => {
  const app = await start(true, true, {
    available: true,
    enabled: false,
    permissionGranted: false,
  });
  await app.press("Find scale");
  await app.waitUntil(() => calls(app, "ble.scan.start").length === 1);
  expect(calls(app, "ble.status").length).toBe(1);
  expect(app.texts().join(" ")).toContain("Looking for your scale");
  expect(app.shows("Try again")).toBe(false);
  await home(app);
  expect(calls(app, "ble.disconnect").length).toBe(1);
  await app.waitFor("text:No weight logged yet.");
  await app.waitFor("id:extension-action-log-weight");
}, 30000);

test("scale mixed: dynamic weight invalidates the old preview until a new stable reading", async () => {
  const app = await start();
  const sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  await packet(app, sessionId, IMPEDANCE);
  await app.waitFor("Confirm and save");
  // Clear only the stable flag in the captured weight; its low-five-bit
  // checksum is unchanged because bit 7 contributes zero modulo 32.
  await packet(app, sessionId, "rCkAaOLCAgAFQAAAAAAAAAAp1RE=");
  await app.waitFor("id:scale-preview", { state: "gone" });
  expect(app.shows("Confirm and save")).toBe(false);
  expect(app.shows("Save weight only")).toBe(false);
  await packet(app, sessionId, STABLE);
  await app.waitFor("Save weight only");
  expect(app.shows("Confirm and save")).toBe(false);
  await packet(app, sessionId, IMPEDANCE);
  await app.waitFor("Confirm and save");
  await app.press("Discard measurement");
  await app.waitFor("id:scale-panel", { state: "gone" });

  await app.waitFor("text:No weight logged yet.");
  await app.waitFor("id:extension-action-log-weight");
}, 30000);

test("scale mixed: stable weight invites the owner to stay on for composition", async () => {
  const app = await start(true, true, undefined, {}, true);
  const sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  await app.waitFor("Weight is stable. Stay on the scale a little longer.");
  expect(app.shows("Body composition is unfinished")).toBe(false);
  expect(app.shows("Save weight only")).toBe(true);
  if (!app.clock) throw new Error("Expected a manual clock");
  await app.clock.fastForward(8_000);
  await packet(app, sessionId, IMPEDANCE);
  await app.waitFor("Confirm and save");
  await app.clock.fastForward(15_000);
  expect(app.shows("Confirm and save")).toBe(true);
  expect(app.shows("Reading body composition…")).toBe(false);
}, 30000);

test("scale mixed: moving readings update live without offering to save", async () => {
  const app = await start();
  const sessionId = await connect(app);
  await packet(app, sessionId, "rCkAaOLCAgAFQAAAAAAAAAAp1RE=");
  await app.waitFor("label:Live weight 58.05 kg");
  expect(app.shows("id:scale-preview")).toBe(false);
  expect(app.shows("Save weight only")).toBe(false);
  await packet(app, sessionId, STABLE);
  await app.waitFor("label:Weight 58.05 kg");
  expect(app.shows("id:scale-live-reading")).toBe(false);
  await packet(app, sessionId, IMPEDANCE);
  await reveal(app, "Measurement details", 300);
  await app.press("Measurement details");
  await app.waitFor("Estimated fat-free mass");
  expect(app.texts().join(" ")).toContain("51.20 kg");
  expect(app.texts().join(" ")).toContain("Segal BIA");
}, 30000);

test("scale mixed: a slow composition reading stays unfinished without restarting for duplicates", async () => {
  const app = await start(true, true, undefined, {}, true);
  const sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  if (!app.clock) throw new Error("Expected a manual clock");
  await app.clock.fastForward(14_999);
  await packet(app, sessionId, STABLE);
  expect(app.shows("Reading body composition…")).toBe(true);
  await app.clock.fastForward(1);
  await app.waitFor("Still waiting for body composition");
  expect(app.shows("Reading body composition…")).toBe(false);
  expect(app.shows("Your measurement is ready")).toBe(false);
  expect(calls(app, "ble.disconnect").length).toBe(0);
  await app.press("Save weight only");
  await confirmHost(app, false);
  await app.waitFor("Measurement saved");
}, 30000);

test("scale mixed: late composition completes and zero impedance cannot erase its save token", async () => {
  const app = await start(true, true, undefined, {}, true);
  const sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  if (!app.clock) throw new Error("Expected a manual clock");
  await app.clock.fastForward(20_000);
  await app.waitFor("Still waiting for body composition");
  await packet(app, sessionId, IMPEDANCE);
  await app.waitFor("Your measurement is ready");
  await packet(app, sessionId, "rCkCAAAAAAABgGjiwgAAAAAp1g4=");
  expect(app.shows("Confirm and save")).toBe(true);
  expect(app.texts().join(" ")).toContain("Estimated body fat");
  await app.press("Confirm and save");
  await confirmHost(app, false);
  await app.waitFor("Measurement saved");
}, 30000);

test("scale mixed: an unfinished draft offers a fresh session and rejects old notifications", async () => {
  const app = await start(true, true, undefined, {}, true);
  const sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  await app.waitFor("Reading body composition…");
  await home(app);
  await openScalePage(app);
  await app.waitFor("Body composition is unfinished");
  expect(app.shows("Your measurement is ready")).toBe(false);
  expect(calls(app, "ble.connect").length).toBe(1);
  await app.press("Measure again");
  await app.waitFor("Connected. Step onto the scale and stand still.");
  const nextId = await connect(app);
  expect(nextId).not.toBe(sessionId);
  expect(calls(app, "ble.scan.start").length).toBe(1);
  await packet(app, sessionId, IMPEDANCE);
  expect(app.shows("id:scale-preview")).toBe(false);
  await packet(app, nextId, STABLE);
  await packet(app, nextId, IMPEDANCE);
  await app.waitFor("Confirm and save");
}, 30000);

test("scale mixed: disconnection with only weight is unfinished and still permits weight-only saving", async () => {
  const app = await start();
  const sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  await app.waitFor("Reading body composition…");
  await app.host.send("ble.connection", { sessionId, state: "disconnected" });
  await app.waitFor("Body composition is unfinished");
  expect(app.shows("Your measurement is ready")).toBe(false);
  expect(app.shows("Reading body composition…")).toBe(false);
  await app.press("Save weight only");
  await confirmHost(app, false);
  await app.waitFor("Measurement saved");
}, 30000);

test("scale mixed: background disconnect keeps a completed review and ignores late callbacks", async () => {
  const app = await start();
  const sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  await packet(app, sessionId, IMPEDANCE);
  await app.waitFor("Confirm and save");
  await app.setLifecycle("background");
  await app.waitUntil(() => calls(app, "ble.disconnect").length === 1);
  // A late in-flight unstable reading belongs to the retired hardware session.
  await packet(app, sessionId, "rCkAaOLCAgAFQAAAAAAAAAAp1RE=");
  await app.host.send("ble.connection", { sessionId, state: "disconnected" });
  await app.setLifecycle("active");
  await app.waitFor("Confirm and save");
  expect(app.shows("label:Weight 58.05 kg")).toBe(true);
  expect(calls(app, "ble.connect").length).toBe(1);
  await app.press("Confirm and save");
  await confirmHost(app, false);
  await app.waitFor("Measurement saved");
  await home(app);
  await app.waitFor("text:58.1 kg");
}, 30000);

test("scale mixed: transient inactive permission UI does not cancel scanning", async () => {
  const app = await start(true, true, {
    available: true,
    enabled: false,
    permissionGranted: false,
  });
  await app.press("Find scale");
  await app.waitUntil(() => calls(app, "ble.scan.start").length === 1);
  const scanId = data(calls(app, "ble.scan.start")[0]).sessionId;
  // Android's permission dialog temporarily makes the app inactive, not background.
  await app.setLifecycle("inactive");
  expect(calls(app, "ble.disconnect").length).toBe(0);
  await app.setLifecycle("active");
  await app.host.send("ble.device", { ...DEVICE, sessionId: scanId });
  await app.waitFor("label:Connect AFU-WL-TZ-A1");
  expect(calls(app, "ble.scan.start").length).toBe(1);
  await home(app);
  expect(calls(app, "ble.disconnect").length).toBe(1);
}, 30000);

test("scale mixed: oversized malformed evidence removes the retained Rust preview", async () => {
  const app = await start();
  const sessionId = await connect(app);
  await packet(app, sessionId, STABLE);
  await packet(app, sessionId, IMPEDANCE);
  await app.waitFor("Confirm and save");
  await packet(app, sessionId, "A".repeat(260));
  await app.waitFor("Connect saved scale");
  expect(app.shows("id:scale-preview")).toBe(false);
  expect(app.shows("Confirm and save")).toBe(false);
  await home(app);
  await app.waitFor("text:No weight logged yet.");
  await app.waitFor("id:extension-action-log-weight");
  await openScalePage(app);
  await app.waitFor("Connected. Step onto the scale and stand still.");
  expect(app.shows("id:scale-preview")).toBe(false);
  expect(app.shows("Confirm and save")).toBe(false);
  expect(app.shows("A previous measurement is kept on this device. Review it before saving.")).toBe(
    false,
  );
}, 30000);

test("scale mixed: notifications during profile initialization are replayed only after both writes succeed", async () => {
  let initializationWrites = 0;
  let acknowledge: (value: unknown) => void = () => {
    throw new Error("Write has not started");
  };
  const app = await start(
    true,
    true,
    { available: true, enabled: true },
    {
      "ble.write": () =>
        ++initializationWrites === 1
          ? { written: true }
          : new Promise<unknown>((resolve) => {
              acknowledge = resolve;
            }),
    },
    true,
  );
  const sessionId = await connect(app, false);
  await packet(app, sessionId, STABLE);
  await packet(app, sessionId, IMPEDANCE);
  expect(app.shows("id:scale-preview")).toBe(false);
  expect(app.shows("Confirm and save")).toBe(false);
  expect(app.shows("Save weight only")).toBe(false);
  acknowledge({ written: true });
  await app.waitFor("Confirm and save");
  await app.press("Discard measurement");
  await app.waitFor("id:scale-panel", { state: "gone" });

  await app.waitFor("text:No weight logged yet.");
  await app.waitFor("id:extension-action-log-weight");
}, 30000);

test("scale mixed: rejected profile after clock sync discards buffered readings and does not remember the scale", async () => {
  let initializationWrites = 0;
  let acknowledge: (value: unknown) => void = () => {
    throw new Error("Write has not started");
  };
  const app = await start(
    true,
    true,
    { available: true, enabled: true },
    {
      "ble.write": () =>
        ++initializationWrites === 1
          ? { written: true }
          : new Promise<unknown>((resolve) => {
              acknowledge = resolve;
            }),
    },
    true,
  );
  const sessionId = await connect(app, false);
  await packet(app, sessionId, STABLE);
  await packet(app, sessionId, IMPEDANCE);
  acknowledge({ written: false });
  await app.waitFor("Try again");
  // Late notifications after initialization failure cannot revive the draft.
  await packet(app, sessionId, STABLE);
  await packet(app, sessionId, IMPEDANCE);
  expect(app.shows("Confirm and save")).toBe(false);
  expect(app.shows("id:scale-preview")).toBe(false);
  await home(app);
  await app.waitFor("text:No weight logged yet.");
  await app.waitFor("id:extension-action-log-weight");
  await openScalePage(app);
  await app.waitFor("Find scale");
  expect(app.shows("id:scale-preview")).toBe(false);
  expect(app.shows("Confirm and save")).toBe(false);
}, 30000);

test("scale mixed: failed clock synchronization never sends the profile or remembers the scale", async () => {
  const app = await start(
    true,
    true,
    { available: true, enabled: true },
    {
      "ble.write": { written: false },
    },
  );
  await app.press("Find scale");
  await app.waitUntil(() => calls(app, "ble.scan.start").length === 1);
  const scanId = data(calls(app, "ble.scan.start")[0]).sessionId;
  await app.host.send("ble.device", { ...DEVICE, sessionId: scanId });
  await app.press("label:Connect AFU-WL-TZ-A1");
  await app.waitFor("Try again");
  expect(calls(app, "ble.write").length).toBe(1);
  expect(app.shows("Confirm and save")).toBe(false);
}, 30000);

test("scale mixed: reopening remembers a successfully initialized scale without scanning", async () => {
  const app = await start();
  const previousSession = await connect(app);
  await home(app);
  await openScalePage(app);
  await app.waitFor("Connected. Step onto the scale and stand still.");
  expect(calls(app, "ble.connect").length).toBe(2);
  expect(await connect(app)).not.toBe(previousSession);
  expect(calls(app, "ble.scan.start").length).toBe(1);
}, 30000);

test("scale mixed: no notification times out and permits direct retry without rescanning", async () => {
  const app = await start(true, true, { available: true, enabled: true }, {}, true);
  const sessionId = await connect(app);
  const clock = app.clock;
  if (!clock) throw new Error("Expected a manual clock");

  await clock.fastForward(30_000);
  await app.waitFor(
    "Connected, but the scale sent no readings. Wake it and reconnect, then step on when prompted.",
  );
  await packet(app, sessionId, STABLE);
  expect(app.shows("id:scale-preview")).toBe(false);
  expect(calls(app, "ble.disconnect").map((call) => data(call).sessionId)).toEqual([sessionId]);

  expect(await connect(app)).not.toBe(sessionId);
  expect(calls(app, "ble.scan.start").length).toBe(1);
}, 30000);

test("scale mixed: a failed saved-scale connection offers a fresh scan", async () => {
  let attempts = 0;
  const app = await start(
    true,
    true,
    { available: true, enabled: true },
    {
      "ble.connect": () => ({ connected: ++attempts === 1 }),
    },
    true,
  );
  const sessionId = await connect(app);
  await packet(app, sessionId, "rCkAaOLCAgAFQAAAAAAAAAAp1RE=");
  const clock = app.clock;
  if (!clock) throw new Error("Expected a manual clock");
  await clock.fastForward(30_000);
  await app.waitFor(
    "No stable weight arrived. Step off, reconnect and wait for the prompt before stepping on again.",
  );
  await app.press("Connect saved scale");
  await app.waitFor(
    "Could not finish the measurement. Check Bluetooth, precise-location and nearby-device permissions, then wake the scale and retry.",
  );
  expect(calls(app, "ble.scan.start").length).toBe(1);
  await app.press("Find another scale");
  await app.waitUntil(() => calls(app, "ble.scan.start").length === 2);
}, 30000);
