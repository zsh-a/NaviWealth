import { displayAmount, formatNativeAmount } from "naviwealth-sdk/assets/money";
import {
  ActionButton,
  ActionRow,
  AssetActions,
  Caption,
  FlowChart,
  MoneyMetric,
  Ribbon,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  ContinuousList,
  DesignIcon,
  DesignText,
  FocusBand,
  Hairline,
  palette,
  Tabs,
} from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, fontScale, View, windowSize } from "nsh";

import { Button } from "nsh/base";
import type { AssetPages } from "./continuous";
import { tr } from "./i18n";

type Allocation = NaviExtension.PortfolioAllocationSummary;
type Slice = NaviExtension.PortfolioAllocationSlice;
type Dimension = NaviExtension.PortfolioAllocationDimension;
type Member = NaviExtension.PortfolioAllocationMember;
export const ALLOCATION_PAGE_SIZE = 5;

const LABELS: Partial<Record<string, string>> = {
  holdings: tr("持仓"),
  bank: tr("银行账户"),
  wallet: tr("电子钱包"),
  cash: tr("现金"),
  brokerage: tr("券商现金"),
  "unclassified-cash": tr("资金账户"),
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
function exclusions(allocation: Allocation, detail = true): JSX.Element[] {
  const rows: JSX.Element[] = [];
  if (detail && allocation.excluded_currencies.length) {
    rows.push(
      <Caption
        text={tr("缺少 %{v} 汇率，相关资产未计入分布。", {
          v: allocation.excluded_currencies.join(tr("、")),
        })}
      />,
    );
  }
  if (allocation.negative_asset_accounts > 0) {
    rows.push(
      <Caption
        text={tr("分布不含 %{n} 个账户的负余额：%{v}", {
          n: allocation.negative_asset_accounts,
          v: Object.entries(allocation.negative_balances)
            .map(([code, minor]) => displayAmount(minor, code))
            .join(tr("、")),
        })}
      />,
    );
  }
  if (detail && allocation.debt_minor !== "0") {
    rows.push(
      <Caption text={tr("负债另计 %{v}", { v: displayAmount(allocation.debt_minor, "CNY") })} />,
    );
  }
  return rows;
}

const DIMENSIONS = [
  { value: "type", label: tr("按类型") },
  { value: "currency", label: tr("按币种") },
] as const;
const OVERVIEW_DIMENSIONS = DIMENSIONS.map((item) => ({
  ...item,
  id: `overview-allocation-${item.value}`,
}));
const DETAIL_DIMENSIONS = DIMENSIONS.map((item) => ({ ...item, id: `allocation-${item.value}` }));

export function AllocationOverview(props: {
  allocation: Allocation;
  dimension: Dimension;
}): JSX.Element | null {
  const p = palette();
  const action = AssetActions();
  const allocation = () => props.allocation;
  const active = () => props.dimension;
  const rows = computed(() => slices(allocation(), active()));
  const notes = () => exclusions(allocation(), false);
  const narrow = () => windowSize().width < 360 * fontScale();
  const distributed = () => allocation().by_type.length > 1 || allocation().by_currency.length > 1;
  const visible = () => rows().length > 0;
  return (
    <If when={visible()}>
      <Stack gap={6}>
        <View style={{ height: 0.5, backgroundColor: p().line }} />
        {!distributed() ? (
          <ActionRow label={tr("资产分布")} value={name(rows()[0].key)} action="open-allocation" />
        ) : (
          <View
            style={{
              flexDirection: narrow() ? "column" : "row",
              justifyContent: "space-between",
              alignItems: narrow() ? "stretch" : "center",
            }}
          >
            <Button
              testID="extension-action-open-allocation"
              accessibilityLabel={tr("资产分布")}
              onPress={() => action("open-allocation")}
              activeStyle={{ opacity: 0.65 }}
              style={{
                flexDirection: "row",
                alignItems: "center",
                gap: 5,
                minHeight: 48,
                backgroundColor: "transparent",
              }}
            >
              <DesignText variant="headline">{tr("资产分布")}</DesignText>
              <DesignIcon icon="chevron" size={15} tone="muted" />
            </Button>
            <View style={{ width: narrow() ? "100%" : 172 }}>
              <Tabs
                selected={active()}
                options={OVERVIEW_DIMENSIONS}
                onChange={(value) => action(`overview-allocation-${value}`)}
              />
            </View>
          </View>
        )}
        {rows().length > 1 && (
          <Ribbon
            detailed={narrow()}
            items={rows().map((slice) => ({
              label: name(slice.key),
              value: slice.share_tenths,
              share: share(slice),
              amount: formatNativeAmount(slice.minor, "CNY"),
              action: `overview-slice-${slice.key}`,
              payload: { key: slice.key },
            }))}
          />
        )}
        {distributed() && rows().length === 1 && <Caption text={name(rows()[0].key)} />}
        {notes()}
      </Stack>
    </If>
  );
}

const FLOW_MAX = 1_000_000_000_000n;
function flowValue(minor: bigint): number | null {
  return minor > 0n && minor <= FLOW_MAX ? Number(minor) : null;
}
type AllocationNode = NaviExtension.FlowNode & { color: number; dimmed?: boolean };
type AllocationFlowModel = {
  label: string;
  columns: AllocationNode[][];
  links: NaviExtension.FlowLink[];
  onNodePress: (node: string) => void;
};
/** Every Sankey link is an exact integer minor unit. Large amounts retain
 * the exact table below rather than substituting a lossy chart. */
function allocationFlow(
  allocation: Allocation,
  dimension: Dimension,
  key: string | null,
  members: NaviExtension.Page<Member> | null,
  action: ReturnType<typeof AssetActions>,
): AllocationFlowModel | null {
  const rows = slices(allocation, dimension);
  const total = flowValue(BigInt(allocation.total_minor));
  if (total === null || rows.length === 0 || rows.length > 6) {
    return null;
  }
  const categories: AllocationNode[] = [];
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
    return {
      label: tr("可折算正资产构成"),
      columns: [[{ key: "total", label: tr("正资产"), value: total, color: 0 }], categories],
      links: categories.map((node) => ({ from: "total", to: node.key, value: node.value })),
      onNodePress: (node) => {
        const index = categories.findIndex((item) => item.key === node);
        if (index >= 0) {
          showSlice(index);
        }
      },
    };
  }
  const selectedIndex = rows.findIndex((slice) => slice.key === key);
  if (selectedIndex < 0) {
    return null;
  }
  const right: AllocationNode[] = [];
  const links: NaviExtension.FlowLink[] = [];
  const from = categories[selectedIndex];
  for (const [index, category] of categories.entries()) {
    if (index !== selectedIndex) {
      const aggregate = { ...category, key: `aggregate-${index}`, label: tr("汇总") };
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
        label: tr("其余 %{v} 项", { v: members.total - members.items.length }),
        value,
        color: selectedIndex,
      };
      right.push(node);
      links.push({ from: from.key, to: node.key, value });
    }
  }
  return {
    label: tr("资产构成与选中分组成员"),
    columns: [categories, right],
    links,
    onNodePress: (node) => {
      if (node.startsWith("slice-") || node.startsWith("aggregate-")) {
        const index = Number(node.split("-").at(-1));
        if (index === selectedIndex) {
          if (rows.length > 1) {
            action("allocation-all");
          }
        } else if (rows[index]) {
          showSlice(index);
        }
      } else if (node.startsWith("member-")) {
        const index = Number(node.split("-").at(-1));
        const member = members.items[index];
        if (member) {
          action(`allocation-${member.kind}-${index}`, { id: member.id });
        }
      }
    },
  };
}

function MemberRow(props: { member: Member; index: number }): JSX.Element {
  return () => {
    const { member, index } = props;
    return (
      <ActionRow
        label={member.name}
        subtitle={
          member.kind === "holding"
            ? member.at_cost
              ? tr("成本估值")
              : tr("持仓市值")
            : tr("账户余额")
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
  dimension: Dimension;
  members: AssetPages<Member>;
  previous: boolean;
  loading: boolean;
}): JSX.Element {
  const action = AssetActions();
  const data = () => props.data;
  const allocation = () => data().allocation;
  const rows = computed(() => slices(allocation(), data().dimension));
  const selected = computed(() => rows().find((slice) => slice.key === data().key));
  const hasSplit = () => rows().length > 1 || (data().members?.total ?? 0) > 1;
  const chart = computed(() =>
    hasSplit()
      ? allocationFlow(allocation(), data().dimension, data().key, data().members, action)
      : null,
  );
  const periodStatus = () => {
    if (!props.previous) {
      return civilDate(data().day);
    }
    const label = data().dimension === "type" ? tr("按类型") : tr("按币种");
    return tr("%{v} · %{v1}（%{label}）", {
      v: civilDate(data().day),
      v1: props.loading ? tr("读取中") : tr("上次结果"),
      label,
    });
  };
  return (
    <Stack testID="native-assets-allocation" gap={20}>
      <FocusBand>
        <View
          style={{
            flexDirection: "row",
            justifyContent: "space-between",
            flexWrap: "wrap",
            alignItems: "baseline",
            gap: 6,
          }}
        >
          <DesignText variant="subhead" tone="muted">
            {tr("可折算正资产")}
          </DesignText>
          <Caption text={periodStatus()} />
        </View>
        <MoneyMetric
          scale="display"
          minor={allocation().total_minor}
          currency="CNY"
          testID="allocation-total"
        />
        <Tabs
          selected={props.dimension}
          options={DETAIL_DIMENSIONS}
          onChange={(value) => action(`allocation-${value}`)}
        />
        {rows().length > 1 && (
          <>
            <Ribbon
              detailed
              items={rows().map((slice, index) => ({
                label: name(slice.key),
                value: slice.share_tenths,
                share: share(slice),
                amount: formatNativeAmount(slice.minor, "CNY"),
                action: `allocation-slice-${index}`,
                payload: { key: slice.key },
                selected: slice.key === data().key,
              }))}
            />
            {data().key !== null && (
              <ActionButton label={tr("全部分组")} action="allocation-all" variant="ghost" />
            )}
          </>
        )}
        {rows().length === 0 && <Caption text={tr("没有可折算的正资产。")} />}
        {exclusions(allocation())}
      </FocusBand>
      <If when={chart() !== null}>
        <Section title={tr("构成")}>
          <FlowChart
            label={chart()?.label ?? tr("资产构成")}
            currency="CNY"
            columns={chart()?.columns ?? []}
            links={chart()?.links ?? []}
            onNodePress={(node) => chart()?.onNodePress(node)}
          />
          {() => {
            const members = data().members;
            return selected() && members && members.total > members.items.length ? (
              <Caption text={tr("图中展示主要成员，其余成员合并为一项。完整列表见下方。")} />
            ) : null;
          }}
        </Section>
      </If>
      {chart() === null && hasSplit() && (
        <Caption text={tr("金额超出图形精确范围或当前分组为空；分组与成员明细保留完整金额。")} />
      )}
      {() => {
        const slice = selected();
        const { members } = data();
        return slice && members ? (
          <>
            <Hairline />
            <Section
              title={rows().length === 1 ? `${name(slice.key)} · ${share(slice)}` : name(slice.key)}
            >
              {props.previous ? (
                <Caption text={tr("正在读取所选分组…")} />
              ) : (
                <ContinuousList
                  items={props.members.items()}
                  keyExtractor={(member) => `${member.kind}:${member.id}`}
                  resource={props.members}
                  testID="allocation"
                  empty={<Caption text={tr("暂无成员")} />}
                >
                  {(member, index) => (
                    <Stack gap={0}>
                      {index() > 0 && <Hairline />}
                      <MemberRow member={member()} index={index()} />
                    </Stack>
                  )}
                </ContinuousList>
              )}
            </Section>
          </>
        ) : null;
      }}
    </Stack>
  );
}
