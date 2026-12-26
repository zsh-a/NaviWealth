import type { Page } from "./commands";
import type { WearableDayInput } from "./health";
import type { ReviewGarminState } from "./review";
import type { CurrencyCode, EventValue, RecordKind } from "./scope";

// User-visible timeline rows. Drafts disclose status/count, not their transcript.
export type RecordType = "transaction" | "meal" | "weight" | "garmin" | "event" | "draft";
export type RecordRef = { kind: RecordType; id: string; day: string };
export type RecordAction = "open" | "photos" | "edit" | "delete" | "review" | "discard";
export type RecordOrigin =
  | { kind: "manual" | "balance-check" | "unknown"; detail: null; version: null }
  | { kind: "statement"; detail: string | null; version: null }
  | { kind: "investment"; detail: string; version: null }
  | { kind: "recognition"; detail: string | null; version: string | null }
  | { kind: "extension"; detail: string; version: string };
export type DraftRecordStatus = "editing" | "analyzing" | "ready" | "failed";
/** Signed own-account posting in exact native minor units. Category/equity postings are omitted. */
export type RecordPosting = { account: string; currency: CurrencyCode; minor: string };
export type RecordSummary =
  | {
      type: "transaction";
      postings: RecordPosting[];
      posting_count: number;
      source: RecordOrigin;
    }
  | {
      type: "meal";
      slot: "breakfast" | "lunch" | "dinner" | "snack";
      kcal: number;
      food_count: number;
      source: RecordOrigin;
    }
  | { type: "weight"; kg: number }
  | { type: "garmin"; summary: WearableDayInput }
  | { type: "event"; owner: string; kind: Required<RecordKind>; value: EventValue }
  | { type: "draft"; status: DraftRecordStatus; record_count: number };
export type RecordChoicesResult = { field: "account" | "category"; page: Page<string> };
export type RecordMoneyFilter = {
  /** Exact canonical postings; mutually exclusive with their keyword fields. */
  account_id?: string;
  category_id?: string;
  account?: string;
  category?: string;
  currency?: CurrencyCode;
  min_minor?: string;
  max_minor?: string;
};
export type RecordRow = {
  linked_meal?: string;
  record: RecordRef;
  time: string | null;
  title: string;
  summary: RecordSummary;
  actions: RecordAction[];
};
export type RecordDay = {
  day: string;
  records: number;
  spending: { currency: CurrencyCode; minor: string }[];
  kcal: number | null;
  weight_kg: number | null;
  garmin: boolean;
};
export type RecordWearableStatus = {
  connected: boolean;
  covered: boolean;
  sync_supported: boolean;
  state: ReviewGarminState;
  earlier: { from: string; to: string } | null;
};
export type RecordIndex = {
  days: RecordDay[];
  previous: string | null;
  next: string | null;
  garmin: RecordWearableStatus | null;
};
export type RecordsResult = {
  from: string;
  to: string;
  kinds: RecordType[];
  page: Page<RecordRow>;
  index?: RecordIndex;
};
export type RecordDaysResult = {
  from: string;
  to: string;
  kinds: RecordType[];
  index: RecordIndex;
};
export type ReceiptAction = "account" | "category" | "duplicate" | "details";
export type PendingDraftsResult = {
  page: Page<RecordRow>;
  receipt_count: number;
  receipt_action: ReceiptAction | null;
  statement_pending: boolean;
};
export type RecordUtilityTarget =
  | { type: "new-entry-on"; day: string }
  | { type: "quick-expense" | "log-weight" | "log-meal" | "log-event"; day: string }
  | { type: "new-entry" | "statement-import" | "review-receipts" | "tracking" | "all-days" }
  | {
      type: "choose-day" | "choose-timeline-day";
      day: string;
      filter: "all" | "transaction" | "meal" | "body" | "weight" | "garmin" | "event";
      within?: { from: string; to: string };
      search?: string | null;
      weights_only?: boolean;
      money?: RecordMoneyFilter;
    };
/** Inclusive manifest window ending today, kinds explicitly granted to the package. */
export type RecordReadSpec = { days: number; kinds: RecordType[]; day_index?: boolean };
