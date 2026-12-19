import { type BleSession, bleStatus, createBleSession } from "naviwealth-sdk/ble";
import {
  type MeasurementAlgorithmId,
  measurementClient,
  type MeasurementPreview as Preview,
} from "naviwealth-sdk/measurements";
import type { NativePageProps } from "naviwealth-sdk/runtime";
import { outcomeHaptic, selectionHaptic } from "naviwealth-sdk/ui";
import type { Signal } from "nsh";
import { cleanup, effect, lifecycle, signal, untracked } from "nsh";
import type { ScaleCopy } from "./copy";
import {
  base64,
  identify,
  initialization,
  type Reading as LiveReading,
  Protocol,
} from "./protocol";
import { rememberedDevice, type DeviceIdentity as ScaleIdentity } from "./remembered";

type Device = Parameters<Parameters<BleSession["onDevice"]>[0]>[0];
type AlgorithmPreferences = Awaited<ReturnType<ReturnType<typeof measurementClient>["algorithms"]>>;
type AlgorithmOption = Preview["algorithm"];

const SCAN_TIMEOUT_MS = 12_000;
const MEASUREMENT_TIMEOUT_MS = 30_000;
const COMPOSITION_NOTICE_MS = 15_000;
const MAX_DEVICES = 16;
const MAX_PENDING_NOTIFICATIONS = 64;
const MAX_RECOVERY_ATTEMPTS = 4;

export function createScaleSession(
  props: NativePageProps,
  labels: ScaleCopy,
  close: () => void,
  busy: Signal<boolean>,
) {
  const scaleNative = measurementClient(
    props.extension,
    () => props.scope,
    () => props.active !== false && lifecycle() !== "background",
  );
  const memory = rememberedDevice(props);
  let ble: BleSession | undefined;
  let stops: (() => void)[] = [];
  let protocol = new Protocol();
  const state = signal<
    "idle" | "scanning" | "connecting" | "measuring" | "review" | "failed" | "saved"
  >("idle");
  const devices = signal<Device[]>([]);
  const remembered = signal<ScaleIdentity | null>(null);
  const finding = signal(false);
  const processing = signal(false);
  const recalculating = signal(false);
  const preferences = signal<AlgorithmPreferences | null>(null);
  const algorithms = () => preferences()?.options ?? [];
  const preferredAlgorithm = () => {
    const config = preferences();
    return config?.options.find((option) => option.id === config.selected);
  };
  const activeAlgorithm = signal<AlgorithmOption | null>(null);
  const compositionPhase = signal<
    "none" | "waiting" | "delayed" | "incomplete" | "complete" | "unavailable"
  >("none");
  const preview = signal<Preview | null>(null);
  const liveReading = signal<LiveReading | null>(null);
  const message = signal("");
  const replacement = signal(false);
  const profileReady = signal(false);
  const profileLoaded = signal(false);
  let liveId = "";
  let scanId = "";
  let generation = 0;
  let scanTimer: ReturnType<typeof setTimeout> | undefined;
  let disposed = false;
  let initialized = false;
  let notifications: (string | null)[] | undefined;
  let receivedNotification = false;
  let lastDevice: Device | undefined;
  let measurementTimer: ReturnType<typeof setTimeout> | undefined;
  let compositionTimer: ReturnType<typeof setTimeout> | undefined;
  function clearCompositionTimeout() {
    clearTimeout(compositionTimer);
    compositionTimer = undefined;
  }
  const isCurrent = (attempt: number) => !disposed && attempt === generation;
  function clearMeasurementTimeout() {
    clearTimeout(measurementTimer);
    measurementTimer = undefined;
  }
  function awaitReading() {
    if (measurementTimer !== undefined) {
      return;
    }
    const attempt = generation;
    measurementTimer = setTimeout(() => {
      if (!isCurrent(attempt) || preview()) {
        return;
      }
      const detail = receivedNotification ? labels.measurementTimeout : labels.noSignal;
      halt();
      fail(detail);
    }, MEASUREMENT_TIMEOUT_MS);
  }
  const halt = (keepLease = false) => {
    generation++;
    initialized = false;
    notifications = undefined;
    // The drain owns processing/busy until an in-flight feed has settled and
    // its authoritative draft has been recovered. Pausing BLE cannot unlock it.
    receivedNotification = false;
    liveReading.set(null);
    clearTimeout(scanTimer);
    scanTimer = undefined;
    clearMeasurementTimeout();
    clearCompositionTimeout();
    const reviewed = preview();
    compositionPhase.set(reviewed ? finishedPhase(reviewed) : "none");
    scanId = "";
    const live = liveId;
    liveId = "";
    const paused = live ? scaleNative.pause(live).catch(() => {}) : undefined;
    let closed: Promise<void> | undefined;
    if (!keepLease && ble) {
      const lease = ble;
      ble = undefined;
      for (const stop of stops) {
        stop();
      }
      stops = [];
      closed = lease.close().catch(() => {});
    }
    return Promise.all([paused, closed]);
  };
  const leave = () => {
    if (busy()) {
      return;
    }
    halt();
    close();
  };
  const cancel = async (closeAfter = true) => {
    if (busy()) {
      return false;
    }
    busy.set(true);
    const id = liveId || preview()?.session_id;
    halt();
    try {
      if (id) {
        await scaleNative.cancel(id);
      }
      if (!disposed) {
        if (closeAfter) {
          close();
        } else {
          preview.set(null);
          replacement.set(false);
          state.set("idle");
        }
      }
      return true;
    } catch {
      if (!disposed) {
        message.set(labels.saveFailed);
        state.set(preview() ? "review" : "failed");
      }
      return false;
    } finally {
      if (!disposed) {
        busy.set(false);
      }
    }
  };
  const invalidate = (detail: string) => {
    const id = liveId || preview()?.session_id;
    // Invalidate before pausing. Rust quarantines the draft even if deletion fails.
    if (id) {
      void scaleNative.invalidate(id).catch(() => {});
    }
    preview.set(null);
    replacement.set(false);
    halt();
    fail(detail);
  };
  function fail(detail: string) {
    message.set(detail);
    state.set("failed");
  }
  function finishedPhase(reading: Preview) {
    return reading.algorithm_unavailable
      ? "unavailable"
      : reading.measurement.metrics
        ? "complete"
        : "incomplete";
  }
  function acceptPreview(result: Preview | null, attempt: number, live: boolean) {
    const previous = preview();
    if (!result || result.algorithm_unavailable || result.measurement.metrics || !live) {
      clearCompositionTimeout();
      compositionPhase.set(result ? finishedPhase(result) : "none");
    } else if (
      !previous ||
      previous.measurement.weight_grams !== result.measurement.weight_grams ||
      compositionPhase() === "unavailable" ||
      compositionPhase() === "complete"
    ) {
      clearCompositionTimeout();
      compositionPhase.set("waiting");
      compositionTimer = setTimeout(() => {
        compositionTimer = undefined;
        if (isCurrent(attempt) && compositionPhase() === "waiting") {
          compositionPhase.set("delayed");
        }
      }, COMPOSITION_NOTICE_MS);
    }
    if (!result || previous?.token !== result.token) {
      replacement.set(false);
    }
    if (result) {
      clearMeasurementTimeout();
      activeAlgorithm.set(result.algorithm);
    } else if (live) {
      awaitReading();
    }
    preview.set(result);
    state.set(result ? "review" : "measuring");
  }

  function clearUnverifiedPreview() {
    preview.set(null);
    replacement.set(false);
    halt();
    fail(labels.stale);
  }

  let deferredRecovery: { sessionId: string; remaining: number } | null = null;
  const foreground = () => props.active !== false && lifecycle() === "active";
  function deferRecovery(sessionId: string, remaining: number) {
    deferredRecovery = { sessionId, remaining };
    // Only an authoritative foreground snapshot can re-enable confirmation.
    preview.set(null);
    replacement.set(false);
    compositionPhase.set("none");
    state.set("review");
  }
  async function recoverPreview(sessionId: string, remaining = MAX_RECOVERY_ATTEMPTS) {
    for (let retry = 0; retry < remaining && !disposed; retry++) {
      if (!foreground()) {
        deferRecovery(sessionId, remaining - retry);
        return;
      }
      const attempt = generation;
      try {
        const kept = await scaleNative.pending();
        if (disposed) {
          return;
        }
        if (!isCurrent(attempt)) {
          continue;
        }
        if (kept?.session_id === sessionId) {
          acceptPreview(kept, attempt, !!liveId && initialized);
        } else {
          clearUnverifiedPreview();
        }
        return;
      } catch {
        if (disposed) {
          return;
        }
        if (!isCurrent(attempt)) {
          continue;
        }
        if (!foreground()) {
          deferRecovery(sessionId, remaining - retry);
          return;
        }
        break;
      }
    }
    if (!disposed) {
      clearUnverifiedPreview();
    }
  }
  async function resumeRecovery() {
    if (!deferredRecovery || busy() || !foreground() || disposed) {
      return;
    }
    const { sessionId, remaining } = deferredRecovery;
    deferredRecovery = null;
    busy.set(true);
    try {
      await recoverPreview(sessionId, remaining);
    } finally {
      if (!disposed) {
        busy.set(false);
        if (deferredRecovery && foreground()) {
          void resumeRecovery();
        }
      }
    }
  }

  async function chooseAlgorithm(id: MeasurementAlgorithmId) {
    if (busy() || processing() || !profileLoaded() || recalculating()) {
      return;
    }
    const reviewed = preview();
    if (!reviewed && (state() === "connecting" || state() === "measuring")) {
      return;
    }
    const currentId = reviewed?.algorithm.id ?? activeAlgorithm()?.id ?? preferredAlgorithm()?.id;
    if (id === currentId || !algorithms().some((option) => option.id === id)) {
      return;
    }
    const attempt = generation;
    let needsRecovery = false;
    // Lock confirmation/dismissal while Rust rotates this draft's review token.
    // Notifications remain queued, and no BLE operations are performed here.
    busy.set(true);
    recalculating.set(true);
    replacement.set(false);
    message.set("");
    try {
      if (reviewed) {
        const result = await scaleNative.reestimate(reviewed.session_id, reviewed.token, id);
        if (!isCurrent(attempt) || preview()?.token !== reviewed.token) {
          return;
        }
        if (
          result.day !== reviewed.day ||
          result.measured_at_ms !== reviewed.measured_at_ms ||
          result.measurement.weight_grams !== reviewed.measurement.weight_grams ||
          result.measurement.profile.height_cm !== reviewed.measurement.profile.height_cm ||
          result.measurement.profile.age_years !== reviewed.measurement.profile.age_years ||
          result.measurement.profile.sex !== reviewed.measurement.profile.sex
        ) {
          throw new Error("invalid_scale_reestimate_snapshot");
        }
        acceptPreview(result, attempt, !!liveId && initialized);
      } else {
        await scaleNative.setAlgorithm(id);
        preferences.set(await scaleNative.algorithms());
        if (!disposed && !preview()) {
          activeAlgorithm.set(null);
        }
      }
      if (isCurrent(attempt)) {
        selectionHaptic();
      }
    } catch {
      if (isCurrent(attempt)) {
        outcomeHaptic(false);
        message.set(labels.algorithmFailed);
      }
      // A response validation failure may follow a successful atomic rotation.
      // Reload the authoritative draft before offering confirmation again.
      needsRecovery = reviewed !== null;
    } finally {
      // Backgrounding may pause BLE during the request. Refresh its rotated
      // token instead of reusing the preview that preceded recalculation.
      // Invalid packets may already have cleared the draft.
      if (
        !disposed &&
        reviewed &&
        (needsRecovery || attempt !== generation) &&
        preview()?.session_id === reviewed.session_id
      ) {
        await recoverPreview(reviewed.session_id);
      }
      if (!disposed) {
        recalculating.set(false);
        busy.set(false);
        void resumeRecovery();
        void drainNotifications();
      }
    }
  }
  async function scan() {
    if (busy() || preview() || state() === "scanning") {
      return;
    }
    halt();
    finding.set(true);
    replacement.set(false);
    activeAlgorithm.set(null);
    devices.set([]);
    message.set("");
    const attempt = generation;

    state.set("scanning");
    try {
      const status = await bleStatus(props);
      if (!isCurrent(attempt)) {
        return;
      }
      if (!status.available) {
        fail(labels.unsupported);
        return;
      }
      if (status.permissionGranted === true && !status.enabled) {
        fail(labels.failed);
        return;
      }
      const lease = await ensureBle(attempt);
      if (!lease) {
        return;
      }
      scanId = lease.sessionId;
      await lease.startScan(SCAN_TIMEOUT_MS);
      if (!isCurrent(attempt) || !scanId) {
        return;
      }
      scanTimer = setTimeout(() => {
        if (!isCurrent(attempt)) {
          return;
        }
        const id = scanId;
        finishScan();
        if (id && ble) {
          void ble.stopScan().catch(() => {});
        }
      }, SCAN_TIMEOUT_MS + 500);
    } catch {
      if (isCurrent(attempt)) {
        halt();
        fail(labels.failed);
      }
    }
  }
  async function connect(device?: Device) {
    if (busy() || preview() || state() === "connecting" || liveId) {
      return;
    }
    const verified = device ? identify(device) : remembered();
    const identity =
      device && verified
        ? { ...verified, address: device.address, name: device.name }
        : remembered();
    if (!identity || (device && !verified)) {
      fail(labels.failed);
      return;
    }
    const wasScanning = !!scanId;
    halt(true);
    finding.set(false);
    activeAlgorithm.set(preferredAlgorithm() ?? null);
    devices.set([]);
    const attempt = generation;
    message.set("");
    replacement.set(false);
    state.set("connecting");
    try {
      const lease = await ensureBle(attempt);
      if (!lease) {
        return;
      }
      if (wasScanning) {
        await lease.stopScan();
      }
      if (!isCurrent(attempt)) {
        return;
      }
      const status = await lease.status();
      if (!isCurrent(attempt)) {
        return;
      }
      if (!status.available) {
        halt();
        fail(labels.unsupported);
        return;
      }
      await lease.connect(identity.address);
      if (!isCurrent(attempt)) {
        return;
      }
      scaleNative.close();
      const start = await scaleNative.begin({ id: identity.address, name: identity.name });
      if (!isCurrent(attempt)) {
        void scaleNative.cancel(start.session_id).catch(() => {});
        return;
      }
      liveId = start.session_id;
      protocol = new Protocol();
      lastDevice = device;
      const time = new Date();
      const commands = initialization(
        start.profile,
        Math.floor(time.getTime() / 1000),
        Math.round(-time.getTimezoneOffset() / 15),
        identity,
        identity.name,
      );
      for (const [index, bytes] of commands.entries()) {
        if (index === commands.length - 1) {
          notifications = [];
        }
        await lease.write(base64(bytes));
        if (!isCurrent(attempt)) {
          return;
        }
      }
      if (device) {
        const saved = await memory.save(identity).catch(() => null);
        if (!isCurrent(attempt)) {
          return;
        }
        if (saved) {
          remembered.set(saved);
        }
      }
      initialized = true;
      state.set("measuring");
      awaitReading();
      void drainNotifications();
    } catch {
      if (isCurrent(attempt)) {
        invalidate(labels.failed);
      }
    }
  }
  async function save() {
    const reviewed = preview();
    if (!reviewed || busy() || processing()) {
      return;
    }
    // A paused/reopened review is valid without a connection. A live attempt
    // must finish its profile/time initialization before it can be confirmed.
    if (liveId && !initialized) {
      return;
    }
    if (reviewed.existing_kg !== null && !replacement()) {
      replacement.set(true);
      selectionHaptic();
      return;
    }
    busy.set(true);
    try {
      // Freeze this exact reviewed sample before asking for native consent.
      // New packets cannot alter it while the user reads the confirmation.
      await halt();
      await scaleNative.confirm(reviewed.session_id, reviewed.token, replacement());
      if (disposed) {
        return;
      }
      halt();
      preview.set(null);
      outcomeHaptic(true);
      message.set(labels.saved);
      state.set("saved");
    } catch (error) {
      if (disposed) {
        return;
      }
      const code = error instanceof Error ? error.message : String(error);
      if (code === "measurement_cancelled" || code.endsWith(": measurement_cancelled")) {
        replacement.set(false);
        message.set("");
        state.set("review");
        return;
      }
      outcomeHaptic(false);
      if (code === "storage_unavailable" || code.endsWith(": storage_unavailable")) {
        // Rust rolled back the transaction and retained this exact draft.
        halt();
        message.set(labels.saveFailed);
        state.set("review");
      } else {
        preview.set(null);
        replacement.set(false);
        halt();
        message.set(labels.stale);
        state.set("failed");
      }
    } finally {
      if (!disposed) {
        busy.set(false);
      }
    }
  }

  async function remeasure() {
    if (busy() || processing() || !preview()) {
      return;
    }
    const id = liveId || preview()?.session_id;
    halt();
    const attempt = generation;
    busy.set(true);
    try {
      if (id) {
        await scaleNative.cancel(id);
      }
      if (disposed) {
        return;
      }
      preview.set(null);
      compositionPhase.set("none");
      replacement.set(false);
      message.set("");
      state.set("idle");
    } catch {
      if (!disposed) {
        message.set(labels.saveFailed);
        state.set("review");
      }
      return;
    } finally {
      if (!disposed) {
        busy.set(false);
      }
    }
    if (!isCurrent(attempt) || lifecycle() === "background") {
      return;
    }
    if (lastDevice || remembered()) {
      await connect(lastDevice);
    } else {
      await scan();
    }
  }

  function finishScan() {
    clearTimeout(scanTimer);
    scanTimer = undefined;
    scanId = "";
    state.set("idle");
    message.set(devices().length ? labels.stopped : labels.empty);
  }

  async function drainNotifications() {
    const queue = notifications;
    if (!initialized || !queue?.length || processing() || busy()) {
      return;
    }
    const id = liveId;
    const attempt = generation;
    processing.set(true);
    busy.set(true);
    try {
      while (queue.length && isCurrent(attempt)) {
        const packet = queue.shift();
        if (packet == null) {
          invalidate(labels.packet);
          return;
        }
        const evidence = protocol.feed(packet);
        liveReading.set(protocol.reading);
        if (evidence === undefined) {
          continue;
        }
        const result = await scaleNative.publish(id, evidence);
        if (!isCurrent(attempt)) {
          return;
        }
        acceptPreview(result, attempt, true);
        message.set("");
      }
    } catch {
      if (isCurrent(attempt)) {
        invalidate(labels.packet);
      }
    } finally {
      if (!disposed && attempt !== generation && state() !== "failed") {
        await recoverPreview(id);
      }
      if (!disposed) {
        processing.set(false);
        busy.set(false);
        void resumeRecovery();
      }
    }
  }

  async function ensureBle(attempt: number): Promise<BleSession | undefined> {
    if (ble) {
      return ble;
    }
    const lease = await createBleSession(props, "afu-wl");
    if (!isCurrent(attempt)) {
      await lease.close();
      return undefined;
    }
    ble = lease;
    stops = [
      lease.onDevice((device) => {
        if (!scanId || device.sessionId !== scanId || !identify(device)) {
          return;
        }
        const current = devices();
        if (current.some((item) => item.address === device.address)) {
          devices.set(current.map((item) => (item.address === device.address ? device : item)));
        } else if (current.length < MAX_DEVICES) {
          devices.set([...current, device]);
        }
      }),
      lease.onConnection((event) => {
        if (scanId && event.sessionId === scanId && event.state === "scan_stopped") {
          finishScan();
          return;
        }
        if (event.sessionId === lease.sessionId && liveId && event.state === "disconnected") {
          if (!initialized) {
            invalidate(labels.failed);
            return;
          }
          halt();
          if (!busy()) {
            message.set(preview() ? labels.disconnected : labels.disconnectedEarly);
            state.set(preview() ? "review" : "failed");
          }
        }
      }),
      lease.onNotification((event) => {
        if (
          !liveId ||
          event.sessionId !== lease.sessionId ||
          !notifications ||
          (busy() && !recalculating() && !processing())
        ) {
          return;
        }
        if (notifications.length >= MAX_PENDING_NOTIFICATIONS) {
          invalidate(labels.packet);
          return;
        }
        receivedNotification = true;
        notifications.push(event.dataBase64);
        void drainNotifications();
      }),
      lease.onError((event) => {
        if (event.sessionId !== lease.sessionId && event.sessionId !== scanId) {
          return;
        }
        if (liveId && !initialized) {
          invalidate(labels.failed);
          return;
        }
        halt();
        if (!busy()) {
          fail(labels.failed);
        }
      }),
    ];
    return lease;
  }
  // A permission dialog temporarily makes Android inactive; only a real
  // background or navigation transition retires the hardware attempt.
  let entered = false;
  let reconnectOnActivation = true;
  effect(() => {
    const visible = props.active !== false;
    const appState = lifecycle();
    untracked(() => {
      if (!visible || appState === "background") {
        if (entered) {
          entered = false;
          halt();
          if (!busy()) {
            message.set(preview() ? labels.disconnected : "");
            if (state() !== "saved") {
              state.set(preview() ? "review" : "idle");
            }
          }
        }
        if (appState === "background") {
          reconnectOnActivation = false;
        }
      } else if (appState === "active" && !entered) {
        entered = true;
        if (!busy()) {
          if (deferredRecovery) {
            void resumeRecovery();
          } else {
            void restoreDraft(reconnectOnActivation);
          }
        }
        reconnectOnActivation = true;
      }
    });
  });
  cleanup(() => {
    disposed = true;
    busy.set(false);
    halt();
  });
  async function restoreDraft(allowReconnect: boolean) {
    const attempt = generation;
    let reconnect = false;
    try {
      const config = await scaleNative.algorithms();
      if (!isCurrent(attempt)) {
        return;
      }
      preferences.set(config);
      const ready = await scaleNative.profileReady();
      if (!isCurrent(attempt)) {
        return;
      }
      profileReady.set(ready);
      const saved = await memory.load().catch(() => null);
      const kept = await scaleNative.pending();
      if (!isCurrent(attempt)) {
        return;
      }
      remembered.set(saved);
      if (kept) {
        preview.set(kept);
        activeAlgorithm.set(kept.algorithm);
        compositionPhase.set(finishedPhase(kept));
        state.set("review");
        message.set(labels.draft);
      } else {
        preview.set(null);
        compositionPhase.set("none");
        replacement.set(false);
        if (state() === "review") {
          state.set("idle");
        }
        reconnect = allowReconnect && ready && saved !== null;
      }
    } catch {
      if (isCurrent(attempt)) {
        fail(labels.failed);
      }
    } finally {
      if (isCurrent(attempt)) {
        profileLoaded.set(true);
      }
    }
    if (
      reconnect &&
      isCurrent(attempt) &&
      props.active !== false &&
      state() === "idle" &&
      lifecycle() !== "background"
    ) {
      await connect();
    }
  }
  async function openProfile() {
    try {
      if (await cancel(false)) {
        await scaleNative.openProfile();
      }
    } catch {
      if (!disposed) {
        fail(labels.failed);
      }
    }
  }

  return {
    state,
    devices,
    remembered,
    finding,
    processing,
    recalculating,
    algorithms,
    preferredAlgorithm,
    activeAlgorithm,
    chooseAlgorithm,
    compositionPhase,
    preview,
    liveReading,
    message,
    replacement,
    profileReady,
    profileLoaded,
    scan,
    connect,
    save,
    remeasure,
    leave,
    cancel,
    openProfile,
  };
}
