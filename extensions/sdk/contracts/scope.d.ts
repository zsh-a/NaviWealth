export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
export type Scalar = boolean | number | string;
export type CurrencyCode = "CNY" | "HKD" | "USD";
export type Storage = Record<string, Json>;
/** Bounded transient state, owned by the current view mount. */
export type RouteParams = Record<string, string | number | boolean>;
export type RouteParamKind = "text" | "integer" | "boolean" | "day";
export type FeatureRoute = {
  id: string;
  title: string;
  title_en?: string;
  /** Host buttons beside the page title, at most two. */
  toolbar?: ("search" | "more" | "settings")[];
  params: Record<string, RouteParamKind>;
};
// Permissions and view mounts.
export type Permission =
  | "read-finance"
  | "publish-facts"
  | "write-events"
  | "read-health"
  | "read-health-series"
  | "run-integration"
  | "write-health-observations"
  | "use-ble"
  | "write-measurement-drafts"
  | "read-health-records"
  | "import-file"
  | "read-holdings"
  | "model-calls"
  | "import-hook"
  | "enrich-statement"
  | "assistant-tools"
  | "propose-records"
  | "publish-cash-plans"
  | "read-cash-flow"
  | "read-portfolio"
  | "read-account-details"
  | "read-holding-details"
  | "read-valuation-records"
  | "read-valuation-snapshots"
  | "read-portfolio-history"
  | "read-asset-history"
  | "read-records"
  | "observe-events"
  | "publish-services"
  | "model-tasks"
  | "file-tasks"
  | "source-tasks"
  | "read-review"
  | "read-today";
export type Slot =
  | "today-cards"
  | "today-suggestions"
  | "review-sections"
  | "account-details"
  | "holding-details"
  | "record-details"
  | "settings"
  | "extension-page";
export type PageTab = "today" | "records" | "assets" | "review";
export type Scope =
  | { type: "today" | "settings" | "page" }
  | { type: "tab"; tab: PageTab }
  | { type: "feature"; route: string; params: RouteParams }
  | { type: "review"; from: string; to: string }
  | { type: "account" | "record" | "holding" | "meal"; id: string }
  | { type: "body" | "garmin"; day: string }
  | { type: "event"; owner: string; id: string };
// Granted snapshot projections.
/** CNY income/spending in exact fen; negative means spending. */
export interface Txn {
  day: string;
  payee: string;
  minor: number;
  /** Positive ledger receipt entirely from income, excluding refunds. */
  income?: boolean;
  account?: string;
  id?: string;
}
export interface Holding {
  id: string;
  name: string;
  currency: string;
  quantity_scaled: string;
  cost_minor: string;
  value_minor: string | null;
  quote_day: string | null;
  price_scaled: string | null;
}
export type ValueSpec =
  | { type: "occurrence" | "scale" }
  | { type: "quantity"; unit: string; step: number }
  | { type: "duration"; step_minutes: number };
export type EventValue =
  | { type: "occurrence" }
  | { type: "quantity" | "scale" | "duration"; value: number };
export interface RecordKind {
  id: string;
  name: string;
  value: ValueSpec;
  pinned?: boolean;
}
export interface Event {
  extension_id: string;
  kind_id: string;
  day: string;
  at_ms: number;
  value: EventValue;
}
