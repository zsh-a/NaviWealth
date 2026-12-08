import { formatNativeAmount } from "naviwealth-sdk/assets/money";
import { ActionButton, Caption, Card, Stack } from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import type { JSX } from "nsh";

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
    <Card title="净值快照">
      <Caption text="查看每次实际留存的净资产及当时的账户、持仓和汇率。后续账本或行情的变化不会修改已经保存的快照。" />
      <ActionButton label="打开净值快照" action="open-snapshots" />
    </Card>
  );
}

export function Denied(): JSX.Element {
  return (
    <Card title="净值快照">
      <Caption text="允许读取净值快照后，即可查看历史留存记录。权限可在扩展详情中更改。" />
    </Card>
  );
}

export function Pager(props: {
  page: NaviExtension.Page<unknown>;
  prefix: string;
  noun: string;
  label: string;
  disabled?: boolean;
}): JSX.Element {
  return (
    <Stack>
      <Caption
        text={
          (props.page.total === 0
            ? `共 0 ${props.noun}`
            : `第 ${props.page.offset + 1}–${props.page.offset + props.page.items.length} / 共 ${props.page.total} ${props.noun}`) +
          (props.disabled ? " · 上次结果" : "")
        }
      />
      <If when={props.page.offset > 0}>
        <ActionButton
          label={`上一页${props.label}`}
          action={`${props.prefix}-prev`}
          payload={{ offset: Math.max(0, props.page.offset - props.page.limit) }}
          disabled={props.disabled}
        />
      </If>
      <If when={props.page.offset + props.page.items.length < props.page.total}>
        <ActionButton
          label={`下一页${props.label}`}
          action={`${props.prefix}-next`}
          payload={{ offset: props.page.offset + props.page.limit }}
          disabled={props.disabled}
        />
      </If>
    </Stack>
  );
}
