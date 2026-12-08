import { formatNativeAmount } from "naviwealth-sdk/assets/money";
import {
  ActionButton,
  ActionRow,
  AssetActions,
  Caption,
  FlowChart,
  MoneyMetric,
  Ribbon,
  Section,
  Segments,
  Stack,
} from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, palette } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { fontScale, View } from "nsh";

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
              action: `overview-slice-${slice.key}`,
              payload: { key: slice.key },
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
function allocationFlow(
  allocation: Allocation,
  dimension: Dimension,
  key: string | null,
  members: NaviExtension.Page<Member> | null,
  action: ReturnType<typeof AssetActions>,
): JSX.Element | null {
  const rows = slices(allocation, dimension);
  const total = flowValue(BigInt(allocation.total_minor));
  if (total === null || rows.length === 0 || rows.length > 6) {
    return null;
  }
  type Node = NaviExtension.FlowNode & { color: number; dimmed?: boolean };
  const categories: Node[] = [];
  for (const [index, slice] of rows.entries()) {
    const value = flowValue(BigInt(slice.minor));
    if (value === null) {
      return null;
    }
    categories.push({
      key: `slice-${index}`,
      label: name(slice.key),
      value,
      color: index,
      dimmed: key !== null && slice.key !== key,
    });
  }
  const showSlice = (index: number) =>
    action(`allocation-slice-${index}`, { key: rows[index].key });
  if (key === null || members === null) {
    return (
      <FlowChart
        label="可折算正资产构成"
        currency="CNY"
        columns={[[{ key: "total", label: "正资产", value: total, color: 0 }], categories]}
        links={categories.map((node) => ({ from: "total", to: node.key, value: node.value }))}
        onNodePress={(node) => {
          const index = categories.findIndex((item) => item.key === node);
          if (index >= 0) {
            showSlice(index);
          }
        }}
      />
    );
  }
  const selectedIndex = rows.findIndex((slice) => slice.key === key);
  if (selectedIndex < 0) {
    return null;
  }
  const right: Node[] = [];
  const links: NaviExtension.FlowLink[] = [];
  const from = categories[selectedIndex];
  for (const [index, category] of categories.entries()) {
    if (index !== selectedIndex) {
      const aggregate = { ...category, key: `aggregate-${index}`, label: "汇总" };
      right.push(aggregate);
      links.push({ from: category.key, to: aggregate.key, value: aggregate.value });
      continue;
    }
    let displayed = 0n;
    for (const [memberIndex, member] of members.items.entries()) {
      const exact = BigInt(member.cny_minor);
      const value = flowValue(exact);
      if (value === null) {
        return null;
      }
      displayed += exact;
      const node = {
        key: `member-${memberIndex}`,
        label: short(member.name, 20),
        value,
        color: selectedIndex,
      };
      right.push(node);
      links.push({ from: from.key, to: node.key, value });
    }
    const rest = BigInt(rows[selectedIndex].minor) - displayed;
    if (rest > 0n) {
      const value = flowValue(rest);
      if (value === null) {
        return null;
      }
      const node = {
        key: "remaining",
        label: `其余 ${members.total - members.items.length} 项`,
        value,
        color: selectedIndex,
      };
      right.push(node);
      links.push({ from: from.key, to: node.key, value });
    }
  }
  return (
    <FlowChart
      label="资产构成与选中分组成员"
      currency="CNY"
      columns={[categories, right]}
      links={links}
      onNodePress={(node) => {
        if (node.startsWith("slice-") || node.startsWith("aggregate-")) {
          const index = Number(node.split("-").at(-1));
          if (index === selectedIndex) {
            action("allocation-all");
          } else {
            showSlice(index);
          }
        } else if (node.startsWith("member-")) {
          const index = Number(node.split("-").at(-1));
          const member = members.items[index];
          if (member) {
            action(`allocation-${member.kind}-${index}`, { id: member.id });
          }
        }
      }}
    />
  );
}

function MemberRow(props: { member: Member; index: number }): JSX.Element {
  return () => {
    const { member, index } = props;
    return (
      <ActionRow
        label={member.name}
        subtitle={
          member.kind === "holding" ? (member.at_cost ? "成本估值" : "持仓市值") : "账户余额"
        }
        value={formatNativeAmount(member.native_minor, member.currency)}
        action={`allocation-${member.kind}-${index}`}
        payload={{ id: member.id }}
      />
    );
  };
}

export function AllocationPage(props: {
  data: NaviExtension.PortfolioAllocationResult;
}): JSX.Element {
  const action = AssetActions();
  return () => {
    const { data } = props;
    const { allocation, dimension, key, members } = data;
    const rows = slices(allocation, dimension);
    const selected = rows.find((slice) => slice.key === key);
    const chart = allocationFlow(allocation, dimension, key, members, action);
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
              key !== null && (
                <ActionButton label="全部分组" action="allocation-all" variant="ghost" />
              ),
            ]
          ) : (
            <Caption text="没有可折算的正资产。" />
          )}
          {exclusions(allocation)}
        </Section>
        {chart !== null ? (
          <Section title="构成">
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
