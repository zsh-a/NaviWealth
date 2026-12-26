import type { Page, PageRequest } from "./commands";
import type { CurrencyCode, EventValue, ValueSpec } from "./scope";

/** Requests executed by the host after permission and scope validation.
 * A record draft requires a declared kind, a direct owner action and ordinary confirmation.
 */
export type ReviewSelection = { period: "week" | "month"; back: number; currency: CurrencyCode };
export type ReviewSection = "finance" | "health" | "events" | "notes";
export type ReviewReadSpec = {
  max_back: number;
  sections: ReviewSection[];
  finance_details?: boolean;
  health_details?: boolean;
  event_details?: boolean;
  event_associations?: boolean;
  reading_details?: boolean;
};
export type ReviewSpan = { from: string; to: string };
export type ReviewCategory = {
  current_present: boolean;
  previous_present: boolean;
  account: string;
  name: string;
  current_minor: string;
  previous_minor: string;
};
export type ReviewFlow = {
  current_minor: string;
  current_records: number;
  previous_minor: string;
  previous_records: number;
  /** Host-formatted relative change, absent without records or a positive base. */
  change_label: string | null;
  category_count: number;
  /** Largest current totals first, capped at 12. */
  categories: ReviewCategory[];
  /** Computed before the cap, only across categories observed in both periods. */
  largest_increase: ReviewCategory | null;
};
export type ReviewNetWorth =
  | { status: "no-records" | "unavailable" }
  | { status: "missing-rates"; currencies: CurrencyCode[] }
  | {
      status: "complete";
      start_minor: string;
      end_minor: string;
      change_minor: string;
      change_label: string | null;
      contributions: {
        income_minor: string;
        spending_minor: string;
        investment_minor: string;
        openings_minor: string;
        adjustments_minor: string;
        exchange_minor: string;
      };
    };
export type ReviewCashFlowBucket = { label: string; minor: string; count: number };
export type ReviewCashFlow =
  | { status: "empty" | "unavailable" }
  | {
      status: "complete";
      total_minor: string;
      source_minor: string;
      buys_minor: string;
      kept_minor: string;
      drawn_minor: string;
      source_count: number;
      use_count: number;
      sources: ReviewCashFlowBucket[];
      uses: ReviewCashFlowBucket[];
    };
export type ReviewFinanceDetailKind =
  | "spending-categories"
  | "income-categories"
  | "investment"
  | "openings"
  | "adjustments"
  | "income-records"
  | "spending-records"
  | "selected-spending-records";
export type ReviewFinanceTransactionKind =
  | "income-records"
  | "spending-records"
  | "selected-spending-records"
  | "openings"
  | "adjustments";
export type ReviewFinanceDetailStatus = "complete" | "no-records" | "missing-rates" | "unavailable";
export type ReviewFinanceDetailRow =
  | ({ type: "category" } & ReviewCategory)
  | { type: "holding"; id: string | null; name: string; minor: string }
  | {
      type: "transaction";
      spending_type?: "routine" | "fixed" | "one-off" | "refund";
      new_merchant: boolean;
      id: string;
      day: string;
      title: string;
      minor: string;
      currency: CurrencyCode;
    };
export type ReviewFinanceDetail = {
  selection: ReviewSelection;
  current: ReviewSpan;
  previous: ReviewSpan;
  previous_full: ReviewSpan;
  kind: ReviewFinanceDetailKind;
  status: ReviewFinanceDetailStatus;
  selected_spending?: { category: string | null; name: string | null; total_minor: string };
  page: Page<ReviewFinanceDetailRow>;
};
export type ReviewFinanceTarget =
  | { type: "spending-day"; day: string }
  | { type: "budget" | "trend" }
  | { type: "exchange-rate"; currency: "HKD" | "USD" }
  | { type: "holding"; id: string }
  | {
      type: "transaction";
      kind: ReviewFinanceTransactionKind;
      id: string;
      day: string;
      currency: CurrencyCode;
    };
export type ReviewMix = {
  purchases: number;
  routine_minor: string;
  fixed_minor: string;
  one_off_minor: string;
  refunds_minor: string;
};
export type ReviewDrivers = {
  current: ReviewMix;
  previous: ReviewMix;
  new_merchants: number;
  new_merchant_minor: string;
  leading: { account: string; name: string; current: ReviewMix; previous: ReviewMix } | null;
};
export type ReviewFinance = {
  drivers: ReviewDrivers;
  spending: ReviewFlow;
  /** Recorded spending of each current day, oldest first; adds up to `spending.current_minor`. */
  /** Null means no record; a recorded zero is the exact string "0". */
  spending_daily: { day: string; minor: string | null }[];
  income: ReviewFlow;
  budget_minor: string | null;
  net_worth: ReviewNetWorth;
  cash_flow: ReviewCashFlow | null;
};
export type ReviewRecovery = {
  measured_days: number;
  sleep_seconds: number | null;
  sleep_score: number | null;
  resting_hr: number | null;
  hrv_ms: number | null;
  body_battery_high: number | null;
  steps: number | null;
  stress_avg: number | null;
  burned_kcal: number | null;
  burned_days: number;
};
export type ReviewDiningGroup = {
  meals: number;
  minor: string;
  mean_minor: string | null;
  mean_kcal: number | null;
  mean_protein_g: number | null;
};
export type ReviewDiningPeriod = {
  logged_meals: number;
  all: ReviewDiningGroup;
  weekdays: ReviewDiningGroup;
  weekends: ReviewDiningGroup;
  delivery: ReviewDiningGroup;
  /** Breakfast, lunch, dinner, snack. */
  slots: ReviewDiningGroup[];
};
export type ReviewDining = {
  pending_meals: number;
  current: ReviewDiningPeriod;
  previous: ReviewDiningPeriod;
  days: { day: string; linked: ReviewDiningGroup }[];
};
export type ReviewHealthStats = {
  three_meal_days: number;
  logged_average: { kcal: number; protein_g: number; carbs_g: number; fat_g: number } | null;
  logged_days: number;
  /** Recorded intake on days with breakfast, lunch and dinner coverage. */
  three_meal_average: { kcal: number; protein_g: number; carbs_g: number; fat_g: number } | null;
  weight_days: number;
  weight_change_kg: number | null;
  recovery: ReviewRecovery;
};
export type ReviewDay = {
  day: string;
  three_meals: boolean;
  kcal: number | null;
  weight_kg: number | null;
};
export type ReviewHealth = {
  current: ReviewHealthStats;
  previous: ReviewHealthStats;
  daily: ReviewDay[];
  garmin_connected: boolean;
  garmin_covered: boolean;
  goal_kcal: number | null;
};
export type ReviewWeightTrend = {
  from: string;
  to: string;
  latest: { day: string; kg: number } | null;
  goal_kg: number | null;
  change_kg: number | null;
  goal_delta_kg: number | null;
  points: { day: string; kg: number | null; trend_kg: number | null }[];
  fat: { day: string; algorithm: number; label: string; percent: number }[];
};
export type ReviewGarminCounts = Record<
  | "sleep_seconds"
  | "sleep_score"
  | "resting_hr"
  | "hrv_ms"
  | "body_battery_high"
  | "steps"
  | "stress_avg"
  | "burned_kcal",
  number
>;
export type ReviewGarminState =
  | { status: "idle" }
  | { status: "syncing"; progress: { completed: number; total: number } | null }
  | { status: "failed"; reason: "key-rejected" | "rate-limited" | "network" | "unreadable" };
export type ReviewBodyDetail = {
  selection: ReviewSelection;
  current: ReviewSpan;
  previous: ReviewSpan;
  previous_full: ReviewSpan;
  days: 30 | 90;
  health: ReviewHealth;
  trend: ReviewWeightTrend;
  garmin: {
    previous_covered: boolean;
    sync_supported: boolean;
    state: ReviewGarminState;
    current_counts: ReviewGarminCounts;
    previous_counts: ReviewGarminCounts;
  };
};
export type ReviewBodyTarget =
  | { type: "calorie-goal" | "body-profile" }
  | { type: "weight-day"; day: string };
export type ReviewEvent = {
  owner: string;
  owner_name: string;
  name: string;
  kind: string;
  unit: string;
  current: string;
  previous: string;
  daily: string[];
};
export type ReviewEventRef = { owner: string; kind: string };
export type ReviewEventKindRow = {
  event: ReviewEvent;
  value: ValueSpec;
  pinned: boolean;
  archived: boolean;
};
export type ReviewEventRecord = {
  id: string;
  day: string;
  time: string;
  owner_name: string;
  name: string;
  value: EventValue;
};
export type ReviewSleepAssociation =
  | {
      status: "complete";
      logged_days: number;
      other_days: number;
      logged_minutes: number;
      other_minutes: number;
    }
  | { status: "insufficient"; logged_days: number; other_days: number };
export type ReviewEventRequest =
  | { type: "kinds"; page: PageRequest }
  | { type: "records"; event: ReviewEventRef; day: string | null; page: PageRequest }
  | { type: "sleep-association"; event: ReviewEventRef };
export type ReviewEventDetail = {
  selection: ReviewSelection;
  current: ReviewSpan;
  previous: ReviewSpan;
  previous_full: ReviewSpan;
  detail:
    | { type: "kinds"; page: Page<ReviewEventKindRow> }
    | {
        type: "records";
        event: ReviewEventRef;
        day: string | null;
        owner_name: string;
        name: string;
        value: ValueSpec;
        page: Page<ReviewEventRecord>;
      }
    | {
        type: "sleep-association";
        event: ReviewEventRef;
        owner_name: string;
        name: string;
        observation: ReviewSleepAssociation;
      };
};
export type ReviewReadingFollowUpKind = "highlight" | "question";
export type ReviewReadingRow =
  | { type: "text"; role: "body" | "highlight" | "note"; text: string }
  | { type: "fact"; id: string; label: string; value: string }
  | { type: "follow-up"; kind: ReviewReadingFollowUpKind; index: number; question: string };
export type ReviewReadingStatus =
  | { status: "empty" | "in-progress" | "preparing" | "idle" | "running" }
  | { status: "failed"; title: string; detail: string; code: string; setup: boolean }
  | {
      status: "done";
      by: string;
      generated_on: string;
      stale: boolean;
      page: Page<ReviewReadingRow>;
    };
/** Host-filled, paged reading; no direct model access or raw record disclosure. */
export type ReviewReading = {
  selection: ReviewSelection;
  current: ReviewSpan;
  previous: ReviewSpan;
  previous_full: ReviewSpan;
  status: ReviewReadingStatus;
};
export type ReviewReadingTarget =
  | { type: "generate" | "stop" | "model-settings" }
  | { type: "fact"; id: string }
  | { type: "follow-up"; kind: ReviewReadingFollowUpKind; index: number }
  | { type: "ask"; question: string };
export type ReviewEvents = { total: number; items: ReviewEvent[] };
export type ReviewNotes = { items: { day: string; text: string }[] };
/** Selected period's exact native summary. Undeclared sections are null. */
export type ReviewSummary = {
  /** Both finance and health detail grants, linked costs in selection.currency, by meal day. */
  dining: ReviewDining | null;
  selection: ReviewSelection;
  current: ReviewSpan;
  /** Comparable period for both finance and health, elapsed days for an open period. */
  previous: ReviewSpan;
  /** Full prior calendar period for body detail and events. */
  previous_full: ReviewSpan;
  finance: ReviewFinance | null;
  health: ReviewHealth | null;
  events: ReviewEvents | null;
  notes: ReviewNotes | null;
};
