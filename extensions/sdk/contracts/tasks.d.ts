import type { Fact } from "./health";
import type { Scalar, Storage, Txn } from "./scope";
import type { PrivateOperation, Suggestion } from "./services";

// Statement imports, enrichments, hooks, and assistant tools.
export type ImportSource =
  | "alipay"
  | "wechat"
  | "jd"
  | "cmb-credit"
  | "ccb"
  | "bank-sms"
  | "generic";
export interface ImportFile {
  name: string;
  text: string;
  source?: ImportSource;
}
export type ImportKind =
  | "expense"
  | "income"
  | "refund"
  | "transfer-in"
  | "transfer-out"
  | "needs-direction";
export type IssueCode =
  | "invalid-date"
  | "ignored-status"
  | "unsupported-direction"
  | "invalid-amount"
  | "zero-amount"
  | "malformed-row";
export type Category =
  | "dining"
  | "coffee"
  | "groceries"
  | "housing"
  | "utilities"
  | "shopping"
  | "entertainment"
  | "transport"
  | "other"
  | "salary"
  | "interest"
  | "dividend";
export interface ImportRow {
  line: number;
  date: string;
  kind: ImportKind;
  amount_minor: string;
  currency: string;
  payee?: string;
  item?: string;
  payment_method?: string;
  reference?: string;
  category_hint?: Category;
  description?: string;
  provider_type?: string;
}
export interface ImportReport {
  rows: ImportRow[];
  issues: { line: number; code: IssueCode }[];
  candidate_count: number;
  source?: ImportSource;
}
export interface HookInput {
  today: string;
  receipt_id: string;
  rows: (Txn & { id: string; account: string })[];
  transactions: Txn[];
  account_keys?: Record<string, string>;
  storage: Storage;
}
export interface StorageChange {
  key: string;
  expected?: Scalar | null;
  value: Scalar;
}
export interface HookSuggestion extends Omit<Suggestion, "route" | "covers"> {
  patch?: StorageChange[];
}
export interface HookOutput {
  suggestions?: HookSuggestion[];
}
export interface EnrichmentInput {
  row: ImportRow;
}
export interface EnrichmentOutput {
  suggestions?: { payee?: string; category_hint?: string; reason: string }[];
}
export interface ToolOutput {
  text: string;
  facts?: Fact[];
}
// Foreground lifecycle notifications contain metadata only; no API is passed.
export type ConfirmedRecordKind =
  | "transaction"
  | "meal"
  | "weight"
  | "event"
  | "trade"
  | "balance"
  | "price"
  | "note"
  | "account"
  | "budget";
export type ForegroundPayload =
  | { type: "app-foreground" }
  | {
      type: "page-opened";
      page:
        | "today"
        | "records"
        | "assets"
        | "review"
        | "extension"
        | "settings"
        | "assistant"
        | "detail";
    }
  | { type: "record-confirmed"; kinds: ConfirmedRecordKind[]; count: number }
  | { type: "import-committed"; count: number }
  | { type: "holding-updated"; action: "add" | "edit" | "delete" }
  | { type: "period-closed"; period: "week" | "month"; from: string; to: string };
export type ForegroundEventKind = ForegroundPayload["type"];
export type ForegroundEvent = { id: string; day: string; payload: ForegroundPayload };
/** Inert proposal, applied by an owner action only while the event receipt is current. */
export type ForegroundSuggestion = Omit<Suggestion, "route" | "covers"> & {
  operations?: PrivateOperation[];
};
export type ForegroundEventOutput = { suggestions: ForegroundSuggestion[] };
