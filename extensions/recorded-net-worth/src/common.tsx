import { ActionButton, ActionRow, Caption, Section, Stack } from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import type { JSX } from "nsh";
import { View } from "nsh";

export type Period = NaviExtension.HoldingPeriod;
export const PAGE_SIZE = 8;
export const PERIODS: readonly { value: Period; label: string; shortLabel?: string }[] = [
  { value: "week", label: "近 7 天", shortLabel: "7天" },
  { value: "month", label: "近 30 天", shortLabel: "30天" },
  { value: "quarter", label: "近 90 天", shortLabel: "90天" },
  { value: "year-to-date", label: "今年以来", shortLabel: "今年" },
  { value: "year", label: "近 1 年", shortLabel: "1年" },
  { value: "all", label: "全部" },
];

export function missingLabel(currencies: readonly string[]): string {
  return `缺少汇率：${currencies.join("、")}`;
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
    <Section title="净值快照">
      <Caption text="查看历史留存的净资产及当时的账户、持仓和汇率，后续账本变化不影响原记录。" />
      <ActionRow label="打开净值快照" action="open-snapshots" />
    </Section>
  );
}

export function Denied(): JSX.Element {
  return (
    <Section title="净值快照">
      <Caption text="允许读取净值快照后，即可查看历史留存记录。权限可在扩展详情中更改。" />
    </Section>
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
    <Stack gap={4}>
      <Caption
        text={
          (props.page.total === 0
            ? `共 0 ${props.noun}`
            : `第 ${props.page.offset + 1}–${props.page.offset + props.page.items.length} / 共 ${props.page.total} ${props.noun}`) +
          (props.disabled ? " · 上次结果" : "")
        }
      />
      <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 8 }}>
        <If when={props.page.offset > 0}>
          <ActionButton
            label={`上一页${props.label}`}
            action={`${props.prefix}-prev`}
            payload={{ offset: Math.max(0, props.page.offset - props.page.limit) }}
            variant="ghost"
            disabled={props.disabled}
          />
        </If>
        <If when={props.page.offset + props.page.items.length < props.page.total}>
          <ActionButton
            label={`下一页${props.label}`}
            action={`${props.prefix}-next`}
            payload={{ offset: props.page.offset + props.page.limit }}
            variant="ghost"
            disabled={props.disabled}
          />
        </If>
      </View>
    </Stack>
  );
}
