import type { WearableDayInput } from "./health";
import type { ReceiptAction } from "./records";
import type { ReviewGarminState } from "./review";
import type { CurrencyCode } from "./scope";

export type TodayAction =
  | "new-entry"
  | "quick-expense"
  | "review-draft"
  | "records"
  | "day-records"
  | "spending"
  | "statement-import"
  | "statement-file"
  | "alerts"
  | "model-settings"
  | "calorie-goal"
  | "body"
  | "log-weight"
  | "favorite-meals"
  | "review"
  | "settings"
  | "new-photo";
/** Native selected-day overview. Absent observations are explicit nulls. */
export type TodaySummary = {
  day: string;
  first_use: boolean;
  pending_count: number;
  pending_names: string[];
  receipt_count: number;
  receipt_action: ReceiptAction | null;
  statement_pending: boolean;
  has_favorites: boolean;
  review_ready: boolean;
  account_ready: boolean;
  ledger_present: boolean;
  /** Number of saved expense/refund entries, not currencies or postings. */
  spending_count: number;
  spending: { currency: CurrencyCode; minor: string }[];
  nutrition: {
    meals: number;
    kcal: number;
    protein_g: number;
    carbs_g: number;
    fat_g: number;
  } | null;
  /** The latest main meal past its usual time, for an owner who logs it regularly. */
  missing_meal: "breakfast" | "lunch" | "dinner" | null;
  goal_kcal: number | null;
  body: {
    day: string;
    kg: number;
    weekly_change_kg: number | null;
    bmi: number | null;
    body_fat_percent: number | null;
  } | null;
  garmin: {
    connected: boolean;
    state: ReviewGarminState;
    summary: WearableDayInput | null;
    last_sync_day: string | null;
  };
  /** Monthly CNY budget pace for today (host-computed, exact minor units); absent without a budget. */
  budget?: {
    monthly_minor: string;
    spent_before_minor: string;
    days_left: number;
    allowance_minor: string;
    reserved_minor: string;
    paid_today_minor: string;
  } | null;
};
