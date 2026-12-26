import type { Page } from "./commands";
import type { ReviewNetWorth } from "./review";
import type { CurrencyCode } from "./scope";
import type { Suggestion } from "./services";

/** Optional readSuggestions result with publish-cash-plans and read-finance.
 * One confirmed CNY plan per key, advanced past all matched transactions. */
export type FixedKind = "income" | "expense" | "repayment";
export type CashPlan = {
  key: string;
  name: string;
  kind: FixedKind;
  account: string | null;
  debt?: string;
  first_minor?: string;
  end?: string;
  minor: string;
  due: string;
  cycle: number;
  anchor: number;
};
export type CashPublication = { suggestions: Suggestion[]; lead_days: number; plans: CashPlan[] };
export type CashProvider =
  | "missing"
  | "disabled"
  | "update"
  | "permission"
  | "pending"
  | "ready"
  | "failed"
  | "conflict";
export type CashPoint = { day: string; minor: string };
export type CashAccount = {
  id: string;
  name: string;
  currency: CurrencyCode;
  checked_day: string | null;
  opening_minor: string | null;
  reserved_minor: string;
  closing_minor: string | null;
  low: CashPoint | null;
  gap: CashPoint | null;
  count: number;
};
export type CashEventKind =
  | "income"
  | "expense"
  | "repayment"
  | "debt"
  | "card-purchase"
  | "unbilled";
export type CashEvent = {
  day: string;
  name: string;
  kind: CashEventKind;
  currency: CurrencyCode;
  minor: string | null;
  debt: string | null;
  plan_key: string | null;
};
export type CashRiskResult = { account: CashAccount | null };
export type CashFlowResult = {
  today: string;
  through: string;
  provider: CashProvider;
  selected: CashAccount | null;
  points: CashPoint[];
  accounts: Page<CashAccount>;
  events: Page<CashEvent>;
  unassigned: Page<CashEvent>;
};

// Read-only query results, produced by the owning native domain.
/** Exact ledger-derived CNY net expense totals, including signed refunds.
 * from/to are inclusive civil dates. The total and category_count include all
 * categories; the host returns at most 64 categories in descending net-spending order.
 */
export type SpendingSummary = {
  currency: "CNY";
  from: string;
  to: string;
  total_minor: string;
  category_count: number;
  categories: { name: string; minor: string }[];
};
export type PortfolioAccount = {
  id: string;
  name: string;
  currency: CurrencyCode;
  /** Null if unused. Without checked_day this is ledger movement, not a known opening plus activity. */
  balance_minor: string | null;
  kind: "asset" | "liability";
  purpose: AccountPurpose | null;
  card_plan?: boolean;
  archived: boolean;
  /** Latest explicit opening or balance check, including zero. */
  checked_day: string | null;
  fx_day: string | null;
  fx_source: string | null;
};
export type AccountPurpose = "cash" | "bank" | "wallet" | "brokerage" | "credit" | "loan";
export type AccountTransactionRow = {
  id: string;
  day: string;
  time: string;
  title: string;
  note: string;
  minor: string;
};
export type AccountCheckCorrection = { id: string; day: string; minor: string };
export type AccountCheckRow = {
  id: string;
  day: string;
  checked_at: string;
  actual_minor: string;
} & (
  | { status: "matched" | "unavailable"; correction: null }
  | { status: "adjusted"; correction: AccountCheckCorrection }
);
export type AccountPlan =
  | { type: "reserve"; minor: string }
  | {
      type: "repayment";
      due: string;
      statement: string | null;
      installments: number | null;
      funding: string | null;
      payment: { billed: string; paid: string; principal: string; interest: string } | null;
    };
/** Exact native-currency ledger/check evidence scoped to the account route. */
export type AccountDetailResult = {
  day: string;
  account: PortfolioAccount;
  plan?: AccountPlan;
  opening: { day: string; minor: string } | null;
  change_30d_minor: string | null;
  period: HoldingPeriod;
  trend: { day: string; minor: string | null }[];
  can_backfill: boolean;
  transactions: Page<AccountTransactionRow>;
  checks: Page<AccountCheckRow>;
};
export type AccountActionTarget =
  | {
      type:
        | "check-balance"
        | "backfill-opening"
        | "edit-account"
        | "record"
        | "transfer"
        | "manage-plan"
        | "plan-reminder";
    }
  | { type: "open-transaction"; id: string; day: string };
export type PortfolioHolding = {
  metrics?: {
    currency: CurrencyCode;
    value_minor: string | null;
    gain_minor: string | null;
    daily_minor: string | null;
    lifetime_minor: string | null;
    exchange_minor: string | null;
    fees_minor: string | null;
    average_scaled: string | null;
    quote_quantity_scaled?: string;
    adjusted_price_scaled?: string;
    dividends_minor: string;
    weight_tenths: number | null;
  };
  id: string;
  name: string;
  currency: string;
  quantity_scaled: string;
  cost_minor: string;
  value_minor: string;
  /** Native-currency observed unrealized gain/loss; null without usable quote. */
  unrealized_minor: string | null;
  /** Exact signed tenths of a percentage point; null without positive cost/useful quote. */
  unrealized_tenths: string | null;
  binding: { market: string; symbol: string; currency: CurrencyCode } | null;
  quote_day: string | null;
  price_scaled: string | null;
  quote_source: string | null;
  /** Close of the session before a current provider quote. Null for manual,
   * stale or first observations. */
  previous_close: { day: string; price_scaled: string } | null;
  basis: "quote" | "cost";
  fx_day: string | null;
  fx_source: string | null;
  /** The last 30 days of saved prices. */
  recent?: { day: string; price_scaled: string }[];
};
export type HoldingPeriod = "week" | "month" | "quarter" | "year-to-date" | "year" | "all";
export type HoldingPrice = { day: string; price_scaled: string; source: string | null };
export type HoldingTradeKind =
  | "opening"
  | "buy"
  | "sell"
  | "dividend"
  | "split"
  | "consolidation"
  | "bonus";
export type HoldingTrade = {
  id: string;
  day: string;
  time: string;
  kind: HoldingTradeKind;
  quantity_scaled: string;
  price_scaled: string;
  amount_minor: string;
  fee_minor: string;
  /** Opening acquisition cost, buy cash debit, or sale/dividend net proceeds after fees. */
  settlement_minor: string;
  cash_account: string | null;
};
/** Scoped native position, trade receipts and actual dated price observations. */
export type HoldingDetailResult = {
  day: string;
  holding: PortfolioHolding;
  average_price_scaled: string | null;
  realized_minor: string;
  dividends_minor: string;
  closed_at: string | null;
  realized_total_minor: string;
  quote_observation: {
    observed_at: string | null;
    previous_close: boolean;
    earlier: boolean;
  } | null;
  period: HoldingPeriod;
  from: string;
  to: string;
  prices: Page<HoldingPrice>;
  /** Days and kinds of the newest trades, for the whole price chart. */
  marks: HoldingMark[];
  trend: HoldingPrice[];
  trades: Page<HoldingTrade>;
};
export type HoldingMark = { day: string; kind: HoldingTradeKind };
export type HoldingActionTarget =
  | { type: "record"; kind: "buy" | "sell" }
  | { type: "alert" | "share-change" | "journal" | "edit-holding" | "bind-listing" }
  | { type: "update-price"; day: string }
  | { type: "chart-mode"; mode: PriceMode }
  | { type: "open-trade"; id: string; day: string }
  | { type: "refresh-prices"; period: HoldingPeriod };
export type ValuationRateCurrency = "USD" | "HKD";
export type ValuationRate = { day: string; rate_scaled: string; source: string };
export type ValuationRateStatus = {
  state: "loading" | "ready" | "empty" | "failed";
  failed_at: string | null;
};
export type ValuationRatesResult = {
  day: string;
  currency: ValuationRateCurrency;
  period: HoldingPeriod;
  from: string;
  to: string;
  current: {
    currency: ValuationRateCurrency;
    rate: ValuationRate | null;
    status: ValuationRateStatus | null;
  }[];
  history_status: ValuationRateStatus | null;
  rates: Page<ValuationRate>;
  trend: ValuationRate[];
  affected: Page<{ kind: "cash" | "debt" | "holding"; name: string }> | null;
};
export type HistoricalRateGap = { from: string; to: string };
/** Exact historical feature scope; opening and next are context, not period observations. */
export type HistoricalRatesResult = {
  currency: ValuationRateCurrency;
  from: string;
  to: string;
  opening: ValuationRate | null;
  missing: HistoricalRateGap | null;
  rates: Page<ValuationRate>;
  next: ValuationRate | null;
  status: ValuationRateStatus | null;
};
export type ValuationCloseKey = {
  market: string;
  symbol: string;
  currency: CurrencyCode;
  day: string;
};
export type ValuationBar = {
  provider: string;
  open_scaled: string;
  high_scaled: string;
  low_scaled: string;
  close_scaled: string;
  volume: string | null;
  fetched_at: string;
};
export type ValuationInstrument = {
  id: string;
  name: string;
  currency: CurrencyCode;
  symbol: string | null;
  market: string | null;
};
export type PriceMode = "line" | "day" | "week" | "month";
export type ValuationSample = HoldingPrice & {
  bucket: { first: string; sessions: number; partial: boolean } | null;
  previous: string | null;
  next: string | null;
  bar: ValuationBar | null;
  versions: number;
};
/** A line fits its period. Candles hold up to 240 consecutive calendar buckets around the cursor; day is the last observed session.
 * Neighbours refer to the unsampled period, even outside the loaded bars. */
export type ValuationSeriesResult = {
  instrument: ValuationInstrument;
  period: HoldingPeriod;
  mode: PriceMode;
  refresh: ValuationRateStatus | null;
  has_bars: boolean;
  count: number;
  total: number;
  points: ValuationSample[];
};
export type ValuationCloseVersionsResult = {
  security: string;
  group: ValuationCloseKey;
  page: Page<ValuationBar>;
};
export type ValuationChange = {
  id: string;
  kind: "rate" | "security";
  security: string | null;
  name: string;
  currency: CurrencyCode | null;
  day: string;
  received_at: string;
  value_scaled: string;
  source: string | null;
  symbol: string | null;
  previous_binding: boolean;
  baseline: boolean;
};
/** One security's price changes, or every exchange-rate change without one. */
export type ValuationChangesResult = { security: string | null; page: Page<ValuationChange> };
export type ValuationActionTarget =
  | { type: "edit-rate"; currency: ValuationRateCurrency; day: string }
  | { type: "retry-rate"; currency: ValuationRateCurrency }
  | { type: "refresh-rates"; currency: ValuationRateCurrency; period: HoldingPeriod }
  | { type: "edit-historical-rate"; day: string }
  | { type: "retry-historical-rate" };
/** Immutable captured valuations, separate from recalculated portfolio history. */
export type SnapshotPoint = { day: string; net_minor: string };
export type SnapshotGap = { day: string; missing_currencies: ValuationRateCurrency[] };
/** When missing_currencies is nonempty, net_minor is only the known CNY value. */
export type SnapshotSummary = SnapshotPoint & {
  id: string;
  captured_at: string;
  missing_currencies: ValuationRateCurrency[];
};
export type SnapshotDelta = {
  field: "balance" | "debt" | "value" | "quantity" | "cost" | "price" | "rate";
  name: string;
  currency: CurrencyCode;
  before: string | null;
  after: string | null;
};
export type SnapshotDiffResult = {
  before: SnapshotSummary;
  after: SnapshotSummary;
  page: Page<SnapshotDelta>;
};
export type SnapshotHistoryResult = {
  range?: AssetRange;
  day: string;
  period: HoldingPeriod;
  from: string;
  to: string;
  /** All recorded days, including partial observations. */
  days: number;
  /** Up to 90 actual complete dates, latest revision per recorded day. */
  trend: SnapshotPoint[];
  baseline: SnapshotPoint | null;
  latest: SnapshotPoint | null;
  change_minor: string | null;
  page: Page<SnapshotSummary>;
  /** Missing currencies on the latest revision of each affected day. */
  gaps: Page<SnapshotGap>;
};
export type SnapshotBalance = {
  name: string;
  currency: CurrencyCode;
  kind: "cash" | "debt";
  native_minor: string;
};
export type SnapshotHolding = {
  id: string;
  name: string;
  currency: CurrencyCode;
  quantity_scaled: string;
  cost_minor: string;
  value_minor: string;
  price_scaled: string | null;
  price_day: string | null;
  source: string;
};
export type SnapshotRate = {
  currency: CurrencyCode;
  day: string;
  rate_scaled: string;
  source: string;
};
export type SnapshotDetailResult = {
  summary: SnapshotSummary;
  assets_minor: string;
  debt_minor: string;
  balances: Page<SnapshotBalance>;
  holdings: Page<SnapshotHolding>;
  rates: SnapshotRate[];
};
/** Complete totals in the requested display currency, independent of the paginated native-currency lists.
 * Missing currencies are excluded from aggregates and explicitly reported. */
export type PortfolioSummary = {
  display_rates?: Record<string, { day: string; rate_scaled: string; source: string }>;
  day: string;
  currency: CurrencyCode;
  net_minor: string;
  assets_minor: string;
  debt_minor: string;
  missing_currencies: string[];
  /** Native observations exist, even if missing FX prevents conversion. */
  has_values: boolean;
  unchecked_count: number;
  cost_count: number;
  earlier_count: number;
  stale_rates?: ValuationRateCurrency[];
  liquidity?: {
    single_reserve: string | null;
    single_repayment: { name: string; day: string } | null;
    has_breakdown: boolean;
    cash_minor: string | null;
    reserved_minor: string | null;
    upcoming_minor: string | null;
    available_minor: string | null;
  };
  cash_subtotal: PortfolioSubtotal;
  holdings_subtotal: PortfolioSubtotal;
  debt_subtotal: PortfolioSubtotal;
  allocation: PortfolioAllocationSummary;
  unrealized: { minor: string | null; unavailable_count: number };
  accounts: Page<PortfolioAccount>;
  holdings: Page<PortfolioHolding>;
  /** Watched securities without a position, up to 16. */
  watchlist: PortfolioHolding[];
  debts: Page<PortfolioAccount>;
  archived_account_count: number;
  closed_holding_count: number;
  quote_refresh: "idle" | "loading" | "failed";
  comparison: {
    from: string;
    to: string;
    start_minor: string;
    end_minor: string;
    change_minor: string;
  } | null;
};
export type PortfolioSubtotal = { minor: string | null; missing_currencies: string[] };
export type PortfolioAllocationType =
  | "holdings"
  | "bank"
  | "wallet"
  | "cash"
  | "brokerage"
  | "unclassified-cash";
export type PortfolioAllocationSlice = {
  key: string;
  minor: string;
  share_tenths: number;
  member_count: number;
};
/** Positive convertible assets only. Debt and negative asset balances excluded. */
export type PortfolioAllocationSummary = {
  total_minor: string;
  debt_minor: string;
  excluded_currencies: string[];
  negative_asset_accounts: number;
  /** Excluded negative asset balances, summed in native minor units by currency. */
  negative_balances: Record<string, string>;
  by_type: PortfolioAllocationSlice[];
  by_currency: PortfolioAllocationSlice[];
  by_market?: PortfolioAllocationSlice[];
  by_member?: PortfolioAllocationSlice[];
};
export type PortfolioDimension = "market" | "member" | "type" | "currency";
export type AssetFilter =
  | {
      type: "allocation";
      investments: boolean;
      group?: { dimension: PortfolioDimension; key: string };
    }
  | { type: "search"; term: string }
  | { type: "checks" | "commitments" };
export type AssetDirectoryRow = {
  kind: "account" | "holding" | "rate";
  id: string;
  name: string;
  currency: CurrencyCode;
  minor: string | null;
  day: string | null;
  issue:
    | "movement"
    | "unpriced"
    | "earlier"
    | "missing-rate"
    | "earlier-rate"
    | "archived"
    | "closed"
    | "watch"
    | "reserve"
    | "repayment"
    | "unknown"
    | null;
};
export type AssetDirectoryResult = {
  currency: CurrencyCode;
  day: string;
  allocation: PortfolioAllocationSummary | null;
  page: Page<AssetDirectoryRow>;
};
export type PortfolioHistoryPoint = {
  day: string;
  net_minor: string | null;
  missing_currencies: string[];
  status: "complete" | "missing-fx" | "unavailable";
};
/** Estimated daily valuation, not an immutable net value snapshot. */
export type PortfolioHistory = {
  from: string;
  to: string;
  currency: CurrencyCode;
  basis: "estimated";
  points: PortfolioHistoryPoint[];
};
/** `day`: yesterday to today (the overview's change since yesterday). */
export type AssetRange = { from: string; to: string };
export type AssetHistoryPeriod = HoldingPeriod | "comparison" | "day";
export type AssetHistoryGap = {
  kind: "missing-fx" | "unavailable";
  currency: string | null;
  from: string;
  to: string;
};
export type AssetHistoryResult = {
  currency: CurrencyCode;
  day: string;
  period: AssetHistoryPeriod;
  from: string;
  to: string;
  first_record: string | null;
  points: Page<PortfolioHistoryPoint>;
  /** Up to 90 complete closes. Keep intervening null observations as line breaks. */
  trend: PortfolioHistoryPoint[];
  /** Exact, possibly incomplete, observation for the history-at cursor. */
  cursor?: PortfolioHistoryPoint;
  baseline: PortfolioHistoryPoint | null;
  latest: PortfolioHistoryPoint | null;
  change_minor: string | null;
  complete_days: number;
  gaps: Page<AssetHistoryGap>;
};
export type AssetHistoryDetail = {
  kind: "holding" | "opening" | "adjustment" | "income" | "spending";
  id: string | null;
  name: string;
  day: string | null;
  minor: string;
};
/** Display name, exact value and stable security ID. */
export type PerformanceMetric = [string, string, string];
export type AssetHistoryBreakdownResult = {
  exchange_currencies?: string[];
  currency: CurrencyCode;
  events?: Record<
    string,
    ("opening" | "adjustment" | "trade" | "dividend" | "income" | "spending")[]
  >;
  performance: {
    net_flow_minor: string;
    profit_minor: string;
    twr_tenths: string;
    contributors: PerformanceMetric[];
    closing_minor: string;
    largest: PerformanceMetric[];
    daily: {
      day: string;
      profit_minor: string;
      leaders: PerformanceMetric[];
      traded: boolean;
    }[];
    drawdown_tenths: string;
    xirr_tenths: string | null;
    series: [string, string[]][];
    comparisons: PerformanceMetric[];
  } | null;
  from: string;
  to: string;
  status: "complete" | "missing-fx" | "unavailable" | "opening";
  missing_currencies: string[];
  start_minor: string | null;
  end_minor: string | null;
  change_minor: string | null;
  contributions: Extract<ReviewNetWorth, { status: "complete" }>["contributions"] | null;
  details: Page<AssetHistoryDetail>;
};
export type AssetHistoryAction =
  | { type: "open-day"; period: AssetHistoryPeriod; end: string; day: string }
  | { type: "exchange-rate"; period: AssetHistoryPeriod; end: string; currency: string }
  | { type: "refresh"; period: AssetHistoryPeriod }
  | {
      type: "historical-rate";
      period: AssetHistoryPeriod;
      currency: string;
      from: string;
      to: string;
    }
  | { type: "open-holding"; period: AssetHistoryPeriod; end: string; id: string }
  | { type: "open-transaction"; period: AssetHistoryPeriod; end: string; id: string; day: string };
export type AssetHistoryActionTarget = AssetHistoryAction;
export type AssetArchiveKind = "archived-accounts" | "closed-holdings";
export type AssetArchiveRow =
  | {
      type: "account";
      id: string;
      name: string;
      currency: string;
      balance_minor: string | null;
      kind: "asset" | "liability";
      purpose: string;
    }
  | { type: "holding"; id: string; name: string; currency: string; closed_at: string };
export type AssetArchiveResult = { kind: AssetArchiveKind; page: Page<AssetArchiveRow> };
