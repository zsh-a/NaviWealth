import { displayAmount, formatNativeAmount } from "naviwealth-sdk/assets/money";
import {
  ActionButton,
  ActionRow,
  AssetActions,
  Caption,
  FlowChart,
  HistoryDisclosure,
  MoneyMetric,
  Ribbon,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  ContinuousList,
  DesignText,
  FocusBand,
  Hairline,
  Tabs,
  useSwitchHint,
} from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, signal, View } from "nsh";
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
  brokerage: tr("证券资金"),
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
const DETAIL_DIMENSIONS = DIMENSIONS.map((item) => ({ ...item, id: `allocation-${item.value}` }));

export function AllocationOverview(props: {
  allocation: Allocation;
  dimension: Dimension;
}): JSX.Element | null {
  const allocation = () => props.allocation;
  const active = () => props.dimension;
  const rows = computed(() => slices(allocation(), active()));
  const notes = () => exclusions(allocation(), false);
  const distributed = () => allocation().by_type.length > 1 || allocation().by_currency.length > 1;
  const visible = () => distributed() || (rows()[0]?.member_count ?? 0) > 1;
  return (
    <If when={visible()}>
      <Stack gap={0}>
        <Hairline />
        <ActionRow
          label={tr("资产分布")}
          value={distributed() ? undefined : name(rows()[0].key)}
          id="open-allocation"
          run={{
            type: "open-page",
            route: "allocation",
            params: { dimension: active(), group: "" },
          }}
        />
        {rows().length > 1 && (
          <Ribbon
            items={rows().map((slice) => ({
              label: name(slice.key),
              value: slice.share_tenths,
              share: share(slice),
              amount: formatNativeAmount(slice.minor, "CNY"),
              id: `overview-slice-${slice.key}`,
              run: {
                type: "open-page" as const,
                route: "allocation",
                params: { dimension: active(), group: slice.key },
              },
            }))}
          />
        )}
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
  select: (key: string | null) => void,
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
  const actions = new Map<string, () => void>();
  for (const [i, row] of rows.entries()) {
    const choose = () => {
      if (row.key !== key || rows.length > 1) {
        select(row.key === key ? null : row.key);
      }
    };
    actions.set(categories[i].key, choose);
    actions.set(`aggregate-${i}`, choose);
  }
  if (!key || !members) {
    return null;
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
      actions.set(`member-${memberIndex}`, () => action(openMember(member)));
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
    onNodePress: (node) => actions.get(node)?.(),
  };
}

function openMember(member: Member): NaviExtension.Command {
  return member.kind === "holding"
    ? { type: "open-holding", id: member.id }
    : { type: "open-account", id: member.id };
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
        value={formatNativeAmount(member.cny_minor, "CNY")}
        valueDetail={
          member.currency === "CNY"
            ? undefined
            : formatNativeAmount(member.native_minor, member.currency)
        }
        id={`allocation-${member.kind}-${index}`}
        run={openMember(member)}
      />
    );
  };
}

export function AllocationPage(props: {
  data: NaviExtension.PortfolioAllocationResult;
  dimension: Dimension;
  select: (key: string | null) => void;
  changeDimension: (value: Dimension) => void;
  members: AssetPages<Member>;
}): JSX.Element {
  const action = AssetActions();
  const data = () => props.data;
  const allocation = () => data().allocation;
  const rows = computed(() => slices(allocation(), data().dimension));
  const selected = computed(() => rows().find((slice) => slice.key === data().key));
  const expanded = signal<string | null>(null);
  const selection = () => `${data().dimension}:${data().key}`;
  const hasSplit = () =>
    rows().length > 1 && selected() !== undefined && (data().members?.total ?? 0) > 1;
  const chart = computed(() =>
    hasSplit()
      ? allocationFlow(
          allocation(),
          data().dimension,
          data().key,
          data().members,
          action,
          props.select,
        )
      : null,
  );
  const hint = useSwitchHint(props.members);
  const periodStatus = () => {
    if (!hint()) {
      return civilDate(data().day);
    }
    const label = data().dimension === "type" ? tr("按类型") : tr("按币种");
    return tr("%{v} · %{v1}（%{label}）", {
      v: civilDate(data().day),
      v1: hint() === "updating" ? tr("读取中") : tr("上次结果"),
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
          onChange={(value) => {
            if (value === "type" || value === "currency") {
              props.changeDimension(value);
            }
          }}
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
                id: `allocation-slice-${index}`,
                run: () => props.select(slice.key),
                selected: slice.key === data().key,
              }))}
            />
            {data().key !== null && (
              <ActionButton
                label={tr("全部分组")}
                id="allocation-all"
                run={() => props.select(null)}
                variant="ghost"
              />
            )}
          </>
        )}
        {rows().length === 0 && <Caption text={tr("没有可折算的正资产。")} />}
        {exclusions(allocation())}
      </FocusBand>
      <If when={hasSplit()}>
        <Stack gap={0}>
          <HistoryDisclosure
            id="allocation-flow"
            title={tr("资产构成")}
            expanded={expanded() === selection()}
            toggle={() => expanded.set(expanded() === selection() ? null : selection())}
          >
            <If when={chart() !== null}>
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
            </If>
            {chart() === null && (
              <Caption
                text={tr("金额超出图形精确范围或当前分组为空；分组与成员明细保留完整金额。")}
              />
            )}
          </HistoryDisclosure>
        </Stack>
      </If>
      {() => {
        const slice = selected();
        const { members } = data();
        return slice && members ? (
          <>
            <Hairline />
            <Section
              title={rows().length === 1 ? `${name(slice.key)} · ${share(slice)}` : name(slice.key)}
            >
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
            </Section>
          </>
        ) : null;
      }}
    </Stack>
  );
}
