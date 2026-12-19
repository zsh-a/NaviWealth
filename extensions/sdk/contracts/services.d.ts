import type { Page } from "./commands";
import type { Json, Scalar } from "./scope";

// Versioned, extension-owned local tables. No extra user-data grant is needed.
export type PrivateFieldType = "text" | "integer" | "boolean" | "day" | "decimal";
export type PrivateField = { name: string; type: PrivateFieldType; optional?: boolean };
export type PrivateIndex = { name: string; fields: string[] };
export type PrivateTable = { name: string; fields: PrivateField[]; indexes: PrivateIndex[] };
export type PrivateMigrationStep =
  | { type: "rename-table"; from: string; to: string }
  | { type: "rename-field"; table: string; from: string; to: string }
  | { type: "add-field"; table: string; field: string; value: Json };
export type PrivateMigration = { from: number; steps: PrivateMigrationStep[] };
export type PrivateSchema = {
  version: number;
  tables: PrivateTable[];
  migrations?: PrivateMigration[];
};
/** Optional values may be null or absent; required fields are nonnull. Decimal values are exact strings. */
export type PrivateRow = { id: string; values: Record<string, Json> };
export type PrivateRowsResult = {
  table: string;
  index: string | null;
  equals: Record<string, Json>;
  descending: boolean;
  page: Page<PrivateRow>;
};
/** Owner-tapped atomic insert/update/delete batch; update replaces a whole row. */
export type PrivateOperation =
  | { type: "insert" | "update"; table: string; row: PrivateRow }
  | { type: "delete"; table: string; id: string };
// Explicit, versioned read-only services shared under a per-pair grant.
/** Exact scalar maps; optional fields may be omitted or null. */
export type ServiceValues = Record<string, string | number | boolean | null>;
export type ServiceSourceSpec = {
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
export type ServiceSpec = {
  id: string;
  version: string;
  label: string;
  input: PrivateField[];
  output: PrivateField[];
  source?: ServiceSourceSpec;
};
export type ServiceSourceData = { total: number; items: ServiceValues[] };
/** Typed owner-consented model tasks; only scalar fields cross the boundary. */
export type ModelValues = Record<string, Scalar | null>;
export type ModelField = { name: string; optional?: boolean } & (
  | { type: "text"; max_chars?: number }
  | { type: Exclude<PrivateFieldType, "text">; max_chars?: never }
);
export type ModelTask = {
  id: string;
  label: string;
  instructions: string;
  input: ModelField[];
  output: ModelField[];
  max_output_tokens: number;
  /** Opt in to active assistant completion; also requires assistant-tools. */
  agent?: boolean;
};
/** One owner-picked UTF-8 text file; no path or device handle. */
export type PickedTextFile = { name: string; text: string };
export type FileTask = {
  id: string;
  label: string;
  extensions: ("txt" | "md" | "csv" | "tsv" | "json")[];
  max_bytes: number;
};
/** Public source lookup; the provider, endpoint and credentials stay in the host. */
export type SourceTask = { id: string; label: string; source: "public-search" };
export type PublicSearchInput = { query: string };
export type PublicSearchHit = { title: string; url: string; snippet: string };
export type PublicSearchResult = {
  query: string;
  results: PublicSearchHit[];
  truncated: boolean;
};
export type ServiceCallResult = {
  provider: string;
  service: string;
  version: string;
  input: ServiceValues;
  value: ServiceValues;
};
/** Nodes and links used by the native proportion/flow chart components. */
export interface FlowNode {
  key: string;
  label: string;
  value: number;
}
export interface FlowLink {
  from: string;
  to: string;
  value: number;
}
export interface Suggestion {
  /** Today only: an owner page with a single text parameter named key. */
  route?: string;
  key: string;
  covers?: string[];
  title: string;
  subtitle: string;
}
