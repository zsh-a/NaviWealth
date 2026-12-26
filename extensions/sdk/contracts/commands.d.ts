import type {
  AccountActionTarget,
  AccountDetailResult,
  AssetArchiveKind,
  AssetArchiveResult,
  AssetDirectoryResult,
  AssetFilter,
  AssetHistoryAction,
  AssetHistoryBreakdownResult,
  AssetHistoryPeriod,
  AssetHistoryResult,
  AssetRange,
  CashFlowResult,
  CashRiskResult,
  HistoricalRatesResult,
  HoldingActionTarget,
  HoldingDetailResult,
  HoldingPeriod,
  PortfolioDimension,
  PortfolioHistory,
  PortfolioSummary,
  PriceMode,
  SnapshotDetailResult,
  SnapshotDiffResult,
  SnapshotHistoryResult,
  SpendingSummary,
  ValuationActionTarget,
  ValuationChangesResult,
  ValuationCloseKey,
  ValuationCloseVersionsResult,
  ValuationRateCurrency,
  ValuationRatesResult,
  ValuationSeriesResult,
} from "./finance";
import type { HealthSummary, IntegrationStatus } from "./health";
import type {
  PendingDraftsResult,
  RecordAction,
  RecordChoicesResult,
  RecordDaysResult,
  RecordMoneyFilter,
  RecordRef,
  RecordRow,
  RecordsResult,
  RecordType,
  RecordUtilityTarget,
} from "./records";
import type {
  ReviewBodyDetail,
  ReviewBodyTarget,
  ReviewEventDetail,
  ReviewEventRef,
  ReviewEventRequest,
  ReviewFinanceDetail,
  ReviewFinanceDetailKind,
  ReviewFinanceTarget,
  ReviewReading,
  ReviewReadingTarget,
  ReviewSelection,
  ReviewSummary,
} from "./review";
import type { CurrencyCode, Json, RouteParams, Storage } from "./scope";
import type {
  PrivateOperation,
  PrivateRowsResult,
  ServiceCallResult,
  ServiceValues,
} from "./services";
import type { TodayAction, TodaySummary } from "./today";

/** Native query responses, keyed by the request's type. */
export type QueryResults = {
  "integration-status": IntegrationStatus;
  spending: SpendingSummary;
  "today-summary": TodaySummary;
  portfolio: PortfolioSummary;
  "account-detail": AccountDetailResult;
  "holding-detail": HoldingDetailResult;
  "valuation-rates": ValuationRatesResult;
  "historical-rates": HistoricalRatesResult;
  "valuation-series": ValuationSeriesResult;
  "valuation-close-versions": ValuationCloseVersionsResult;
  "valuation-changes": ValuationChangesResult;
  "snapshot-history": SnapshotHistoryResult;
  "snapshot-detail": SnapshotDetailResult;
  "snapshot-diff": SnapshotDiffResult;
  "portfolio-history": PortfolioHistory;
  "asset-history": AssetHistoryResult;
  "asset-history-breakdown": AssetHistoryBreakdownResult;
  "asset-archive": AssetArchiveResult;
  "asset-directory": AssetDirectoryResult;
  "cash-flow": CashFlowResult;
  "cash-risk": CashRiskResult;
  health: HealthSummary;
  records: RecordsResult;
  "record-choices": RecordChoicesResult;
  "record-days": RecordDaysResult;
  "pending-drafts": PendingDraftsResult;
  record: RecordRow;
  "private-rows": PrivateRowsResult;
  "service-call": ServiceCallResult;
  "review-summary": ReviewSummary;
  "review-finance-detail": ReviewFinanceDetail;
  "review-body-detail": ReviewBodyDetail;
  "review-event-detail": ReviewEventDetail;
  "review-reading": ReviewReading;
};
export type QueryKind = keyof QueryResults;
export type PageRequest = { offset: number; limit: number };
export type Page<T> = PageRequest & { total: number; items: T[] };
export type Query =
  | {
      type: "valuation-rates";
      currency: ValuationRateCurrency;
      period: HoldingPeriod;
      rates: PageRequest;
      affected: PageRequest;
    }
  | { type: "historical-rates"; page: PageRequest }
  | {
      type: "valuation-series";
      security: string;
      period: HoldingPeriod;
      cursor: string | null;
      mode?: PriceMode;
    }
  | {
      type: "valuation-close-versions";
      security: string;
      group: ValuationCloseKey;
      page: PageRequest;
    }
  | { type: "valuation-changes"; security: string | null; page: PageRequest }
  | { type: "snapshot-diff"; before: string; after: string; page: PageRequest }
  | {
      type: "snapshot-history";
      range?: AssetRange;
      period: HoldingPeriod;
      page: PageRequest;
      gaps: PageRequest;
    }
  | { type: "snapshot-detail"; id: string; balances: PageRequest; holdings: PageRequest }
  | { type: "today-summary" }
  | { type: "spending"; from: string; to: string }
  | {
      type: "portfolio";
      currency?: CurrencyCode;
      order?: {
        field:
          | "value"
          | "gain"
          | "return"
          | "daily"
          | "price"
          | "quantity"
          | "unit-cost"
          | "cost"
          | "weight"
          | "dividends"
          | "lifetime";
        ascending: boolean;
      };
      accounts: PageRequest;
      holdings: PageRequest;
      debts: PageRequest;
    }
  | { type: "portfolio-history"; currency?: CurrencyCode; from: string; to: string }
  | {
      type: "asset-history";
      range?: AssetRange;
      currency?: CurrencyCode;
      period: AssetHistoryPeriod;
      page: PageRequest;
      gaps: PageRequest;
    }
  | {
      type: "asset-history-breakdown";
      range?: AssetRange;
      source?: "income" | "spending" | "holding" | "opening" | "adjustment";
      currency?: CurrencyCode;
      period: AssetHistoryPeriod;
      end: string;
      page: PageRequest;
    }
  | { type: "asset-directory"; currency: CurrencyCode; filter: AssetFilter; page: PageRequest }
  | { type: "cash-risk"; days: number }
  | {
      type: "cash-flow";
      event_day?: string;
      id: string;
      days: number;
      accounts: PageRequest;
      events: PageRequest;
      unassigned: PageRequest;
    }
  | { type: "asset-archive"; kind: AssetArchiveKind; page: PageRequest }
  | {
      type: "account-detail";
      id: string;
      period: HoldingPeriod;
      transactions: PageRequest;
      checks: PageRequest;
    }
  | {
      type: "holding-detail";
      currency?: CurrencyCode;
      id: string;
      period: HoldingPeriod;
      trades: PageRequest;
      prices: PageRequest;
    }
  | { type: "health"; from: string; to: string }
  | { type: "integration-status" }
  | { type: "review-summary"; selection: ReviewSelection }
  | { type: "review-body-detail"; selection: ReviewSelection; days: 30 | 90 }
  | { type: "review-event-detail"; selection: ReviewSelection; detail: ReviewEventRequest }
  | { type: "review-reading"; selection: ReviewSelection; page: PageRequest }
  | {
      type: "review-finance-detail";
      selection: ReviewSelection;
      kind: ReviewFinanceDetailKind;
      category?: string | null;
      page: PageRequest;
    }
  | {
      type: "records";
      from: string;
      to: string;
      kinds: RecordType[];
      search?: string | null;
      money?: RecordMoneyFilter;
      weights_only?: boolean;
      page: PageRequest;
    }
  | {
      type: "record-choices";
      from: string;
      to: string;
      field: "account" | "category";
      search?: string | null;
      page: PageRequest;
    }
  | {
      type: "record-days";
      from: string;
      to: string;
      kinds: RecordType[];
      search: string | null;
      money?: RecordMoneyFilter;
      weights_only: boolean;
    }
  | { type: "pending-drafts"; page: PageRequest }
  | { type: "record"; record: RecordRef }
  | {
      type: "private-rows";
      table: string;
      index: string | null;
      equals: Record<string, Json>;
      page: PageRequest;
      descending: boolean;
    }
  | {
      type: "service-call";
      provider: string;
      service: string;
      version: string;
      input: ServiceValues;
    };
// Record proposals use the native capture editor's wire contract.
/** Amounts are exact major-currency decimal strings; quantities and prices
 * are unscaled decimal strings, never read API's scaled integer values. */
export type MoneyProposal = {
  kind: "expense" | "income" | "transfer";
  currency: CurrencyCode;
  amount?: string | null;
  account?: string | null;
  other_account?: string | null;
  category?: string | null;
  time?: string | null;
  payee?: string;
  note?: string;
};
export type MealProposal = {
  title: string;
  foods: {
    name: string;
    grams: number;
    per_100g: {
      kcal: number;
      protein: number;
      carbs: number;
      fat: number;
      fiber?: number | null;
      sugars?: number | null;
      sat_fat?: number | null;
      sodium_mg?: number | null;
    };
    catalog_id?: string | null;
    confidence?: "high" | "medium" | "low";
  }[];
  /** Extension proposals never include recognition images. */
};
export type TradeProposal = {
  security: string;
  currency: CurrencyCode;
  fee?: string | null;
  cash?: string | null;
} & (
  | { kind: "opening" | "buy" | "sell"; quantity: string; unit_price: string; amount?: null }
  | { kind: "dividend"; amount: string; quantity?: null; unit_price?: null }
);
/** Only the payload matching kind is accepted by the existing capture editor. */
export type RecordProposal = { day: string } & (
  | { kind: "money"; money: MoneyProposal }
  | { kind: "meal"; meal: MealProposal; slot: "breakfast" | "lunch" | "dinner" | "snack" }
  | { kind: "weight"; weight_kg: number }
  | { kind: "trade"; trade: TradeProposal }
  | { kind: "balance"; balance: { account: string; actual: string } }
  | { kind: "price"; price: { security: string; currency: CurrencyCode; unit_price: string } }
  | { kind: "note"; note: string }
  | {
      kind: "account";
      account: {
        name: string;
        purpose: "cash" | "bank" | "wallet" | "brokerage" | "credit" | "loan";
        currency: CurrencyCode;
        opening: string | null;
      };
    }
  | { kind: "budget"; budget: { monthly: string | null } }
);
export type DraftKind = RecordProposal["kind"];
export type AssetQuestion =
  | { type: "change" | "liquidity" }
  | { type: "forecast"; id: string; day: string; days: number }
  | { type: "holding" | "reconcile" | "repayment"; id: string }
  | { type: "allocation"; dimension: PortfolioDimension };
export type Command =
  | { type: "valuation-action"; target: ValuationActionTarget }
  | {
      type: "asset-history-action";
      range?: AssetRange;
      currency?: CurrencyCode;
      target: AssetHistoryAction;
    }
  | { type: "today-action"; target: TodayAction }
  /** The shell's Settings page; tab providers only. */
  | { type: "open-settings" }
  | { type: "open-integration-credentials" }
  | { type: "run-integration"; task: string; input: Storage }
  | { type: "stop-integration" }
  | { type: "propose-records"; records: RecordProposal[] }
  | { type: "open-account"; id: string }
  | { type: "account-action"; id: string; target: AccountActionTarget }
  | { type: "open-holding"; id: string }
  | { type: "holding-action"; id: string; target: HoldingActionTarget }
  | { type: "open-page"; route: string; params: RouteParams }
  /** Order or drop a followed listing. Its prices and notes stay. */
  | { type: "watch-action"; id: string; target: "top" | "remove" }
  | { type: "ask-asset"; question: AssetQuestion; currency: CurrencyCode; from: string; to: string }
  | { type: "open-cash-plan"; key: string }
  | { type: "fund-account"; id: string; days: number }
  | { type: "open-asset-tool"; tool: AssetTool }
  | { type: "retry-portfolio-quotes" }
  | { type: "open-missing-portfolio-rate"; currency: "USD" | "HKD" }
  | { type: "open-review-dining"; selection: ReviewSelection }
  | { type: "open-review-day"; selection: ReviewSelection; day: string }
  | { type: "open-review-note"; selection: ReviewSelection; day: string }
  | { type: "review-reading"; selection: ReviewSelection; target: ReviewReadingTarget }
  | { type: "open-review-body"; selection: ReviewSelection; target: ReviewBodyTarget }
  | {
      type: "open-review-event";
      selection: ReviewSelection;
      event: ReviewEventRef;
      id: string;
      day: string;
    }
  | { type: "open-review-finance"; selection: ReviewSelection; target: ReviewFinanceTarget }
  | { type: "record-action"; record: RecordRef; action: RecordAction }
  | { type: "record-utility"; target: RecordUtilityTarget }
  | { type: "private-transaction"; operations: PrivateOperation[] };
export type AssetTool =
  | "buy-security"
  | "create-debt"
  | "refresh-quotes"
  | "new-entry"
  | "transfer"
  | "create-account"
  | "statement-import"
  | "watchlist"
  | "exchange-rates"
  | "asset-history"
  | "cash-flow"
  | "fixed-plans"
  | "asset-history-all";
