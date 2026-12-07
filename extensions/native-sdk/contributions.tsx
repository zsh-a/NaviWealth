import { NativeContribution } from "naviwealth/native";
import type { PageScope } from "./runtime";

/** A provider places contributions; the host owns each child's scope and actions. */
export function Contribution(props: {
  extension: string;
  scope: PageScope;
  kind: "today" | "review" | "account" | "holding";
  selection?: NaviExtension.ReviewSelection;
}) {
  return (
    <NativeContribution
      extension={props.extension}
      scope={JSON.stringify(props.scope)}
      kind={props.kind}
      selection={props.selection === undefined ? undefined : JSON.stringify(props.selection)}
    />
  );
}
