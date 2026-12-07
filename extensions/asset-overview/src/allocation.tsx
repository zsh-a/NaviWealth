import type { JSX } from "nsh";
import { fontScale, View } from "nsh";
import { formatNativeAmount } from "../../native-sdk/assets/money";
import {
  ActionButton,
  ActionRow,
  Caption,
  Facts,
  FlowChart,
  MoneyMetric,
  Ribbon,
  Section,
  Segments,
  Stack,
} from "../../native-sdk/assets/ui";
import { DesignText, palette } from "../../native-sdk/ui";

type Allocation = NaviExtension.PortfolioAllocationSummary;
type Slice = NaviExtension.PortfolioAllocationSlice;
type Dimension = NaviExtension.PortfolioAllocationDimension;
type Member = NaviExtension.PortfolioAllocationMember;
export const ALLOCATION_PAGE_SIZE = 5;

const LABELS: Partial<Record<string, string>> = {
  holdings: "持仓",
  bank: "银行账户",
  wallet: "电子钱包",
  cash: "现金",
  brokerage: "券商现金",
  "unclassified-cash": "资金账户",
};
function name(key: string): string {
  return LABELS[key] ?? key;
}
function short(text: string, max: number): string {
  const chars = [...text];
  return chars.length > max ? `${chars.slice(0, max - 1).join("")}…` : text;
}
function share(slice: Slice): string {
  return `${(slice.share_tenths / 10).toFixed(1)}%`;
}
export function slices(allocation: Allocation, dimension: Dimension): Slice[] {
  return dimension === "type" ? allocation.by_type : allocation.by_currency;
}
function exclusions(allocation: Allocation, debt = true): JSX.Element[] {
  const rows: JSX.Element[] = [];
  if (allocation.excluded_currencies.length) {
    rows.push(
      <Caption
        text={`缺少 ${allocation.excluded_currencies.join("、")} 汇率，相关资产未计入分布。`}
      />,
    );
  }
  if (allocation.negative_asset_accounts > 0) {
    rows.push(
      <Caption text={`${allocation.negative_asset_accounts} 个负资产余额未计入正资产分布。`} />,
    );
  }
  if (debt && allocation.debt_minor !== "0") {
    rows.push(<Caption text={`负债另计 ${formatNativeAmount(allocation.debt_minor, "CNY")}`} />);
  }
  return rows;
}

export function AllocationOverview(props: {
  allocation: Allocation;
  dimension: Dimension | null;
}): JSX.Element | null {
  return () => {
    const p = palette();
    const { allocation, dimension } = props;
    const active =
      dimension ??
      (allocation.by_type.length >= 2
        ? "type"
        : allocation.by_currency.length >= 2
          ? "currency"
          : "type");
    const rows = slices(allocation, active);
    const notes = exclusions(allocation, false);
    if (rows.length === 0 && notes.length === 0) {
      return null;
    }
    return (
      <Stack gap={14}>
        <View style={{ height: 0.5, backgroundColor: p().line }} />
        <View
          style={{
            flexDirection: fontScale() > 1.2 ? "column" : "row",
            justifyContent: "space-between",
            alignItems: fontScale() > 1.2 ? "stretch" : "center",
          }}
        >
          {rows.length > 0 ? (
            <ActionButton label="资产分布" action="open-allocation" variant="ghost" />
          ) : (
            <DesignText variant="headline">资产分布</DesignText>
          )}
          <View style={{ width: fontScale() > 1.2 ? "100%" : 144 }}>
            <Segments
              options={[
                {
                  label: "按类型",
                  selected: active === "type",
                  action: "overview-allocation-type",
                },
                {
                  label: "按币种",
                  selected: active === "currency",
                  action: "overview-allocation-currency",
                },
              ]}
            />
          </View>
        </View>
        {rows.length > 0 ? (
          <Ribbon
            items={rows.map((slice) => ({
              label: name(slice.key),
              value: slice.share_tenths,
              share: share(slice),
              amount: formatNativeAmount(slice.minor, "CNY"),
            }))}
          />
        ) : (
          <Caption text="暂无可折算的正资产。" />
        )}
        {notes}
      </Stack>
    );
  };
}

const FLOW_MAX = 1_000_000_000_000n;
function flowValue(minor: bigint): number | null {
  return minor > 0n && minor <= FLOW_MAX ? Number(minor) : null;
}
/** Every Sankey link is an exact integer minor unit. Large amounts retain
 * the exact table below rather than substituting a lossy chart. */
function allocationFlow(allocation: Allocation, dimension: Dimension): JSX.Element | null {
  const total = flowValue(BigInt(allocation.total_minor));
  const rows = slices(allocation, dimension);
  if (total === null || rows.length === 0 || rows.length > 6) {
    return null;
  }
  const nodes: NaviExtension.FlowNode[] = [];
  for (const [index, slice] of rows.entries()) {
    const value = flowValue(BigInt(slice.minor));
    if (value === null) {
      return null;
    }
    nodes.push({ key: `slice-${index}`, label: name(slice.key), value });
  }
  return (
    <FlowChart
      label="可折算正资产分布"
      currency="CNY"
      unit="CNY"
      columns={[[{ key: "total", label: "正资产", value: total }], nodes]}
      links={nodes.map((node) => ({ from: "total", to: node.key, value: node.value }))}
    />
  );
}
function memberFlow(slice: Slice, page: NaviExtension.Page<Member>): JSX.Element | null {
  const total = flowValue(BigInt(slice.minor));
  if (total === null || page.items.length === 0) {
    return null;
  }
  const nodes: NaviExtension.FlowNode[] = [];
  let displayed = 0n;
  for (const [index, member] of page.items.entries()) {
    const minor = BigInt(member.cny_minor);
    const value = flowValue(minor);
    if (value === null) {
      return null;
    }
    displayed += minor;
    nodes.push({ key: `member-${index}`, label: short(member.name, 24), value });
  }
  const rest = BigInt(slice.minor) - displayed;
  const others = page.total - page.items.length;
  if (rest < 0n || rest > 0n !== others > 0) {
    return null;
  }
  if (others > 0) {
    const value = flowValue(rest);
    if (value === null) {
      return null;
    }
    nodes.push({ key: "other", label: `其余 ${others} 项`, value });
  }
  if (nodes.length > 6) {
    return null;
  }
  return (
    <FlowChart
      label="本页成员及其余资产"
      currency="CNY"
      unit="CNY"
      columns={[[{ key: "slice", label: name(slice.key), value: total }], nodes]}
      links={nodes.map((node) => ({ from: "slice", to: node.key, value: node.value }))}
    />
  );
}

function MemberRow(props: { member: Member; index: number }): JSX.Element {
  return () => {
    const { member, index } = props;
    return (
      <Stack>
        <ActionRow
          label={member.name}
          action={`allocation-${member.kind}-${index}`}
          payload={{ id: member.id }}
        />
        <Facts
          items={[
            {
              title:
                member.kind === "holding" ? (member.at_cost ? "成本估值" : "持仓市值") : "账户余额",
              value: formatNativeAmount(member.native_minor, member.currency),
            },
            ...(member.currency === "CNY"
              ? []
              : [{ title: "折算 CNY", value: formatNativeAmount(member.cny_minor, "CNY") }]),
          ]}
        />
      </Stack>
    );
  };
}

export function AllocationPage(props: {
  data: NaviExtension.PortfolioAllocationResult;
}): JSX.Element {
  return () => {
    const { data } = props;
    const { allocation, dimension, key, members } = data;
    const rows = slices(allocation, dimension);
    const selected = rows.find((slice) => slice.key === key);
    const chart =
      selected && members ? memberFlow(selected, members) : allocationFlow(allocation, dimension);
    return (
      <Stack testID="native-assets-allocation">
        <Section>
          <Caption text={data.day} />
          <MoneyMetric
            scale="display"
            minor={allocation.total_minor}
            currency="CNY"
            label="可折算正资产"
            testID="allocation-total"
          />
          <Segments
            options={[
              { label: "按类型", selected: dimension === "type", action: "allocation-type" },
              {
                label: "按币种",
                selected: dimension === "currency",
                action: "allocation-currency",
              },
            ]}
          />
          <Caption text={dimension === "type" ? "当前按资产类型" : "当前按原币种"} />
          {rows.length > 0 ? (
            [
              <Ribbon
                items={rows.map((slice, index) => ({
                  label: name(slice.key),
                  value: slice.share_tenths,
                  share: share(slice),
                  amount: formatNativeAmount(slice.minor, "CNY"),
                  action: `allocation-slice-${index}`,
                  payload: { key: slice.key },
                  selected: slice.key === key,
                }))}
              />,
              key !== null && <ActionRow label="全部分组" action="allocation-all" />,
            ]
          ) : (
            <Caption text="没有可折算的正资产。" />
          )}
          {exclusions(allocation)}
          <Caption text="只计算正资产占比；金额为实际估值，不包含负债或负余额。" />
        </Section>
        {chart !== null ? (
          <Section title={selected ? "资产在哪里" : "资产构成"}>
            {chart}
            {selected && members && members.total > members.items.length && (
              <Caption text="显示本页成员，其余成员合并为一项。下方可逐页查看。" />
            )}
          </Section>
        ) : (
          rows.length > 0 && (
            <Caption text="金额超出图形精确范围或当前分组为空；分组与成员明细保留完整金额。" />
          )
        )}
        {selected && members && (
          <Section title={name(selected.key)}>
            <Caption text={`${share(selected)} · ${formatNativeAmount(selected.minor, "CNY")}`} />
            <Caption
              text={
                members.total === 0
                  ? "暂无成员"
                  : `第 ${members.offset + 1}–${members.offset + members.items.length} 个 / 共 ${members.total} 个成员`
              }
            />
            {members.items.map((member, index) => (
              <MemberRow member={member} index={index} />
            ))}
            {members.offset > 0 && (
              <ActionButton
                variant="ghost"
                label="上一页成员"
                action="allocation-prev"
                payload={{ offset: Math.max(0, members.offset - members.limit) }}
              />
            )}
            {members.offset + members.items.length < members.total && (
              <ActionButton
                variant="ghost"
                label="下一页成员"
                action="allocation-next"
                payload={{ offset: members.offset + members.limit }}
              />
            )}
          </Section>
        )}
      </Stack>
    );
  };
}
