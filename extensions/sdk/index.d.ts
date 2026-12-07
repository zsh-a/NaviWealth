/**
 * NaviWealth extension API v2.
 *
 * These ambient declarations mirror the validated Rust wire contract. The
 * sandbox has no browser, Node, NSH runtime, or writable host handles.
 */
declare namespace NaviExtension {
  type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
  type Scalar = boolean | number | string;
  type CurrencyCode = "CNY" | "HKD" | "USD";
  type Storage = Record<string, Json>;
  /** Bounded transient state, owned by the current view mount. */
  type State = Record<string, Json>;
  type RouteParams = Record<string, string | number | boolean>;
  type RouteParamKind = "text" | "integer" | "boolean" | "day";
  type FeatureRoute = { id: string; title: string; params: Record<string, RouteParamKind> };
  // Permissions and view mounts.
  type Permission =
    | "read-finance"
    | "publish-facts"
    | "write-events"
    | "read-health"
    | "read-health-series"
    | "read-health-records"
    | "import-file"
    | "read-holdings"
    | "model-calls"
    | "import-hook"
    | "enrich-statement"
    | "assistant-tools"
    | "propose-records"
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
  type Slot =
    | "today-cards"
    | "today-suggestions"
    | "review-sections"
    | "account-details"
    | "holding-details"
    | "record-details"
    | "settings"
    | "extension-page";
  type PageTab = "today" | "records" | "assets" | "review";
  type Scope =
    | { type: "today" | "settings" | "page" }
    | { type: "tab"; tab: PageTab }
    | { type: "feature"; route: string; params: RouteParams }
    | { type: "review"; from: string; to: string }
    | { type: "account" | "record" | "holding" | "meal"; id?: string }
    | { type: "body" | "garmin"; day?: string }
    | { type: "event"; owner?: string; id?: string };
  /** Samples supply the complete mount identity; the API redacts it when unreadable. */
  type InputScope =
    | { type: "today" | "settings" | "page" }
    | { type: "tab"; tab: PageTab }
    | { type: "feature"; route: string; params: RouteParams }
    | { type: "review"; from: string; to: string }
    | { type: "account" | "record" | "holding" | "meal"; id: string }
    | { type: "body" | "garmin"; day: string }
    | { type: "event"; owner: string; id: string };
  // Granted snapshot projections.
  /** CNY income/spending in exact fen; negative means spending. */
  interface Txn {
    day: string;
    payee: string;
    minor: number;
    account?: string;
    id?: string;
  }
  interface Holding {
    id: string;
    name: string;
    currency: string;
    quantity_scaled: string;
    cost_minor: string;
    value_minor: string | null;
    quote_day: string | null;
    price_scaled: string | null;
  }
  type ValueSpec =
    | { type: "occurrence" | "scale" }
    | { type: "quantity"; unit: string; step: number }
    | { type: "duration"; step_minutes: number };
  type EventValue =
    | { type: "occurrence" }
    | { type: "quantity" | "scale" | "duration"; value: number };
  interface RecordKind {
    id: string;
    name: string;
    value: ValueSpec;
    pinned?: boolean;
  }
  interface Event {
    extension_id: string;
    kind_id: string;
    day: string;
    at_ms: number;
    value: EventValue;
  }
  type HealthSeriesKind = "nutrition" | "weight" | "body" | "garmin";
  type HealthRecordKind = "meal" | "body" | "garmin";
  /** Inclusive local calendar days: 1 means today, up to 366. */
  interface HealthSpec {
    days: number;
    series: HealthSeriesKind[];
  }
  interface HealthRecordSpec {
    days: number;
    kinds: HealthRecordKind[];
  }
  interface NutritionDay {
    day: string;
    meals: number;
    kcal: number;
    protein_g: number;
    carbs_g: number;
    fat_g: number;
  }
  interface WeightDay {
    day: string;
    kg: number;
  }
  interface BodyDay {
    day: string;
    body_fat_percent: number;
    muscle_percent: number;
    water_percent: number;
  }
  interface GarminDayInput {
    day: string;
    sleep_seconds?: number;
    sleep_score?: number;
    resting_hr?: number;
    hrv_ms?: number;
    body_battery_high?: number;
    steps?: number;
    stress_avg?: number;
    burned_kcal?: number;
  }
  /** Only declared series are present; unmeasured days and fields are absent. */
  interface HealthInput {
    nutrition?: readonly Readonly<NutritionDay>[];
    weight?: readonly Readonly<WeightDay>[];
    body?: readonly Readonly<BodyDay>[];
    garmin?: readonly Readonly<GarminDayInput>[];
  }
  interface MealFoodInput {
    name: string;
    grams: number;
    kcal: number;
    protein_g: number;
    carbs_g: number;
    fat_g: number;
  }
  type RecordInput =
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
    | { type: "garmin"; summary: Readonly<GarminDayInput> }
    | {
        type: "event";
        id: string;
        owner: string;
        day: string;
        at_ms: number;
        kind: Readonly<RecordKind>;
        value: Readonly<EventValue>;
      };
  type FactUnit = "count" | "cny_minor" | "milligrams" | "milligrams_per_cup";
  interface Fact {
    id: string;
    label: string;
    value: number;
    unit?: FactUnit;
  }
  // Host interactions and capability requests.
  /** A foreground turn: an exact owner-selected action or a host query result.
   * An initial render has no event. Query replies are delivered to the same entry.
   */
  type QueryResults = {
    spending: SpendingSummary;
    "today-summary": TodaySummary;
    portfolio: PortfolioSummary;
    "portfolio-allocation": PortfolioAllocationResult;
    "account-detail": AccountDetailResult;
    "holding-detail": HoldingDetailResult;
    "valuation-rates": ValuationRatesResult;
    "historical-rates": HistoricalRatesResult;
    "valuation-closes": ValuationClosesResult;
    "valuation-close-versions": ValuationCloseVersionsResult;
    "valuation-changes": ValuationChangesResult;
    "snapshot-history": SnapshotHistoryResult;
    "snapshot-detail": SnapshotDetailResult;
    "portfolio-history": PortfolioHistory;
    "asset-history": AssetHistoryResult;
    "asset-history-breakdown": AssetHistoryBreakdownResult;
    "asset-archive": AssetArchiveResult;
    health: HealthSummary;
    records: RecordsResult;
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
  type QueryKind = keyof QueryResults;
  type QueryResult = {
    [Kind in QueryKind]: {
      type: "query-result";
      id: string;
      query: Kind;
      value: QueryResults[Kind];
    };
  }[QueryKind];
  type ModelResult = {
    type: "model-result";
    id: string;
    task: string;
    value: ModelValues;
  };
  type FileResult = {
    type: "file-result";
    id: string;
    task: string;
    file: PickedTextFile;
  };
  type SourceResult = {
    type: "source-result";
    id: string;
    task: string;
    value: PublicSearchResult;
  };
  type Interaction =
    | { type: "action"; id: string; payload?: Json }
    | QueryResult
    | ModelResult
    | FileResult
    | SourceResult;
  type PageRequest = { offset: number; limit: number };
  type Page<T> = PageRequest & { total: number; items: T[] };
  type Query =
    | {
        type: "valuation-rates";
        currency: ValuationRateCurrency;
        period: HoldingPeriod;
        rates: PageRequest;
        affected: PageRequest;
      }
    | { type: "historical-rates"; page: PageRequest }
    | { type: "valuation-closes"; security: string | null; page: PageRequest }
    | {
        type: "valuation-close-versions";
        security: string | null;
        group: ValuationCloseKey;
        page: PageRequest;
      }
    | { type: "valuation-changes"; security: string | null; page: PageRequest }
    | { type: "snapshot-history"; period: HoldingPeriod; page: PageRequest; gaps: PageRequest }
    | { type: "snapshot-detail"; id: string; balances: PageRequest; holdings: PageRequest }
    | { type: "today-summary" }
    | { type: "spending"; from: string; to: string }
    | { type: "portfolio"; accounts: PageRequest; holdings: PageRequest; debts: PageRequest }
    | {
        type: "portfolio-allocation";
        dimension: PortfolioAllocationDimension;
        key: string | null;
        page: PageRequest;
      }
    | { type: "portfolio-history"; from: string; to: string }
    | { type: "asset-history"; period: AssetHistoryPeriod; page: PageRequest; gaps: PageRequest }
    | {
        type: "asset-history-breakdown";
        period: AssetHistoryPeriod;
        end: string;
        page: PageRequest;
      }
    | { type: "asset-archive"; kind: AssetArchiveKind; page: PageRequest }
    | { type: "account-detail"; id: string; transactions: PageRequest; checks: PageRequest }
    | {
        type: "holding-detail";
        id: string;
        period: HoldingPeriod;
        trades: PageRequest;
        prices: PageRequest;
      }
    | { type: "health"; from: string; to: string }
    | { type: "review-summary"; selection: ReviewSelection }
    | { type: "review-body-detail"; selection: ReviewSelection; days: 30 | 90 }
    | { type: "review-event-detail"; selection: ReviewSelection; detail: ReviewEventRequest }
    | { type: "review-reading"; selection: ReviewSelection; page: PageRequest }
    | {
        type: "review-finance-detail";
        selection: ReviewSelection;
        kind: ReviewFinanceDetailKind;
        page: PageRequest;
      }
    | {
        type: "records";
        from: string;
        to: string;
        kinds: RecordType[];
        search?: string | null;
        weights_only?: boolean;
        page: PageRequest;
      }
    | {
        type: "record-days";
        from: string;
        to: string;
        kinds: RecordType[];
        search: string | null;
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
  type MoneyProposal = {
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
  type MealProposal = {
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
    source_image?: null;
  };
  type TradeProposal = {
    security: string;
    currency: CurrencyCode;
    fee?: string | null;
    cash?: string | null;
  } & (
    | { kind: "opening" | "buy" | "sell"; quantity: string; unit_price: string; amount?: null }
    | { kind: "dividend"; amount: string; quantity?: null; unit_price?: null }
  );
  /** Only the payload matching kind is accepted by the existing capture editor. */
  type RecordProposal = { day: string } & (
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
  type DraftKind = RecordProposal["kind"];
  type Command =
    | { type: "valuation-action"; target: ValuationActionTarget }
    | { type: "asset-history-action"; target: AssetHistoryAction }
    | { type: "today-action"; target: TodayAction }
    | { type: "propose-records"; records: RecordProposal[] }
    | { type: "open-account"; id: string }
    | { type: "account-action"; id: string; target: AccountActionTarget }
    | { type: "open-holding"; id: string }
    | { type: "holding-action"; id: string; target: HoldingActionTarget }
    | { type: "open-page"; route: string; params: RouteParams }
    | { type: "open-asset-tool"; tool: AssetTool }
    | { type: "retry-portfolio-quotes" }
    | { type: "open-missing-portfolio-rate"; currency: "USD" | "HKD" }
    | { type: "open-review"; selection: ReviewSelection; area: ReviewArea }
    | { type: "open-review-category"; selection: ReviewSelection; category: string }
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
  type AssetTool =
    | "new-entry"
    | "statement-import"
    | "archived-accounts"
    | "closed-holdings"
    | "prices-and-rates"
    | "asset-history"
    | "asset-snapshots";
  /** Requests executed by the host after permission and scope validation.
   * A record draft requires a declared kind, a direct owner action and ordinary confirmation.
   */
  type Effect =
    | { type: "query"; id: string; query: Query }
    | { type: "command"; command: Command }
    | { type: "model"; id: string; task: string; input: ModelValues }
    | { type: "file"; id: string; task: string }
    | { type: "source"; id: string; task: string; input: PublicSearchInput };
  type ReviewSelection = { period: "week" | "month"; back: number; currency: CurrencyCode };
  type ReviewArea = "finance" | "body" | "events" | "notes" | "reading";
  type ReviewSection = "finance" | "health" | "events" | "notes";
  type ReviewReadSpec = {
    max_back: number;
    sections: ReviewSection[];
    finance_details?: boolean;
    health_details?: boolean;
    event_details?: boolean;
    event_associations?: boolean;
    reading_details?: boolean;
  };
  type ReviewSpan = { from: string; to: string };
  type ReviewCategory = {
    account: string;
    name: string;
    current_minor: string;
    previous_minor: string;
  };
  type ReviewFlow = {
    current_minor: string;
    current_records: number;
    previous_minor: string;
    previous_records: number;
    category_count: number;
    categories: ReviewCategory[];
  };
  type ReviewNetWorth =
    | { status: "no-records" | "unavailable" }
    | { status: "missing-rates"; currencies: CurrencyCode[] }
    | {
        status: "complete";
        start_minor: string;
        end_minor: string;
        change_minor: string;
        contributions: {
          income_minor: string;
          spending_minor: string;
          investment_minor: string;
          openings_minor: string;
          adjustments_minor: string;
          exchange_minor: string;
        };
      };
  type ReviewCashFlowBucket = { label: string; minor: string; count: number };
  type ReviewCashFlow =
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
  type ReviewFinanceDetailKind =
    | "spending-categories"
    | "income-categories"
    | "investment"
    | "openings"
    | "adjustments"
    | "income-records"
    | "spending-records";
  type ReviewFinanceTransactionKind =
    | "income-records"
    | "spending-records"
    | "openings"
    | "adjustments";
  type ReviewFinanceDetailStatus = "complete" | "no-records" | "missing-rates" | "unavailable";
  type ReviewFinanceDetailRow =
    | ({ type: "category"; current_present: boolean; previous_present: boolean } & ReviewCategory)
    | { type: "holding"; id: string | null; name: string; minor: string }
    | {
        type: "transaction";
        id: string;
        day: string;
        title: string;
        minor: string;
        currency: CurrencyCode;
      };
  type ReviewFinanceDetail = {
    selection: ReviewSelection;
    current: ReviewSpan;
    previous: ReviewSpan;
    previous_full: ReviewSpan;
    kind: ReviewFinanceDetailKind;
    status: ReviewFinanceDetailStatus;
    page: Page<ReviewFinanceDetailRow>;
  };
  type ReviewFinanceTarget =
    | { type: "budget" | "spending" | "trend" }
    | { type: "exchange-rate"; currency: "HKD" | "USD" }
    | { type: "holding"; id: string }
    | {
        type: "transaction";
        kind: ReviewFinanceTransactionKind;
        id: string;
        day: string;
        currency: CurrencyCode;
      };
  type ReviewFinance = {
    spending: ReviewFlow;
    income: ReviewFlow;
    budget_minor: string | null;
    net_worth: ReviewNetWorth;
    cash_flow: ReviewCashFlow | null;
  };
  type ReviewRecovery = {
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
  type ReviewHealthStats = {
    logged_days: number;
    average: { kcal: number; protein_g: number; carbs_g: number; fat_g: number } | null;
    weight_days: number;
    weight_change_kg: number | null;
    recovery: ReviewRecovery;
  };
  type ReviewDay = { day: string; kcal: number | null; weight_kg: number | null };
  type ReviewHealth = {
    current: ReviewHealthStats;
    previous: ReviewHealthStats;
    daily: ReviewDay[];
    garmin_connected: boolean;
    garmin_covered: boolean;
    goal_kcal: number | null;
  };
  type ReviewWeightTrend = {
    from: string;
    to: string;
    latest: { day: string; kg: number } | null;
    goal_kg: number | null;
    change_kg: number | null;
    goal_delta_kg: number | null;
    points: { day: string; kg: number | null; trend_kg: number | null }[];
    fat: { day: string; algorithm: number; label: string; percent: number }[];
  };
  type ReviewGarminCounts = Record<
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
  type ReviewGarminState =
    | { status: "idle" }
    | { status: "syncing"; progress: { completed: number; total: number } | null }
    | { status: "failed"; reason: "key-rejected" | "rate-limited" | "network" | "unreadable" };
  type ReviewBodyDetail = {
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
  type ReviewBodyTarget =
    | { type: "sync-garmin" | "garmin-settings" | "calorie-goal" | "body-profile" }
    | { type: "weight-day"; day: string };
  type ReviewEvent = {
    owner: string;
    owner_name: string;
    name: string;
    kind: string;
    unit: string;
    current: string;
    previous: string;
    daily: string[];
  };
  type ReviewEventRef = { owner: string; kind: string };
  type ReviewEventKindRow = {
    event: ReviewEvent;
    value: ValueSpec;
    pinned: boolean;
    archived: boolean;
  };
  type ReviewEventRecord = {
    id: string;
    day: string;
    time: string;
    owner_name: string;
    name: string;
    value: EventValue;
  };
  type ReviewSleepAssociation =
    | {
        status: "complete";
        logged_days: number;
        other_days: number;
        logged_minutes: number;
        other_minutes: number;
      }
    | { status: "insufficient"; logged_days: number; other_days: number };
  type ReviewEventRequest =
    | { type: "kinds"; page: PageRequest }
    | { type: "records"; event: ReviewEventRef; day: string | null; page: PageRequest }
    | { type: "sleep-association"; event: ReviewEventRef };
  type ReviewEventDetail = {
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
  type ReviewReadingFollowUpKind = "highlight" | "question";
  type ReviewReadingRow =
    | { type: "text"; role: "body" | "highlight" | "note"; text: string }
    | { type: "fact"; id: string; label: string; value: string }
    | { type: "follow-up"; kind: ReviewReadingFollowUpKind; index: number; question: string };
  type ReviewReadingStatus =
    | { status: "empty" | "in-progress" | "preparing" | "idle" | "running" }
    | { status: "failed"; title: string; detail: string; code: string; setup: boolean }
    | { status: "done"; by: string; page: Page<ReviewReadingRow> };
  /** Host-filled, paged reading; no direct model access or raw record disclosure. */
  type ReviewReading = {
    selection: ReviewSelection;
    current: ReviewSpan;
    previous: ReviewSpan;
    previous_full: ReviewSpan;
    status: ReviewReadingStatus;
  };
  type ReviewReadingTarget =
    | { type: "generate" | "stop" | "model-settings" }
    | { type: "fact"; id: string }
    | { type: "follow-up"; kind: ReviewReadingFollowUpKind; index: number }
    | { type: "ask"; question: string };
  type ReviewEvents = { total: number; items: ReviewEvent[] };
  type ReviewNotes = { items: { day: string; text: string }[] };
  /** Selected period's exact native summary. Undeclared sections are null. */
  type ReviewSummary = {
    selection: ReviewSelection;
    current: ReviewSpan;
    /** Comparable elapsed finance period. */
    previous: ReviewSpan;
    /** Full prior calendar period for health and events. */
    previous_full: ReviewSpan;
    finance: ReviewFinance | null;
    health: ReviewHealth | null;
    events: ReviewEvents | null;
    notes: ReviewNotes | null;
  };
  type TodayAction =
    | "new-entry"
    | "records"
    | "spending"
    | "calorie-goal"
    | "body"
    | "log-weight"
    | "garmin"
    | "sync-garmin"
    | "garmin-settings"
    | "review"
    | "settings"
    | "scale";
  /** Native selected-day overview. Absent observations are explicit nulls. */
  type TodaySummary = {
    day: string;
    first_use: boolean;
    pending_count: number;
    pending_names: string[];
    review_ready: boolean;
    account_ready: boolean;
    scale_available: boolean;
    ledger_present: boolean;
    spending: { currency: CurrencyCode; minor: string }[];
    nutrition: {
      meals: number;
      kcal: number;
      protein_g: number;
      carbs_g: number;
      fat_g: number;
    } | null;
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
      summary: GarminDayInput | null;
      last_sync_day: string | null;
    };
  };
  // Read-only query results, produced by the owning native domain.
  /** Exact ledger-derived CNY net expense totals, including signed refunds.
   * from/to are inclusive civil dates. The total and category_count include all
   * categories; the host returns at most 64 categories in descending net-spending order.
   */
  type SpendingSummary = {
    currency: "CNY";
    from: string;
    to: string;
    total_minor: string;
    category_count: number;
    categories: { name: string; minor: string }[];
  };
  type PortfolioAccount = {
    id: string;
    name: string;
    currency: string;
    /** Null when there is no observed balance; not zero. */
    balance_minor: string | null;
    kind: "asset" | "liability";
    archived: boolean;
    checked_day: string | null;
    fx_day: string | null;
    fx_source: string | null;
  };
  type AccountPurpose = "cash" | "bank" | "wallet" | "brokerage" | "credit" | "loan";
  type AccountTransactionRow = {
    id: string;
    day: string;
    time: string;
    title: string;
    note: string;
    minor: string;
  };
  type AccountCheckCorrection = { id: string; day: string; minor: string };
  type AccountCheckRow = {
    id: string;
    day: string;
    checked_at: string;
    actual_minor: string;
  } & (
    | { status: "matched" | "unavailable"; correction: null }
    | { status: "adjusted"; correction: AccountCheckCorrection }
  );
  /** Exact native-currency ledger/check evidence scoped to the account route. */
  type AccountDetailResult = {
    day: string;
    account: PortfolioAccount;
    purpose: AccountPurpose | null;
    opening: { day: string; minor: string } | null;
    change_30d_minor: string | null;
    trend: { day: string; minor: string | null }[];
    can_backfill: boolean;
    transactions: Page<AccountTransactionRow>;
    checks: Page<AccountCheckRow>;
  };
  type AccountActionTarget =
    | { type: "check-balance" | "backfill-opening" | "edit-account" | "record" }
    | { type: "open-transaction"; id: string; day: string };
  type PortfolioHolding = {
    id: string;
    name: string;
    currency: string;
    quantity_scaled: string;
    cost_minor: string;
    value_minor: string;
    /** Native-currency observed unrealized gain/loss; null without usable quote. */
    unrealized_minor: string | null;
    quote_day: string | null;
    price_scaled: string | null;
    quote_source: string | null;
    basis: "quote" | "cost";
    fx_day: string | null;
    fx_source: string | null;
  };
  type HoldingPeriod = "week" | "month" | "quarter" | "year-to-date" | "year" | "all";
  type HoldingPrice = { day: string; price_scaled: string; source: string | null };
  type HoldingTradeKind = "opening" | "buy" | "sell" | "dividend";
  type HoldingTrade = {
    id: string;
    day: string;
    time: string;
    kind: HoldingTradeKind;
    quantity_scaled: string;
    price_scaled: string;
    amount_minor: string;
    fee_minor: string;
    cash_account: string | null;
  };
  /** Scoped native position, trade receipts and actual dated price observations. */
  type HoldingDetailResult = {
    day: string;
    holding: PortfolioHolding;
    average_price_scaled: string | null;
    realized_minor: string;
    dividends_minor: string;
    closed_at: string | null;
    realized_total_minor: string;
    /** Exact signed tenths of a percentage point; null without positive cost/useful quote. */
    unrealized_tenths: string | null;
    binding: { market: string; symbol: string; currency: CurrencyCode } | null;
    quote_observation: {
      observed_at: string | null;
      previous_close: boolean;
      earlier: boolean;
    } | null;
    period: HoldingPeriod;
    from: string;
    to: string;
    prices: Page<HoldingPrice>;
    trend: HoldingPrice[];
    trades: Page<HoldingTrade>;
  };
  type HoldingActionTarget =
    | {
        type: "record" | "edit-holding" | "update-price" | "bind-listing" | "price-history";
      }
    | { type: "open-trade"; id: string; day: string }
    | { type: "refresh-prices"; period: HoldingPeriod };
  type ValuationRateCurrency = "USD" | "HKD";
  type ValuationRate = { day: string; rate_scaled: string; source: string };
  type ValuationRateStatus = {
    state: "loading" | "ready" | "empty" | "failed";
    failed_at: string | null;
  };
  type ValuationRatesResult = {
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
  type HistoricalRateGap = { from: string; to: string };
  /** Exact historical feature scope; opening and next are context, not period observations. */
  type HistoricalRatesResult = {
    currency: ValuationRateCurrency;
    from: string;
    to: string;
    opening: ValuationRate | null;
    missing: HistoricalRateGap | null;
    rates: Page<ValuationRate>;
    next: ValuationRate | null;
    status: ValuationRateStatus | null;
  };
  type ValuationCloseKey = { market: string; symbol: string; currency: CurrencyCode; day: string };
  type ValuationBar = {
    provider: string;
    open_scaled: string;
    high_scaled: string;
    low_scaled: string;
    close_scaled: string;
    volume: string | null;
    fetched_at: string;
  };
  type ValuationCloseGroup = {
    key: ValuationCloseKey;
    latest: ValuationBar;
    version_count: number;
  };
  type ValuationClosesResult = { security: string | null; page: Page<ValuationCloseGroup> };
  type ValuationCloseVersionsResult = {
    security: string | null;
    group: ValuationCloseKey;
    page: Page<ValuationBar>;
  };
  type ValuationChange = {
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
  type ValuationChangesResult = { security: string | null; page: Page<ValuationChange> };
  type ValuationActionTarget =
    | { type: "edit-rate"; currency: ValuationRateCurrency; day: string }
    | { type: "retry-rate"; currency: ValuationRateCurrency }
    | { type: "refresh-rates"; currency: ValuationRateCurrency; period: HoldingPeriod }
    | { type: "edit-historical-rate"; day: string }
    | { type: "retry-historical-rate" };
  /** Immutable captured valuations, separate from recalculated portfolio history. */
  type SnapshotPoint = { day: string; net_minor: string };
  type SnapshotGap = { day: string; missing_currencies: ValuationRateCurrency[] };
  /** When missing_currencies is nonempty, net_minor is only the known CNY value. */
  type SnapshotSummary = SnapshotPoint & {
    id: string;
    captured_at: string;
    missing_currencies: ValuationRateCurrency[];
  };
  type SnapshotHistoryResult = {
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
  type SnapshotBalance = {
    name: string;
    currency: CurrencyCode;
    kind: "cash" | "debt";
    native_minor: string;
  };
  type SnapshotHolding = {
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
  type SnapshotRate = { currency: CurrencyCode; day: string; rate_scaled: string; source: string };
  type SnapshotDetailResult = {
    summary: SnapshotSummary;
    assets_minor: string;
    debt_minor: string;
    balances: Page<SnapshotBalance>;
    holdings: Page<SnapshotHolding>;
    rates: SnapshotRate[];
  };
  /** Complete CNY totals, independent of the paginated native-currency lists.
   * Missing currencies are excluded from aggregates and explicitly reported. */
  type PortfolioSummary = {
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
  type PortfolioSubtotal = { minor: string | null; missing_currencies: string[] };
  type PortfolioAllocationDimension = "type" | "currency";
  type PortfolioAllocationType =
    | "holdings"
    | "bank"
    | "wallet"
    | "cash"
    | "brokerage"
    | "unclassified-cash";
  type PortfolioAllocationSlice = {
    key: PortfolioAllocationType | CurrencyCode;
    minor: string;
    share_tenths: number;
    member_count: number;
  };
  /** Positive convertible assets only. Debt and negative asset balances excluded. */
  type PortfolioAllocationSummary = {
    total_minor: string;
    debt_minor: string;
    excluded_currencies: string[];
    negative_asset_accounts: number;
    by_type: PortfolioAllocationSlice[];
    by_currency: PortfolioAllocationSlice[];
  };
  type PortfolioAllocationMember = {
    id: string;
    kind: "account" | "holding";
    name: string;
    currency: CurrencyCode;
    native_minor: string;
    cny_minor: string;
    at_cost: boolean;
  };
  type PortfolioAllocationResult = {
    day: string;
    allocation: PortfolioAllocationSummary;
    dimension: PortfolioAllocationDimension;
    key: string | null;
    members: Page<PortfolioAllocationMember> | null;
  };
  type PortfolioHistoryPoint = {
    day: string;
    net_minor: string | null;
    missing_currencies: string[];
    status: "complete" | "missing-fx" | "unavailable";
  };
  /** Estimated daily valuation, not an immutable net value snapshot. */
  type PortfolioHistory = {
    from: string;
    to: string;
    currency: "CNY";
    basis: "estimated";
    points: PortfolioHistoryPoint[];
  };
  type AssetHistoryPeriod = HoldingPeriod | "comparison";
  type AssetHistoryGap = {
    kind: "missing-fx" | "unavailable";
    currency: string | null;
    from: string;
    to: string;
  };
  type AssetHistoryResult = {
    day: string;
    period: AssetHistoryPeriod;
    from: string;
    to: string;
    first_record: string | null;
    points: Page<PortfolioHistoryPoint>;
    trend: PortfolioHistoryPoint[];
    baseline: PortfolioHistoryPoint | null;
    latest: PortfolioHistoryPoint | null;
    change_minor: string | null;
    complete_days: number;
    gaps: Page<AssetHistoryGap>;
  };
  type AssetHistoryDetail = {
    kind: "holding" | "opening" | "adjustment";
    id: string | null;
    name: string;
    day: string | null;
    minor: string;
  };
  type AssetHistoryBreakdownResult = {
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
  type AssetHistoryAction =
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
  type AssetHistoryActionTarget = AssetHistoryAction;
  type AssetArchiveKind = "archived-accounts" | "closed-holdings";
  type AssetArchiveRow =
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
  type AssetArchiveResult = { kind: AssetArchiveKind; page: Page<AssetArchiveRow> };
  /** Inclusive query interval; only declared series and measured days are returned. */
  type HealthSummary = { from: string; to: string; series: HealthInput };
  // User-visible timeline rows. Drafts disclose status/count, not their transcript.
  type RecordType = "transaction" | "meal" | "weight" | "garmin" | "event" | "draft";
  type RecordRef = { kind: RecordType; id: string; day: string };
  type RecordAction = "open" | "edit" | "delete" | "review";
  type RecordOrigin =
    | { kind: "manual" | "balance-check" | "unknown"; detail: null; version: null }
    | { kind: "statement"; detail: string | null; version: null }
    | { kind: "investment"; detail: string; version: null }
    | { kind: "recognition"; detail: string | null; version: string | null }
    | { kind: "extension"; detail: string; version: string };
  type DraftRecordStatus = "editing" | "analyzing" | "ready" | "failed";
  /** Signed own-account posting in exact native minor units. Category/equity postings are omitted. */
  type RecordPosting = { account: string; currency: CurrencyCode; minor: string };
  type RecordSummary =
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
    | { type: "garmin"; summary: GarminDayInput }
    | { type: "event"; owner: string; kind: RecordKind; value: EventValue }
    | { type: "draft"; status: DraftRecordStatus; record_count: number };
  type RecordRow = {
    record: RecordRef;
    time: string | null;
    title: string;
    summary: RecordSummary;
    actions: RecordAction[];
  };
  type RecordDay = {
    day: string;
    records: number;
    spending: { currency: CurrencyCode; minor: string }[];
    kcal: number | null;
    weight_kg: number | null;
    garmin: boolean;
  };
  type RecordGarminStatus = {
    connected: boolean;
    covered: boolean;
    sync_supported: boolean;
    state: ReviewGarminState;
    earlier: { from: string; to: string } | null;
  };
  type RecordIndex = {
    days: RecordDay[];
    previous: string | null;
    next: string | null;
    garmin: RecordGarminStatus | null;
  };
  type RecordsResult = {
    from: string;
    to: string;
    kinds: RecordType[];
    page: Page<RecordRow>;
    index?: RecordIndex;
  };
  type RecordDaysResult = { from: string; to: string; kinds: RecordType[]; index: RecordIndex };
  type PendingDraftsResult = { page: Page<RecordRow> };
  type RecordUtilityTarget =
    | { type: "new-entry" | "statement-import" | "all-days" | "garmin-settings" }
    | { type: "sync-garmin"; from: string; to: string };
  /** Inclusive manifest window ending today, kinds explicitly granted to the package. */
  type RecordReadSpec = { days: number; kinds: RecordType[]; day_index?: boolean };
  // Versioned, extension-owned local tables. No extra user-data grant is needed.
  type PrivateFieldType = "text" | "integer" | "boolean" | "day" | "decimal";
  type PrivateField = { name: string; type: PrivateFieldType; optional?: boolean };
  type PrivateIndex = { name: string; fields: string[] };
  type PrivateTable = { name: string; fields: PrivateField[]; indexes: PrivateIndex[] };
  type PrivateMigrationStep =
    | { type: "rename-table"; from: string; to: string }
    | { type: "rename-field"; table: string; from: string; to: string }
    | { type: "add-field"; table: string; field: string; value: Json };
  type PrivateMigration = { from: number; steps: PrivateMigrationStep[] };
  type PrivateSchema = {
    version: number;
    tables: PrivateTable[];
    migrations?: PrivateMigration[];
  };
  /** Optional values may be null or absent; required fields are nonnull. Decimal values are exact strings. */
  type PrivateRow = { id: string; values: Record<string, Json> };
  type PrivateRowsResult = {
    table: string;
    index: string | null;
    equals: Record<string, Json>;
    descending: boolean;
    page: Page<PrivateRow>;
  };
  /** Owner-tapped atomic insert/update/delete batch; update replaces a whole row. */
  type PrivateOperation =
    | { type: "insert" | "update"; table: string; row: PrivateRow }
    | { type: "delete"; table: string; id: string };
  // Explicit, versioned read-only services shared under a per-pair grant.
  /** Exact scalar maps; optional fields may be omitted or null. */
  type ServiceValues = Record<string, string | number | boolean | null>;
  type ServiceSourceSpec = {
    table: string;
    index: string | null;
    /** Private table equality field -> exact input field. */
    bind: Record<string, string>;
    /** Only these fields are projected; source rows have no IDs. */
    fields: string[];
    limit: number;
    descending: boolean;
    day_field?: string;
  };
  type ServiceSpec = {
    id: string;
    version: string;
    label: string;
    input: PrivateField[];
    output: PrivateField[];
    source?: ServiceSourceSpec;
  };
  type ServiceSourceData = { total: number; items: ServiceValues[] };
  /** Typed owner-consented model tasks; only scalar fields cross the boundary. */
  type ModelValues = Record<string, Scalar | null>;
  type ModelField = { name: string; optional?: boolean } & (
    | { type: "text"; max_chars?: number }
    | { type: Exclude<PrivateFieldType, "text">; max_chars?: never }
  );
  type ModelTask = {
    id: string;
    label: string;
    instructions: string;
    input: ModelField[];
    output: ModelField[];
    max_output_tokens: number;
  };
  /** One owner-picked UTF-8 text file; no path or device handle. */
  type PickedTextFile = { name: string; text: string };
  type FileTask = {
    id: string;
    label: string;
    extensions: ("txt" | "md" | "csv" | "tsv" | "json")[];
    max_bytes: number;
  };
  /** Public source lookup; the provider, endpoint and credentials stay in the host. */
  type SourceTask = { id: string; label: string; source: "public-search" };
  type PublicSearchInput = { query: string };
  type PublicSearchHit = { title: string; url: string; snippet: string };
  type PublicSearchResult = {
    query: string;
    results: PublicSearchHit[];
    truncated: boolean;
  };
  type ServiceCallResult = {
    provider: string;
    service: string;
    version: string;
    input: ServiceValues;
    value: ServiceValues;
  };
  /**
   * The API reads the grant-filtered snapshot. To request additional host
   * computations or submit reviewed operations, return an Effect.
   */
  interface API {
    readonly version: "2";
    readonly today: string;
    readonly scope: Readonly<Scope>;
    readonly event: Readonly<Interaction> | null;
    readonly state: Readonly<State>;
    can(permission: Permission): boolean;
    readonly query: {
      transactions(): Readonly<Txn>[];
      events(): Readonly<Event>[];
      holding(): Readonly<Holding>;
      /** Throws when the declaration, grant or current scope does not allow series. */
      health(): Readonly<HealthInput>;
      /** Throws when this exact selected record cannot be read. */
      record(): Readonly<RecordInput>;
      sharedSource(provider: string): Readonly<{ provider: string; version: string }>;
      sharedFacts(provider: string): Readonly<Fact>[];
      sharedEvents(provider: string, kindId: string): Readonly<Event>[];
      sharedKind(provider: string, kindId: string): Readonly<RecordKind>;
    };
    readonly storage: { get(key: string): Json };
  }
  /** Assistant tools have read capabilities but no transient view state. */
  type AssistantAPI = Omit<API, "state">;

  // Declarative view nodes and control descriptors.
  type Control = { key: string; label: string; binding?: "storage" | "state" } & (
    | {
        value: number;
        spec: {
          type: "stepper";
          min: number;
          max: number;
          step: number;
          unit?: string;
        };
      }
    | {
        value: string;
        spec: { type: "chips"; options: { value: string; label: string }[] };
      }
    | { value: boolean; spec: { type: "toggle" } }
    | { value: string; spec: { type: "date"; min: string; max: string } }
    | {
        value: string;
        spec: { type: "text"; max_chars: number; allow_empty?: boolean };
      }
  );
  interface FlowNode {
    key: string;
    label: string;
    value: number;
  }
  interface FlowLink {
    from: string;
    to: string;
    value: number;
  }
  type ActionIcon =
    | "food"
    | "transaction"
    | "weight"
    | "garmin"
    | "event"
    | "account"
    | "holding"
    | "calendar"
    | "search"
    | "add"
    | "settings"
    | "edit"
    | "receipt"
    | "clock"
    | "sparkle"
    | "more";
  interface ToolbarAction {
    label: string;
    action: string;
    icon: ActionIcon;
    payload?: Json;
  }
  interface SegmentAction {
    label: string;
    detail?: string;
    selected: boolean;
    action: string;
    payload?: Json;
  }
  type View =
    | {
        type: "page";
        title: string;
        subtitle?: string;
        toolbar?: ToolbarAction[];
        children: View[];
      }
    | { type: "row"; children: View[] }
    | { type: "section"; title?: string; children: View[] }
    | { type: "surface"; children: View[] }
    | {
        type: "figure";
        label: string;
        value: string;
        scale: "display" | "lead" | "tile";
        caption?: string;
      }
    | {
        type: "action-row";
        label: string;
        subtitle?: string;
        time?: string;
        value?: string;
        action: string;
        payload?: Json;
        icon?: ActionIcon;
        key?: string;
      }
    | {
        type: "action-button";
        label: string;
        action: string;
        payload?: Json;
        variant: "primary" | "tonal" | "ghost";
        icon?: ActionIcon;
      }
    | { type: "segments"; label?: string; options: SegmentAction[] }
    | { type: "timeline"; full_width?: boolean; children: View[] }
    | { type: "timeline-day"; day: string; caption?: string; facts: string[]; children: View[] }
    | { type: "ribbon"; items: { label: string; value: number; max: number; display: string }[] }
    | { type: "card"; title: string; children: View[] }
    | { type: "stack"; children: View[] }
    | { type: "metric"; value: string; caption?: string }
    | { type: "list"; items: { title: string; sub?: string; value: string }[] }
    | { type: "text"; text: string }
    | { type: "control"; control: Control }
    /** Host-owned foreign Review section, not visible in extension data. */
    | { type: "review-contributions"; selection: ReviewSelection }
    /** Native Today quick log, cards and suggestions, with each contributor’s own grant. */
    | { type: "today-contributions" }
    /** Native account-detail contribution mount bound to this route identity. */
    | { type: "account-contributions" }
    /** Native holding-detail contribution mount bound to this route identity. */
    | { type: "holding-contributions" }
    | { type: "button"; label: string; action: string; payload?: Json }
    | {
        type: "bars";
        items: { label: string; value: number; max: number; display: string }[];
      }
    | {
        type: "progress";
        label: string;
        value: number;
        max: number;
        over?: boolean;
        /** Exact visible label for a normalized geometry. */
        display?: string;
        marker?: { value: number; label: string };
      }
    | { type: "dots-head"; days: string[] }
    | {
        type: "dots";
        label: string;
        values: number[];
        days?: string[];
        unit?: string;
        showCount?: boolean;
        summary: string;
        vs?: string;
      }
    | {
        type: "sparkline";
        label: string;
        unit?: string;
        points: { day: string; value: number | null }[];
        reference?: { value: number; label: string };
        /** Connect actual observed points without filling gaps. */
        connect_observed?: boolean;
        /** Use actual nonconsecutive civil dates (requires inspect and connect_observed). */
        sparse?: boolean;
        /** Native expandable/scrubbable inspection plot. */
        inspect?: boolean;
        /** Compact read-only preview; use a separate detail route for inspection. */
        compact?: boolean;
      }
    | {
        type: "calendar-heatmap";
        label: string;
        unit?: string;
        start: string;
        values: (number | null)[];
        max: number;
        /** Owner tap on a specifically declared civil day. */
        day_actions?: { day: string; action: string; payload?: Json }[];
        marks?: string[];
        mark_label?: string;
      }
    | {
        type: "sankey";
        label: string;
        unit: string;
        /** Exact native minor-unit labels when set to the declared unit. */
        currency?: CurrencyCode;
        columns: FlowNode[][];
        links: FlowLink[];
      };
  interface Suggestion {
    key: string;
    title: string;
    subtitle: string;
  }
  interface Output {
    views?: { slot: Slot; view: View }[];
    facts?: Fact[];
    storage?: Storage;
    /** Replace transient state at the end of the accepted view/query turn. */
    state?: State;
    suggestions?: Suggestion[];
    effect?: Effect;
  }
  // Statement imports, enrichments, hooks, and assistant tools.
  interface ImportFile {
    name: string;
    text: string;
  }
  type ImportKind =
    | "expense"
    | "income"
    | "refund"
    | "transfer-in"
    | "transfer-out"
    | "needs-direction";
  type IssueCode =
    | "invalid-date"
    | "ignored-status"
    | "unsupported-direction"
    | "invalid-amount"
    | "zero-amount"
    | "malformed-row";
  type Category =
    | "dining"
    | "coffee"
    | "groceries"
    | "housing"
    | "utilities"
    | "shopping"
    | "entertainment"
    | "transport"
    | "other"
    | "salary";
  interface ImportRow {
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
  }
  interface ImportReport {
    rows: ImportRow[];
    issues: { line: number; code: IssueCode }[];
    candidate_count: number;
  }
  interface HookInput {
    today: string;
    receipt_id: string;
    rows: (Txn & { id: string; account: string })[];
    transactions: Txn[];
    storage: Storage;
  }
  interface StorageChange {
    key: string;
    expected?: Scalar | null;
    value: Scalar;
  }
  interface HookSuggestion extends Suggestion {
    patch?: StorageChange[];
  }
  interface HookOutput {
    suggestions?: HookSuggestion[];
  }
  interface EnrichmentInput {
    row: ImportRow;
  }
  interface EnrichmentOutput {
    suggestions?: { payee?: string; category_hint?: string; reason: string }[];
  }
  interface ToolOutput {
    text: string;
    facts?: Fact[];
  }
  // Foreground lifecycle notifications contain metadata only; no API is passed.
  type ConfirmedRecordKind =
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
  type ForegroundPayload =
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
  type ForegroundEventKind = ForegroundPayload["type"];
  type ForegroundEvent = { id: string; day: string; payload: ForegroundPayload };
  /** Inert proposal, applied by an owner action only while the event receipt is current. */
  type ForegroundSuggestion = Suggestion & { operations?: PrivateOperation[] };
  type ForegroundEventOutput = { suggestions: ForegroundSuggestion[] };
  // Package entry, declarations, and executable sample contracts.
  /**
   * Every executable source package exports handle(request). The build exposes
   * it as the sandbox entry. Dispatch by type and, for views, by slot; return
   * that invocation's result.
   */
  type Invocation =
    | { type: "view"; slot: Slot; api: API }
    | { type: "statement-import"; file: ImportFile }
    | { type: "import-committed"; input: HookInput }
    | { type: "statement-enrichment"; input: EnrichmentInput }
    | { type: "assistant-tool"; id: string; api: AssistantAPI }
    | { type: "foreground-event"; event: ForegroundEvent }
    | {
        type: "service";
        id: string;
        version: string;
        input: ServiceValues;
        source: ServiceSourceData | null;
      };
  type InvocationResult =
    | Output
    | ImportReport
    | HookOutput
    | EnrichmentOutput
    | ToolOutput
    | ForegroundEventOutput
    | ServiceValues;
  interface Manifest {
    id: string;
    name: string;
    version: string;
    api: "2";
    slots: Slot[];
    /** Optional full tab page provider. The owner selects it explicitly. */
    page_tab?: PageTab;
    /** Feature pages use extension-page views and typed route parameters. */
    routes?: FeatureRoute[];
    /** Native semantic navigation resolves to these declared typed routes. */
    entry_points?: {
      kind:
        | "records-day"
        | "account-detail"
        | "holding-detail"
        | "valuation-maintenance"
        | "historical-rate"
        | "net-worth-snapshots"
        | "asset-history"
        | "archived-accounts"
        | "closed-holdings";
      route: string;
    }[];
    private_data?: PrivateSchema;
    /** Exact event kinds tied to the separate observe-events grant. */
    subscriptions?: ForegroundEventKind[];
    /** Exact public contracts. The separate publish-services grant controls use. */
    services?: ServiceSpec[];
    /** Native consent is required for each owner-triggered task. */
    model_tasks?: ModelTask[];
    /** Native confirmation and system picker are required for every file task. */
    file_tasks?: FileTask[];
    /** Disclosed public-source lookup tasks; each requires a current owner confirmation. */
    source_tasks?: SourceTask[];
    inputs?: {
      review?: ReviewReadSpec;
      transactions_days?: number;
      /** Inclusive authorized history window, at most 366 days. Each query is <=90. */
      portfolio_history_days?: number;
      records?: RecordReadSpec;
      events_days?: number;
      health?: HealthSpec;
      health_records?: HealthRecordSpec;
    };
    permissions?: Permission[];
    /** Required, nonempty kinds for the propose-records grant. */
    draft_kinds?: DraftKind[];
    record_kinds?: RecordKind[];
    owner_defined_kinds?: boolean;
    importer?: { extensions: ("csv" | "txt")[] };
    dependencies?: {
      provider: string;
      services?: ServiceSpec[];
      facts?: string[];
      record_kinds?: string[];
      events_days?: number;
    }[];
    event_review?: {
      kind_id: string;
      same_day_kinds?: string[];
      sleep_days?: number;
    };
    import_committed?: boolean;
    statement_enricher?: boolean;
    tools?: { id: string; label: string; description: string }[];
  }
  interface Inputs {
    today: string;
    scope?: InputScope;
    transactions?: Txn[];
    events?: Event[];
    holding?: Holding;
    health?: HealthInput;
    record?: RecordInput;
    shared?: {
      provider: string;
      version: string;
      facts?: Fact[];
      records?: { kind: RecordKind; events: Event[] }[];
    }[];
    storage: Storage;
    state?: State;
  }
}
