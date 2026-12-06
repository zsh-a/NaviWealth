import { formatNativeAmount } from "../../sdk/format";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";

export const TODAY_KINDS = ["transaction", "meal", "event"] as const;
export const PAGE_SIZE = 6;
type TodayKind = (typeof TODAY_KINDS)[number];
const LABELS: Record<TodayKind, string> = { transaction: "交易", meal: "饮食", event: "事件" };
function shorten(value: string, limit: number): string {
  const chars = [...value];
  return chars.length > limit ? `${chars.slice(0, limit - 1).join("")}…` : value;
}
function eventText({
  kind,
  value,
}: Extract<NaviExtension.RecordSummary, { type: "event" }>): string {
  switch (value.type) {
    case "occurrence":
      return "已记录";
    case "scale":
      return `${value.value}/5`;
    case "duration":
      return `${value.value} 分钟`;
    case "quantity":
      return shorten(
        `${value.value}${kind.value.type === "quantity" ? ` ${kind.value.unit}` : ""}`,
        160,
      );
  }
}
function summaryText(summary: NaviExtension.RecordSummary): string {
  switch (summary.type) {
    case "transaction":
      return `${summary.posting_count} 条账户分录`;
    case "meal":
      return `${summary.kcal.toFixed(1)} kcal · ${summary.food_count} 项食物`;
    case "event":
      return eventText(summary);
    default:
      throw new Error("Unexpected Today record kind");
  }
}
function TodayRow({ row, index }: { row: NaviExtension.RecordRow; index: number }): JSX.Element {
  const kind = row.record.kind;
  if (kind !== "transaction" && kind !== "meal" && kind !== "event") {
    throw new Error("Unexpected Today record kind");
  }
  const title = row.title.trim() ? row.title : LABELS[kind];
  const label = shorten(title, 80);
  const action = row.actions.includes("open")
    ? "open"
    : row.actions.includes("edit")
      ? "edit"
      : row.actions.includes("delete")
        ? "delete"
        : null;
  return (
    <stack>
      {action !== "open" && <text text={title} />}
      {action !== null && (
        <button
          label={action === "open" ? label : action === "edit" ? "编辑记录" : "删除记录"}
          action={`record-${index}`}
          payload={{ record: row.record, action }}
        />
      )}
      {action === "open" && label !== title && <text text={title} />}
      <text text={`${LABELS[kind]} · ${row.time ?? "时间未记录"}`} />
      <text text={summaryText(row.summary)} />
      {row.summary.type === "transaction" && row.summary.postings.length > 0 && (
        <list
          items={row.summary.postings.slice(0, 2).map(({ account, currency, minor }) => ({
            title: shorten(account, 160),
            value: formatNativeAmount(minor, currency),
          }))}
        />
      )}
      {row.summary.type === "transaction" && row.summary.posting_count > 2 && (
        <text text={`另有 ${row.summary.posting_count - 2} 条账户分录，打开记录可查看完整内容。`} />
      )}
    </stack>
  );
}
export function Timeline({
  page,
  readable,
}: {
  page: NaviExtension.Page<NaviExtension.RecordRow> | null;
  readable: boolean;
}): JSX.Element {
  return (
    <card title="今日记录">
      {!readable ? (
        <text text="请授权读取今日记录，才能在此查看交易、饮食和事件。" />
      ) : page === null ? (
        <text text="正在读取今日记录…" />
      ) : (
        [
          <text text={`共 ${page.total} 条记录`} />,
          page.total === 0 ? (
            <text text="今天还没有此类记录。" />
          ) : (
            page.items.map((row, index) => <TodayRow row={row} index={index} />)
          ),
          page.total > 0 && (
            <text
              text={`第 ${page.offset + 1}–${page.offset + page.items.length} / 共 ${page.total} 条记录`}
            />
          ),
          page.offset > 0 && (
            <button
              label="上一页记录"
              action="records-prev"
              payload={{ offset: Math.max(0, page.offset - page.limit) }}
            />
          ),
          page.offset + page.items.length < page.total && (
            <button
              label="下一页记录"
              action="records-next"
              payload={{ offset: page.offset + page.limit }}
            />
          ),
        ]
      )}
    </card>
  );
}
