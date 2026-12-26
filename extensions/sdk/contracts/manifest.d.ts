import type { DraftKind } from "./commands";
import type {
  BleSpec,
  Fact,
  HealthInput,
  HealthRecordSpec,
  HealthSpec,
  IntegrationSpec,
  RecordInput,
} from "./health";
import type { RecordReadSpec } from "./records";
import type { ReviewReadSpec } from "./review";
import type {
  Event,
  FeatureRoute,
  Holding,
  PageTab,
  Permission,
  RecordKind,
  Scope,
  Slot,
  Storage,
  Txn,
} from "./scope";
import type { FileTask, ModelTask, PrivateSchema, ServiceSpec, SourceTask } from "./services";
import type { ForegroundEventKind } from "./tasks";

// Native package declarations.
export interface Manifest {
  id: string;
  name: string;
  version: string;
  api: "4";
  /** Icon and search terms in Settings. A Store listing takes precedence. */
  display?: {
    icon?: "calendar" | "watch" | "scale" | "wallet" | "heart" | "receipt" | "chart" | "chip";
    keywords?: string[];
  };
  slots: Slot[];
  /** Optional full tab page provider. The owner selects it explicitly. */
  page_tab?: PageTab;
  page_toolbar?: ("search" | "more" | "settings")[];
  /** Feature pages use the Page component and typed route parameters. */
  routes?: FeatureRoute[];
  /** Native semantic navigation resolves to these declared typed routes. */
  entry_points?: {
    kind:
      | "records-day"
      | "garmin-day"
      | "account-detail"
      | "cash-flow"
      | "holding-detail"
      | "valuation-maintenance"
      | "historical-rate"
      | "asset-history"
      | "asset-history-at"
      | "snapshot-detail";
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
  integration?: IntegrationSpec;
  ble?: BleSpec;
  inputs?: {
    review?: ReviewReadSpec;
    /** Recent CNY transactions, 1–366 days including today. */
    transactions_days?: number;
    /** Portfolio history, up to 366 days including today. */
    portfolio_history_days?: number;
    records?: RecordReadSpec;
    /** Own tracker records, 1–366 days including today. */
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
    /** Shared tracker records, 1–366 days including today. */
    events_days?: number;
  }[];
  event_review?: {
    kind_id: string;
    other_kinds?: boolean;
    same_day_kinds?: string[];
    sleep_days?: number;
  };
  import_committed?: boolean;
  statement_enricher?: boolean;
  tools?: { id: string; label: string; description: string }[];
  /** Explicit canonical read contexts, separately owner-granted via assistant-tools and the existing domain permission. */
  agent_contexts?: {
    id: string;
    label: string;
    kind:
      | "today-summary"
      | "spending"
      | "health"
      | "review-summary"
      | "portfolio"
      | "asset-history"
      | "asset-history-breakdown";
  }[];
}
export interface Inputs {
  today: string;
  scope: Scope;
  transactions?: Txn[];
  /** Non-identity CNY account references, current name to stable key. */
  account_keys?: Record<string, string>;
  archived_accounts?: string[];
  events?: Event[];
  holding?: Holding;
  health?: HealthInput;
  record?: RecordInput;
  shared?: {
    provider: string;
    version: string;
    facts: Required<Fact>[];
    records: { kind: Required<RecordKind>; events: Event[] }[];
  }[];
  storage: Storage;
}
