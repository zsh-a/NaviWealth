// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { transactionKind } from "./finance-target";
import { money, short, signedMoney, span } from "./format";
import { payload } from "./interaction";
import { type Feature, type FinanceKind, matches, periodLabel } from "./selection";

type Breakdown = Extract<Feature, { route: "finance-breakdown" }>;
type Result = NaviExtension.ReviewFinanceDetail;
type Row = NaviExtension.ReviewFinanceDetailRow;
const PAGE_SIZE = 8;
const LABELS: Record<FinanceKind, string> = {
  "spending-categories": "支出分类",
  "income-categories": "收入分类",
  investment: "投资收益明细",
  openings: "期初录入明细",
  adjustments: "余额调整明细",
  "income-records": "收入记录",
  "spending-records": "支出记录",
};

function query(feature: Breakdown, offset: number): NaviExtension.Output {
  return {
    effect: {
      type: "query",
      id: "finance-detail",
      query: {
        type: "review-finance-detail",
        selection: feature.selection,
        kind: feature.kind,
        page: { offset, limit: PAGE_SIZE },
      },
    },
    state: { offset },
  };
}

function amount(minor: string, present: boolean, currency: NaviExtension.CurrencyCode): string {
  return present ? money(minor, currency) : "—";
}

function rowItem(row: Row, result: Result): { title: string; sub?: string; value: string } {
  switch (row.type) {
    case "category":
      return {
        title: row.name,
        value: amount(row.current_minor, row.current_present, result.selection.currency),
        sub: `前期 ${amount(row.previous_minor, row.previous_present, result.selection.currency)}`,
      };
    case "holding":
      return {
        title: row.name,
        value: signedMoney(row.minor, "CNY"),
        ...(row.id === null ? { sub: "没有可打开的持仓对象" } : {}),
      };
    case "transaction":
      return { title: row.title, sub: row.day, value: signedMoney(row.minor, row.currency) };
  }
}

function RowAction({
  row,
  index,
  kind,
}: {
  row: Row;
  index: number;
  kind: FinanceKind;
}): JSX.Element | null {
  if (row.type === "category" && kind === "spending-categories" && row.current_present) {
    return (
      <button
        label={`查看分类 · ${short(row.name, 52)}`}
        action={`category-spend-${index}`}
        payload={{ account: row.account }}
      />
    );
  }
  if (row.type === "holding" && row.id !== null) {
    return (
      <button
        label={`查看持仓 · ${short(row.name, 52)}`}
        action={`open-holding-${index}`}
        payload={{ id: row.id }}
      />
    );
  }
  if (row.type === "transaction") {
    return (
      <button
        label={`查看记录 · ${short(row.title, 46)}`}
        action={`open-transaction-${index}`}
        payload={{ id: row.id, day: row.day, currency: row.currency }}
      />
    );
  }
  return null;
}

function statusText(status: NaviExtension.ReviewFinanceDetailStatus): string {
  switch (status) {
    case "no-records":
      return "所选期间没有相应记录。";
    case "missing-rates":
      return "缺少汇率，无法计算完整分解。返回财务详情查看汇率入口。";
    case "unavailable":
      return "当前区间暂无法计算这项分解。";
    case "complete":
      return "所选期间没有相应记录。";
  }
}

function Guidance({ result }: { result: Result }): JSX.Element {
  switch (result.kind) {
    case "spending-categories":
    case "income-categories":
      return (
        <stack>
          <text
            text={`金额币种 ${result.selection.currency} · 对比期间 ${span(result.previous)}`}
          />
          <text text="— 表示该期没有记录；0.00 是实际记录净额为零。" />
        </stack>
      );
    case "income-records":
      return <text text="各原币种普通收入记录（不含投资）；不是折算为 CNY 的净资产贡献。" />;
    case "spending-records":
      return <text text="各原币种普通支出记录（不含投资）；不是折算为 CNY 的净资产贡献。" />;
    case "investment":
    case "openings":
    case "adjustments":
      return <text text="净资产贡献 · CNY 折算金额。" />;
  }
}

function BreakdownPage({ result }: { result: Result }): JSX.Element {
  const { page } = result;
  const count =
    page.total === 0
      ? "共 0 项"
      : `第 ${page.offset + 1}–${page.offset + page.items.length} / 共 ${page.total} 项`;
  return (
    <stack>
      <card title={LABELS[result.kind]}>
        <text text={`${periodLabel(result.selection)} · ${span(result.current)}`} />
        <Guidance result={result} />
        {result.status === "complete" && <text text={count} />}
        {result.status !== "complete" || page.items.length === 0 ? (
          <text text={statusText(result.status)} />
        ) : (
          <stack>
            <list items={page.items.map((row) => rowItem(row, result))} />
            {page.items.map((row, index) => RowAction({ row, index, kind: result.kind }))}
            {page.offset > 0 && (
              <button
                label="上一页"
                action="finance-prev"
                payload={{ offset: Math.max(0, page.offset - page.limit) }}
              />
            )}
            {page.offset + page.items.length < page.total && (
              <button
                label="下一页"
                action="finance-next"
                payload={{ offset: page.offset + page.limit }}
              />
            )}
          </stack>
        )}
      </card>
    </stack>
  );
}

function command(command: NaviExtension.Command): NaviExtension.Output {
  return { effect: { type: "command", command } };
}

export function breakdown(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
  feature: Breakdown,
): NaviExtension.Output {
  const stored = api.state.offset;
  const offset = typeof stored === "number" && Number.isInteger(stored) && stored >= 0 ? stored : 0;
  const event = api.event;
  const selection = feature.selection;
  if (event?.type === "action") {
    const data = payload(event);
    if (
      (event.id === "finance-prev" || event.id === "finance-next") &&
      typeof data.offset === "number"
    ) {
      return query(feature, data.offset);
    }
    if (
      feature.kind === "spending-categories" &&
      event.id.startsWith("category-spend-") &&
      typeof data.account === "string"
    ) {
      return command({ type: "open-review-category", selection, category: data.account });
    }
    if (
      feature.kind === "investment" &&
      event.id.startsWith("open-holding-") &&
      typeof data.id === "string"
    ) {
      return command({
        type: "open-review-finance",
        selection,
        target: { type: "holding", id: data.id },
      });
    }
    const kind = transactionKind(feature.kind);
    if (
      kind &&
      event.id.startsWith("open-transaction-") &&
      typeof data.id === "string" &&
      typeof data.day === "string" &&
      (data.currency === "CNY" || data.currency === "USD" || data.currency === "HKD")
    ) {
      return command({
        type: "open-review-finance",
        selection,
        target: { type: "transaction", kind, id: data.id, day: data.day, currency: data.currency },
      });
    }
  }
  if (
    event?.type === "query-result" &&
    event.id === "finance-detail" &&
    event.query === "review-finance-detail"
  ) {
    const result = event.value;
    if (
      !matches(selection, result.selection) ||
      feature.kind !== result.kind ||
      result.page.offset !== offset ||
      result.page.limit !== PAGE_SIZE
    ) {
      throw new Error("Unexpected Finance detail reply");
    }
    // A native edit can shrink the underlying list while this page is
    // mounted. Retain the closest existing page, not an empty stale offset.
    if (offset > 0 && offset >= result.page.total) {
      return query(
        feature,
        Math.max(0, Math.floor((result.page.total - 1) / PAGE_SIZE) * PAGE_SIZE),
      );
    }
    return { views: [{ slot, view: BreakdownPage({ result }) }] };
  }
  return query(feature, offset);
}
