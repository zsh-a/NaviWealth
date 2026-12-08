import { Measurements } from "naviwealth/native";
import { cleanup, effect } from "nsh";
import type { NaviExtension } from "./index";

export type MeasurementAlgorithmId = "segal" | "wu2015" | "sun2003";

export interface MeasurementAlgorithm {
  id: MeasurementAlgorithmId;
  name: string;
  description: string;
  experimental: boolean;
}

export interface MeasurementProfile {
  height_cm: number;
  age_years: number;
  sex: "male" | "female";
}

export interface MeasurementDevice {
  id: string;
  name: string;
}

/** Exact stable device evidence; null impedance means weight only. */
export interface MeasurementEvidence {
  weight_grams: number;
  resistance_ohm: number | null;
}

export interface MeasurementStart {
  session_id: string;
  profile: MeasurementProfile;
}

export interface MeasurementComposition {
  body_fat_percent: number;
  muscle_percent: number;
  water_percent: number;
  model: string;
}

export interface MeasurementSummary {
  bmi: number | null;
  fat_mass_kg: number | null;
  fat_free_mass_kg: number | null;
  muscle_mass_kg: number | null;
  water_mass_kg: number | null;
}

export interface MeasurementPreview {
  source: { extension: string; version: string };
  algorithm: MeasurementAlgorithm;
  algorithm_unavailable: boolean;
  session_id: string;
  token: string;
  day: string;
  measured_at_ms: number;
  device: MeasurementDevice;
  existing_kg: number | null;
  summary: MeasurementSummary;
  measurement: MeasurementEvidence & {
    algorithm_version: string;
    metrics: MeasurementComposition | null;
    profile: MeasurementProfile;
  };
}

type Request =
  | { type: "algorithms" | "profile" | "open_profile" | "pending" | "latest" }
  | { type: "set_algorithm"; id: MeasurementAlgorithmId }
  | { type: "begin"; device: MeasurementDevice }
  | { type: "publish"; session_id: string; evidence: MeasurementEvidence | null }
  | { type: "reestimate"; session_id: string; token: string; id: MeasurementAlgorithmId }
  | { type: "confirm"; session_id: string; token: string; replace_existing: boolean }
  | { type: "pause" | "cancel" | "invalidate"; session_id: string };

/** A foreground client bound to the current approved extension revision.
 * Transport and packet parsing belong to the extension; the host reviews and
 * confirms only the normalized evidence at this boundary.
 */
export function measurementClient(
  extension: string,
  scope: () => NaviExtension.Scope,
  active: () => boolean = () => true,
) {
  let lease: Promise<string> | undefined;
  function close() {
    const previous = lease;
    lease = undefined;
    if (previous) {
      void previous.then((token) => Measurements.close(token)).catch(() => {});
    }
  }
  cleanup(close);
  effect(() => {
    if (!active()) {
      close();
    }
  });
  async function request<T>(request: Request): Promise<T> {
    if (!active()) {
      throw new Error("measurement page is no longer active");
    }
    lease ??= Measurements.open(extension, scope());
    const current = lease;
    let token: string;
    try {
      token = await current;
    } catch (error) {
      if (lease === current) {
        lease = undefined;
      }
      throw error;
    }
    if (lease !== current || !active()) {
      throw new Error("measurement page is no longer active");
    }
    try {
      return (await Measurements.request(token, request)) as T;
    } catch (error) {
      // Never replay a write when a page lease is stale. The next explicit
      // action may open a new client and recover the locally kept draft.
      if (lease === current && String(error).includes("measurement page")) {
        close();
      }
      throw error;
    }
  }
  return {
    close,
    algorithms: () =>
      request<{ selected: MeasurementAlgorithmId; options: MeasurementAlgorithm[] }>({
        type: "algorithms",
      }),
    setAlgorithm: (id: MeasurementAlgorithmId) => request<void>({ type: "set_algorithm", id }),
    profile: () => request<MeasurementProfile | null>({ type: "profile" }),
    profileReady: async () =>
      (await request<MeasurementProfile | null>({ type: "profile" })) !== null,
    openProfile: () => request<void>({ type: "open_profile" }),
    begin: (device: MeasurementDevice) => request<MeasurementStart>({ type: "begin", device }),
    publish: (sessionId: string, evidence: MeasurementEvidence | null) =>
      request<MeasurementPreview | null>({ type: "publish", session_id: sessionId, evidence }),
    latest: () => request<MeasurementPreview | null>({ type: "latest" }),
    pending: () => request<MeasurementPreview | null>({ type: "pending" }),
    reestimate: (sessionId: string, token: string, id: MeasurementAlgorithmId) =>
      request<MeasurementPreview>({ type: "reestimate", session_id: sessionId, token, id }),
    confirm: (sessionId: string, token: string, replaceExisting: boolean) =>
      request<void>({
        type: "confirm",
        session_id: sessionId,
        token,
        replace_existing: replaceExisting,
      }),
    pause: (sessionId: string) => request<void>({ type: "pause", session_id: sessionId }),
    cancel: (sessionId: string) => request<void>({ type: "cancel", session_id: sessionId }),
    invalidate: (sessionId: string) => request<void>({ type: "invalidate", session_id: sessionId }),
  };
}
