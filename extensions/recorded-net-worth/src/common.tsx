import { formatNativeAmount } from "../../sdk/format";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";

export type Period = NaviExtension.HoldingPeriod;
export const PAGE_SIZE = 8;
export const PERIODS: readonly { value: Period; label: string }[] = [
  { value: "week", label: "近 7 天" },
  { value: "month", label: "近 30 天" },
  { value: "quarter", label: "近 90 天" },
  { value: "year-to-date", label: "今年以来" },
  { value: "year", label: "近 1 年" },
  { value: "all", label: "全部" },
];

export function missingLabel(currencies: readonly string[]): string {
  return `缺少汇率：${currencies.join("、")}`;
}

/** A partial observation is only the known CNY amount, never a complete net value. */
export function summaryValue(summary: NaviExtension.SnapshotSummary): string {
  const kind = summary.missing_currencies.length === 0 ? "净值" : "已知金额";
  return `${kind} ${formatNativeAmount(summary.net_minor, "CNY")}`;
}

export function sourceLabel(source: string): string {
  switch (source) {
    case "manual":
      return "手动录入";
    case "base":
      return "本位币";
    case "cost":
      return "按成本";
    case "tencent":
      return "腾讯行情";
    case "tencent:raw":
      return "腾讯未复权收盘价";
    case "frankfurter:ecb":
      return "欧洲央行";
    case "dated":
      return "来源未知";
    default:
      return source;
  }
}

export function Entry(): JSX.Element {
  return (
    <card title="净值快照">
      <text text="查看每次实际留存的净资产及当时的账户、持仓和汇率。后续账本或行情的变化不会修改已经保存的快照。" />
      <button label="打开净值快照" action="open-snapshots" />
    </card>
  );
}

export function Denied(): JSX.Element {
  return (
    <card title="净值快照">
      <text text="允许读取净值快照后，即可查看历史留存记录。权限可在扩展详情中更改。" />
    </card>
  );
}

export function NativeDetail(): JSX.Element {
  return <button label="打开原生净值快照" action="native-detail" />;
}

export function Pager({
  page,
  prefix,
  noun,
  label,
}: {
  page: NaviExtension.Page<unknown>;
  prefix: string;
  noun: string;
  label: string;
}): JSX.Element {
  return (
    <stack>
      <text
        text={
          page.total === 0
            ? `共 0 ${noun}`
            : `第 ${page.offset + 1}–${page.offset + page.items.length} / 共 ${page.total} ${noun}`
        }
      />
      {page.offset > 0 && (
        <button
          label={`上一页${label}`}
          action={`${prefix}-prev`}
          payload={{ offset: Math.max(0, page.offset - page.limit) }}
        />
      )}
      {page.offset + page.items.length < page.total && (
        <button
          label={`下一页${label}`}
          action={`${prefix}-next`}
          payload={{ offset: page.offset + page.limit }}
        />
      )}
    </stack>
  );
}
