import type { Page } from "./commands";
import type { ReviewNetWorth } from "./review";
import type { CurrencyCode } from "./scope";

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
  currency: string;
  /** Null if unused. Without checked_day this is ledger movement, not a known opening plus activity. */
  balance_minor: string | null;
  kind: "asset" | "liability";
  purpose: AccountPurpose | null;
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
/** Exact native-currency ledger/check evidence scoped to the account route. */
export type AccountDetailResult = {
  day: string;
  account: PortfolioAccount;
  opening: { day: string; minor: string } | null;
  change_30d_minor: string | null;
  /** The trend's range; absent on hosts that only supply 30 days. */
  period?: HoldingPeriod;
  trend: { day: string; minor: string | null }[];
  can_backfill: boolean;
  transactions: Page<AccountTransactionRow>;
  checks: Page<AccountCheckRow>;
};
export type AccountActionTarget =
  | { type: "check-balance" | "backfill-opening" | "edit-account" | "record" }
  | { type: "open-transaction"; id: string; day: string };
export type PortfolioHolding = {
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
   * stale or first observations; absent on hosts before this field. */
  previous_close?: { day: string; price_scaled: string } | null;
  basis: "quote" | "cost";
  fx_day: string | null;
  fx_source: string | null;
};
export type HoldingPeriod = "week" | "month" | "quarter" | "year-to-date" | "year" | "all";
export type HoldingPrice = { day: string; price_scaled: string; source: string | null };
export type HoldingTradeKind = "opening" | "buy" | "sell" | "dividend";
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
  overlay: [string | null, [string, HoldingTradeKind] | null][];
  trend: HoldingPrice[];
  trades: Page<HoldingTrade>;
};
export type HoldingActionTarget =
  | { type: "explore-prices"; period: HoldingPeriod; cursor: string | null }
  | {
      type:
        | "record"
        | "alert"
        | "journal"
        | "edit-holding"
        | "update-price"
        | "bind-listing"
        | "price-history";
    }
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
export type ValuationCloseGroup = {
  key: ValuationCloseKey;
  latest: ValuationBar;
  version_count: number;
};
export type ValuationInstrument = {
  id: string;
  name: string;
  currency: CurrencyCode;
  symbol: string | null;
  market: string | null;
  recent: { day: string; price_scaled: string }[];
};
export type ValuationSecuritiesResult = { page: Page<ValuationInstrument> };
export type PriceMode = "line" | "day" | "week" | "month";
export type PricePeriod = HoldingPeriod | "half-year";
export type ValuationSample = HoldingPrice & {
  bucket: { first: string; sessions: number; partial: boolean } | null;
  previous: string | null;
  next: string | null;
  bar: ValuationBar | null;
  versions: number;
};
/** span=0 fits the line period. Candles use up to 60 consecutive calendar buckets; day is the last observed session.
 * Neighbours refer to the unsampled period, even outside a zoomed viewport. */
export type ValuationSeriesResult = {
  instrument: ValuationInstrument;
  period: PricePeriod;
  mode: PriceMode;
  refresh: ValuationRateStatus | null;
  has_bars: boolean;
  count: number;
  total: number;
  selected: string | null;
  points: ValuationSample[];
};
export type ValuationClosesResult = { security: string | null; page: Page<ValuationCloseGroup> };
export type ValuationCloseVersionsResult = {
  security: string | null;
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
export type ValuationChangesResult = { security: string | null; page: Page<ValuationChange> };
export type ValuationActionTarget =
  | { type: "refresh-prices" }
  | { type: "bind-listing" }
  | { type: "chart-mode"; mode: PriceMode }
  | { type: "edit-price"; day: string }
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
export type SnapshotHistoryResult = {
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
/** Complete CNY totals, independent of the paginated native-currency lists.
 * Missing currencies are excluded from aggregates and explicitly reported. */
export type PortfolioSummary = {
  day: string;
  currency: "CNY";
  net_minor: string;
  assets_minor: string;
  debt_minor: string;
  missing_currencies: string[];
  /** Native observations exist, even if missing FX prevents conversion. */
  has_values: boolean;
  cash_subtotal: PortfolioSubtotal;
  holdings_subtotal: PortfolioSubtotal;
  debt_subtotal: PortfolioSubtotal;
  allocation: PortfolioAllocationSummary;
  unrealized: { minor: string | null; unavailable_count: number };
  accounts: Page<PortfolioAccount>;
  holdings: Page<PortfolioHolding>;
  /** Watched securities without a position, up to 16; absent on earlier hosts. */
  watchlist?: PortfolioHolding[];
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
export type PortfolioAllocationDimension = "type" | "currency";
export type PortfolioAllocationType =
  | "holdings"
  | "bank"
  | "wallet"
  | "cash"
  | "brokerage"
  | "unclassified-cash";
export type PortfolioAllocationSlice = {
  key: PortfolioAllocationType | CurrencyCode;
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
};
export type PortfolioAllocationMember = {
  id: string;
  kind: "account" | "holding";
  name: string;
  currency: CurrencyCode;
  native_minor: string;
  cny_minor: string;
  at_cost: boolean;
};
export type PortfolioAllocationResult = {
  day: string;
  allocation: PortfolioAllocationSummary;
  dimension: PortfolioAllocationDimension;
  key: string | null;
  members: Page<PortfolioAllocationMember> | null;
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
  currency: "CNY";
  basis: "estimated";
  points: PortfolioHistoryPoint[];
};
/** `day`: yesterday to today (the overview's change since yesterday). */
export type AssetHistoryPeriod = HoldingPeriod | "comparison" | "day";
export type AssetHistoryGap = {
  kind: "missing-fx" | "unavailable";
  currency: string | null;
  from: string;
  to: string;
};
export type AssetHistoryResult = {
  day: string;
  period: AssetHistoryPeriod;
  from: string;
  to: string;
  first_record: string | null;
  points: Page<PortfolioHistoryPoint>;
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
  kind: "holding" | "opening" | "adjustment";
  id: string | null;
  name: string;
  day: string | null;
  minor: string;
};
export type AssetHistoryBreakdownResult = {
  performance: {
    net_flow_minor: string;
    profit_minor: string;
    twr_tenths: string;
    drawdown_tenths: string;
    xirr_tenths: string | null;
    series: [string, string[]][];
    comparisons: [string, string][];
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
  | { type: "refresh"; period: AssetHistoryPeriod }
  | {
      type: "historical-rate";
      period: AssetHistoryPeriod;
      currency: string;
      from: string;
      to: string;
    }
  | { type: "open-holding"; period: AssetHistoryPeriod; end: string; id: string }
  | { type: "open-transaction"; period: AssetHistoryPeriod; end: string; id: string; day: string }
  | { type: "snapshots" };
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
