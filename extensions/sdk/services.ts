import { NativePages } from "naviwealth/native";
import type { Accessor } from "nsh";
import type { NaviExtension } from "./index";
import { observeScope, type PageScope } from "./runtime";
/** A reactive view of the installed package's own declared record kinds. */
export function useOwnEvents(extension: string, scope: () => PageScope) {
  type Observation = {
    today: string;
    events: (NaviExtension.Event & { id: string; time: string })[];
    kinds: { kind: NaviExtension.RecordKind; archived: boolean; custom: boolean }[];
  };
  return observeScope(
    scope,
    (current) => NativePages.ownEvents(extension, current) as Promise<Accessor<Observation>>,
  );
}
