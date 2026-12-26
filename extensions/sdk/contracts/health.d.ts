import type { EventValue, RecordKind, Storage } from "./scope";

export type HealthSeriesKind = "nutrition" | "weight" | "body" | "garmin";
export type HealthRecordKind = "meal" | "body" | "garmin";
/** Inclusive local calendar days: 1 means today, up to 366. */
export interface HealthSpec {
  days: number;
  series: HealthSeriesKind[];
}
export interface HealthRecordSpec {
  days: number;
  kinds: HealthRecordKind[];
}
export interface NutritionDay {
  day: string;
  meals: number;
  kcal: number;
  protein_g: number;
  carbs_g: number;
  fat_g: number;
}
export interface WeightDay {
  day: string;
  kg: number;
}
export interface BodyDay {
  day: string;
  body_fat_percent: number;
  muscle_percent: number;
  water_percent: number;
}
export interface WearableDayInput {
  day: string;
  sleep_seconds?: number;
  sleep_score?: number;
  resting_hr?: number;
  hrv_ms?: number;
  hrv_status?: string;
  body_battery_high?: number;
  steps?: number;
  stress_avg?: number;
  burned_kcal?: number;
  active_burned_kcal?: number;
  resting_burned_kcal?: number;
}
/** An independently declared, owner-granted native transport and task capability. */
export interface BleProfile {
  id: string;
  service: string;
  write: string;
  notify: string;
  /** Alternative discovery evidence for devices that omit service UUIDs. */
  name_prefixes?: string[];
}
export interface BleSpec {
  profiles: BleProfile[];
}
export interface IntegrationCredential {
  label: string;
  placeholder: string;
  hint: string;
}
export interface IntegrationSpec {
  origins: string[];
  credential: IntegrationCredential;
  foreground: boolean;
  /** Explicit task IDs, excluding host-only connect and foreground. */
  tasks: string[];
  /** Requires the independent write-health-observations grant. */
  health_observations: boolean;
}
export type IntegrationAuth =
  | { kind: "credential"; prefix: string }
  | { kind: "bearer"; token: string };
export interface IntegrationRequest {
  method: "GET" | "POST";
  url: string;
  /** Expected textual response; any (the default) sends the HTTP wildcard media type. */
  accept?: "any" | "json" | "text";
  auth?: IntegrationAuth;
}
export interface IntegrationResponse {
  status: number;
  body: string;
}
export interface IntegrationProgress {
  completed: number;
  total: number;
}
export interface IntegrationCoverage {
  from: string;
  to: string;
}
export interface IntegrationTaskInput {
  /** Run-bound handle, valid only while the host owns this exact task. */
  ticket: string;
  task: string;
  input: Storage;
  today: string;
  now_ms: number;
  state: Storage;
  connected: boolean;
}
export interface IntegrationPatch {
  /** Device-local metadata, never the credential or access token. */
  state?: Storage;
  observations?: WearableDayInput[];
  progress?: IntegrationProgress;
  coverage?: IntegrationCoverage;
}
export interface IntegrationTaskResult {
  ok: boolean;
  message?: string;
}
export interface IntegrationStatus {
  connected: boolean;
  running: boolean;
  error?: string;
  state: Storage;
  progress?: IntegrationProgress;
  last_success_ms?: number;
}
/** Only declared series are present; unmeasured days and fields are absent. */
export interface HealthInput {
  nutrition?: readonly Readonly<NutritionDay>[];
  weight?: readonly Readonly<WeightDay>[];
  body?: readonly Readonly<BodyDay>[];
  garmin?: readonly Readonly<WearableDayInput>[];
}
export interface MealFoodInput {
  name: string;
  grams: number;
  kcal: number;
  protein_g: number;
  carbs_g: number;
  fat_g: number;
}
export type RecordInput =
  | {
      type: "meal";
      id: string;
      day: string;
      logged_at_ms: number;
      slot: "breakfast" | "lunch" | "dinner" | "snack";
      title?: string;
      foods: readonly Readonly<MealFoodInput>[];
    }
  | {
      type: "body";
      day: string;
      kg: number;
      logged_at_ms: number;
      composition?: Readonly<BodyDay>;
    }
  | { type: "garmin"; summary: Readonly<WearableDayInput> }
  | {
      type: "event";
      id: string;
      owner: string;
      day: string;
      at_ms: number;
      kind: Readonly<Required<RecordKind>>;
      value: Readonly<EventValue>;
    };
export type FactUnit = "count" | "cny_minor" | "milligrams" | "milligrams_per_cup";
export interface Fact {
  id: string;
  label: string;
  value: number;
  unit?: FactUnit;
}
/** Inclusive query interval; only declared series and measured days are returned. */
export type HealthSummary = { from: string; to: string; series: HealthInput };
