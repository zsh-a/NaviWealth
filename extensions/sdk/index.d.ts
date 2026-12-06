/** NaviWealth extension API v2. Types mirror the Rust host's validated wire contract.
 * No browser, Node, NSH application runtime or writable host handles are provided.
 */
declare namespace NaviExtension {
  type Json =
    null | boolean | number | string | Json[] | { [key: string]: Json };
  type Storage = Record<string, Json>;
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
    | "propose-budget"
    | "read-portfolio";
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
    | { type: "review"; from: string; to: string }
    | { type: "account" | "record" | "holding" | "meal"; id?: string }
    | { type: "body" | "garmin"; day?: string }
    | { type: "event"; owner?: string; id?: string };
  /** Samples supply the complete mount identity; the API redacts it when unreadable. */
  type InputScope =
    | { type: "today" | "settings" | "page" }
    | { type: "tab"; tab: PageTab }
    | { type: "review"; from: string; to: string }
    | { type: "account" | "record" | "holding" | "meal"; id: string }
    | { type: "body" | "garmin"; day: string }
    | { type: "event"; owner: string; id: string };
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
  interface HealthSpec { days: number; series: HealthSeriesKind[] }
  interface HealthRecordSpec { days: number; kinds: HealthRecordKind[] }
  interface NutritionDay {
    day: string;
    meals: number;
    kcal: number;
    protein_g: number;
    carbs_g: number;
    fat_g: number;
  }
  interface WeightDay { day: string; kg: number }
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
    | { type: "meal"; id: string; day: string; logged_at_ms: number;
        slot: "breakfast" | "lunch" | "dinner" | "snack";
        title?: string; foods: readonly Readonly<MealFoodInput>[] }
    | { type: "body"; day: string; kg: number; logged_at_ms: number;
        composition?: Readonly<BodyDay> }
    | { type: "garmin"; summary: Readonly<GarminDayInput> }
    | { type: "event"; id: string; owner: string; day: string; at_ms: number;
        kind: Readonly<RecordKind>; value: Readonly<EventValue> };
  type FactUnit = "count" | "cny_minor" | "milligrams" | "milligrams_per_cup";
  interface Fact {
    id: string;
    label: string;
    value: number;
    unit?: FactUnit;
  }
  /** A foreground turn: an exact owner-selected action or a host query result.
   * An initial render has no event. Query replies are delivered to the same entry.
   */
  type Interaction =
    | { type: "action"; id: string; payload?: Json }
    | { type: "query-result"; id: string; query: QueryKind; value: Json };
  type QueryKind = "spending" | "portfolio";
  type Query =
    | { type: "spending"; from: string; to: string }
    | { type: "portfolio" };
  type Command =
    | { type: "budget"; monthly_minor: string | null }
    | { type: "open-account"; id: string }
    | { type: "open-holding"; id: string };
  /** Requests executed by the host after permission and scope validation.
   * A budget draft requires a direct owner action and ordinary confirmation.
   */
  type Effect =
    | { type: "query"; id: string; query: Query }
    | { type: "command"; command: Command };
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
  /** The host values the complete portfolio in CNY on a dated basis. Missing
   * currencies are excluded from the CNY aggregate, but native account/holding
   * amounts remain available. The lists are bounded; counts are complete. */
  type PortfolioSummary = {
    day: string;
    currency: "CNY";
    net_minor: string;
    assets_minor: string;
    debt_minor: string;
    missing_currencies: string[];
    accounts: {
      id: string;
      name: string;
      currency: string;
      balance_minor: string;
      kind: "asset" | "liability";
    }[];
    holdings: {
      id: string;
      name: string;
      currency: string;
      quantity_scaled: string;
      cost_minor: string;
      value_minor: string;
      quote_day: string | null;
      price_scaled: string | null;
      basis: "quote" | "cost";
    }[];
    account_count: number;
    holding_count: number;
  };
  interface API {
    readonly version: "2";
    readonly today: string;
    readonly scope: Readonly<Scope>;
    readonly event: Readonly<Interaction> | null;
    can(permission: Permission): boolean;
    readonly query: {
      transactions(): Readonly<Txn>[];
      events(): Readonly<Event>[];
      holding(): Readonly<Holding>;
      /** Throws when the declaration, grant or current scope does not allow series. */
      health(): Readonly<HealthInput>;
      /** Throws when this exact selected record cannot be read. */
      record(): Readonly<RecordInput>;
      sharedSource(
        provider: string,
      ): Readonly<{ provider: string; version: string }>;
      sharedFacts(provider: string): Readonly<Fact>[];
      sharedEvents(provider: string, kindId: string): Readonly<Event>[];
      sharedKind(provider: string, kindId: string): Readonly<RecordKind>;
    };
    readonly storage: { get(key: string): Json };
  }
  type Scalar = boolean | number | string;
  type Control = { key: string; label: string } & (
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
  type View =
    | { type: "card"; title: string; children: View[] }
    | { type: "stack"; children: View[] }
    | { type: "metric"; value: string; caption?: string }
    | { type: "list"; items: { title: string; sub?: string; value: string }[] }
    | { type: "text"; text: string }
    | { type: "control"; control: Control }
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
      }
    | {
        type: "calendar-heatmap";
        label: string;
        unit?: string;
        start: string;
        values: (number | null)[];
        max: number;
      }
    | {
        type: "sankey";
        label: string;
        unit: string;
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
    suggestions?: Suggestion[];
    effect?: Effect;
  }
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
  interface Manifest {
    id: string;
    name: string;
    version: string;
    api: "2";
    slots: Slot[];
    /** Optional full tab page provider. The owner selects it explicitly. */
    page_tab?: PageTab;
    inputs?: {
      transactions_days?: number;
      events_days?: number;
      health?: HealthSpec;
      health_records?: HealthRecordSpec;
    };
    permissions?: Permission[];
    record_kinds?: RecordKind[];
    owner_defined_kinds?: boolean;
    importer?: { extensions: ("csv" | "txt")[] };
    dependencies?: {
      provider: string;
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
  }
  type Sample = { slot: Slot; inputs: Inputs; event?: Interaction; expected: Output };
  interface PackageData {
    manifest: Manifest;
    samples?: Sample[];
    import_samples?: { file: ImportFile; expected: ImportReport }[];
    hook_samples?: { input: HookInput; expected: HookOutput }[];
    enrichment_samples?: {
      input: EnrichmentInput;
      expected: EnrichmentOutput;
    }[];
    tool_samples?: { tool_id: string; inputs: Inputs; expected: ToolOutput }[];
  }
}
