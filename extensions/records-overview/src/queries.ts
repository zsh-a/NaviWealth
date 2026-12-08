import type { PageScope } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";

export const ID = "records-overview";
export type Kind = "all" | "body" | Exclude<NaviExtension.RecordType, "draft">;
export const kinds: Exclude<NaviExtension.RecordType, "draft">[] = [
  "transaction",
  "meal",
  "weight",
  "garmin",
  "event",
];
export function queryKinds(kind: Kind): NaviExtension.RecordType[] {
  return kind === "all" ? kinds : kind === "body" ? ["weight", "garmin"] : [kind];
}
export function initialDay(scope: PageScope): string | undefined {
  return scope.type === "feature" && typeof scope.params.day === "string"
    ? scope.params.day
    : undefined;
}
