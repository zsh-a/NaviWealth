import { formatNativeAmount } from "../../sdk/format";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { PortfolioDenied } from "./portfolio";
import { offset, payload, validOffset } from "./workflow";

type Kind = NaviExtension.AssetArchiveKind;
type Row = NaviExtension.AssetArchiveRow;
const PAGE_SIZE = 8;

function ArchiveRow({ row, index }: { row: Row; index: number }): JSX.Element {
  if (row.type === "account") {
    return (
      <stack>
        <button label={row.name} action={`account-${index}`} payload={{ id: row.id }} />
        <list
          items={[
            {
              title: row.kind === "liability" ? "负债余额" : "资产余额",
              sub: `${row.purpose} · ${row.currency}`,
              value:
                row.balance_minor === null
                  ? "尚无确认余额"
                  : formatNativeAmount(row.balance_minor, row.currency),
            },
          ]}
        />
      </stack>
    );
  }
  return (
    <stack>
      <button label={row.name} action={`holding-${index}`} payload={{ id: row.id }} />
      <list items={[{ title: "清仓日期", sub: row.currency, value: row.closed_at.slice(0, 10) }]} />
    </stack>
  );
}

function ArchivePage({ data }: { data: NaviExtension.AssetArchiveResult }): JSX.Element {
  const archived = data.kind === "archived-accounts";
  const title = archived ? "已停用账户" : "清仓持仓";
  const { page } = data;
  return (
    <card title={title}>
      {page.total === 0 ? (
        <text text={archived ? "暂无已停用账户。" : "暂无清仓持仓。"} />
      ) : (
        [
          page.items.map((row, index) => <ArchiveRow row={row} index={index} />),
          <text
            text={`第 ${page.offset + 1}–${page.offset + page.items.length} 个 / 共 ${page.total} 个${archived ? "账户" : "持仓"}`}
          />,
          page.offset > 0 && (
            <button
              label="上一页"
              action="archive-prev"
              payload={{ offset: Math.max(0, page.offset - page.limit) }}
            />
          ),
          page.offset + page.items.length < page.total && (
            <button
              label="下一页"
              action="archive-next"
              payload={{ offset: page.offset + page.limit }}
            />
          ),
        ]
      )}
      <button label="打开原生列表" action="archive-native" />
    </card>
  );
}

function archiveQuery(kind: Kind, at: number): NaviExtension.Effect {
  return {
    type: "query",
    id: "archive",
    query: { type: "asset-archive", kind, page: { offset: at, limit: PAGE_SIZE } },
  };
}

export function archiveOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
  kind: Kind,
): NaviExtension.Output {
  if (!api.can("read-portfolio")) {
    return { views: [{ slot, view: PortfolioDenied() }] };
  }
  const event = api.event;
  const at = offset(api.state["archive-offset"]);
  if (event?.type === "action") {
    if (event.id === "archive-native") {
      return { effect: { type: "command", command: { type: "open-native-asset-archive", kind } } };
    }
    if (event.id === "archive-prev" || event.id === "archive-next") {
      const next = offset(payload(event)?.offset);
      return {
        effect: archiveQuery(kind, next),
        state: { ...api.state, "archive-offset": next },
      };
    }
  }
  if (event?.type === "query-result" && event.id === "archive" && event.query === "asset-archive") {
    const data = event.value;
    if (data.kind !== kind || data.page.offset !== at || data.page.limit !== PAGE_SIZE) {
      throw new Error("Unexpected archive page");
    }
    const next = validOffset(data.page);
    if (next !== at) {
      return {
        effect: archiveQuery(kind, next),
        state: { ...api.state, "archive-offset": next },
      };
    }
    return { views: [{ slot, view: ArchivePage({ data }) }] };
  }
  return { effect: archiveQuery(kind, at) };
}
