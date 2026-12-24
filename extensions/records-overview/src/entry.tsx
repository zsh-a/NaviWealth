import { RecordPhoto } from "naviwealth/native";
import { JournalRow, type useJournalActions } from "naviwealth-sdk/journal";
import type { PageScope } from "naviwealth-sdk/runtime";
import { palette } from "naviwealth-sdk/ui";
import type { Accessor } from "nsh";
import { dateLabel } from "./presentation";
import { ID, type Kind } from "./queries";
import type { TimelineItem } from "./timeline";

function compactRow(item: TimelineItem, kind: Kind) {
  const s = item.row.summary;
  if (item.payment || item.repeated) {
    return false;
  }
  if (s.type === "meal") {
    return kind === "all";
  }
  if (s.type === "transaction") {
    return (
      kind === "all" &&
      s.posting_count === 1 &&
      s.postings[0]?.currency === "CNY" &&
      s.source.kind === "manual"
    );
  }
  return true;
}
export function Entry(props: {
  item: Accessor<TimelineItem>;
  day?: string;
  current?: string;
  kind: Kind;
  scope: PageScope;
  actions: ReturnType<typeof useJournalActions>;
}) {
  const item = props.item;
  const p = palette();
  return (
    <JournalRow
      day={props.day ? dateLabel(props.day, props.current) : undefined}
      row={item().row}
      payment={item().payment}
      compact={compactRow(item(), props.kind)}
      id={`record-${item().index}`}
      last={item().last}
      inset={p().gutter}
      actions={props.actions}
    >
      <If when={item().row.record.kind !== "draft"}>
        <RecordPhoto
          extension={ID}
          scope={JSON.stringify(props.scope)}
          record={JSON.stringify(item().row.record)}
          height={72}
        />
      </If>
      <If when={item().payment}>
        {(payment) => (
          <RecordPhoto
            extension={ID}
            scope={JSON.stringify(props.scope)}
            record={JSON.stringify(payment().record)}
            height={72}
          />
        )}
      </If>
    </JournalRow>
  );
}
