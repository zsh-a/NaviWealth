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
  const summary = row.summary;
  const posting = summary.type === "transaction" ? summary.postings[0] : undefined;
  const subtitle =
    summary.type === "transaction"
      ? posting
        ? shorten(posting.account, 160)
        : `${summary.posting_count} 条账户分录`
      : summary.type === "meal"
        ? `${summary.food_count} 项食物`
        : LABELS[kind];
  const value =
    summary.type === "transaction"
      ? posting
        ? formatNativeAmount(posting.minor, posting.currency)
        : "—"
      : summary.type === "meal"
        ? `${summary.kcal.toFixed(1)} kcal`
        : summary.type === "event"
          ? eventText(summary)
          : "—";
  return (
    <stack>
      {action !== "open" && <text text={title} />}
      {action !== null ? (
        <action-row
          label={action === "open" ? label : action === "edit" ? "编辑记录" : "删除记录"}
          subtitle={subtitle}
          time={row.time ?? "—"}
          value={value}
          icon={kind === "meal" ? "food" : kind}
          action={`record-${index}`}
          payload={{ record: row.record, action }}
        />
      ) : (
        <stack>
          <text text={`${LABELS[kind]} · ${row.time ?? "时间未记录"}`} />
          <row>
            <text text={subtitle} />
            <text text={value} />
          </row>
        </stack>
      )}
      {action === "open" && label !== title && <text text={title} />}
      {summary.type === "transaction" && summary.postings.length > 1 && (
        <list
          items={summary.postings.slice(1, 2).map(({ account, currency, minor }) => ({
            title: shorten(account, 160),
            value: formatNativeAmount(minor, currency),
          }))}
        />
      )}
      {summary.type === "transaction" && summary.posting_count > 2 && (
        <text text={`另有 ${summary.posting_count - 2} 条账户分录，打开记录可查看完整内容。`} />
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
    <section title="今日记录">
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
            <action-button
              variant="ghost"
              label="上一页记录"
              action="records-prev"
              payload={{ offset: Math.max(0, page.offset - page.limit) }}
            />
          ),
          page.offset + page.items.length < page.total && (
            <action-button
              variant="ghost"
              label="下一页记录"
              action="records-next"
              payload={{ offset: page.offset + page.limit }}
            />
          ),
        ]
      )}
    </section>
  );
}
