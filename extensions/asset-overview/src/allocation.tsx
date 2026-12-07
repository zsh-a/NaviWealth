import { formatNativeAmount } from "../../sdk/format";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";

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
function composition(allocation: Allocation, dimension: Dimension): JSX.Element {
  return (
    <bars
      items={slices(allocation, dimension).map((slice) => ({
        label: name(slice.key),
        value: slice.share_tenths,
        max: 1000,
        display: `${share(slice)} · ${formatNativeAmount(slice.minor, "CNY")}`,
      }))}
    />
  );
}
function exclusions(allocation: Allocation): JSX.Element[] {
  const rows: JSX.Element[] = [];
  if (allocation.excluded_currencies.length) {
    rows.push(
      <text
        text={`缺少 ${allocation.excluded_currencies.join("、")} 汇率，相关资产未计入分布。`}
      />,
    );
  }
  if (allocation.negative_asset_accounts > 0) {
    rows.push(
      <text text={`${allocation.negative_asset_accounts} 个负资产余额未计入正资产分布。`} />,
    );
  }
  if (allocation.debt_minor !== "0") {
    rows.push(<text text={`负债另计 ${formatNativeAmount(allocation.debt_minor, "CNY")}`} />);
  }
  return rows;
}

export function AllocationOverview({
  allocation,
  dimension,
}: {
  allocation: Allocation;
  dimension: Dimension | null;
}): JSX.Element | null {
  const active =
    dimension ??
    (allocation.by_type.length >= 2
      ? "type"
      : allocation.by_currency.length >= 2
        ? "currency"
        : "type");
  const rows = slices(allocation, active);
  const notes = exclusions(allocation);
  if (rows.length === 0 && notes.length === 0) {
    return null;
  }
  return (
    <section title="资产分布">
      <segments
        options={[
          { label: "按类型", selected: active === "type", action: "overview-allocation-type" },
          {
            label: "按币种",
            selected: active === "currency",
            action: "overview-allocation-currency",
          },
        ]}
      />
      {rows.length > 0 ? (
        <ribbon
          items={rows.map((slice) => ({
            label: name(slice.key),
            value: slice.share_tenths,
            max: 1000,
            display: `${share(slice)} · ${formatNativeAmount(slice.minor, "CNY")}`,
          }))}
        />
      ) : (
        <text text="暂无可折算的正资产。" />
      )}
      <text text="按估值汇率折算的正资产占比。" />
      {notes}
      {rows.length > 0 && (
        <action-button label="查看资产分布" action="open-allocation" variant="ghost" />
      )}
    </section>
  );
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
    <sankey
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
    <sankey
      label="本页成员及其余资产"
      currency="CNY"
      unit="CNY"
      columns={[[{ key: "slice", label: name(slice.key), value: total }], nodes]}
      links={nodes.map((node) => ({ from: "slice", to: node.key, value: node.value }))}
    />
  );
}

function MemberRow({ member, index }: { member: Member; index: number }): JSX.Element {
  return (
    <stack>
      <action-row
        label={member.name}
        action={`allocation-${member.kind}-${index}`}
        payload={{ id: member.id }}
      />
      <list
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
    </stack>
  );
}

export function AllocationPage({
  data,
}: {
  data: NaviExtension.PortfolioAllocationResult;
}): JSX.Element {
  const { allocation, dimension, key, members } = data;
  const rows = slices(allocation, dimension);
  const selected = rows.find((slice) => slice.key === key);
  const chart =
    selected && members ? memberFlow(selected, members) : allocationFlow(allocation, dimension);
  return (
    <stack>
      <section title="资产分布">
        <text text={data.day} />
        <figure
          scale="lead"
          value={formatNativeAmount(allocation.total_minor, "CNY")}
          label="可折算正资产"
        />
        <segments
          options={[
            { label: "按类型", selected: dimension === "type", action: "allocation-type" },
            { label: "按币种", selected: dimension === "currency", action: "allocation-currency" },
          ]}
        />
        <text text={dimension === "type" ? "当前按资产类型" : "当前按原币种"} />
        {rows.length > 0 ? (
          [
            composition(allocation, dimension),
            rows.map((slice, index) => (
              <action-row
                label={`${slice.key === key ? "已选 · " : "查看 · "}${name(slice.key)} · ${share(slice)}`}
                action={`allocation-slice-${index}`}
                payload={{ key: slice.key }}
              />
            )),
            key !== null && <action-row label="全部分组" action="allocation-all" />,
          ]
        ) : (
          <text text="没有可折算的正资产。" />
        )}
        {exclusions(allocation)}
        <text text="只计算正资产占比；金额为实际估值，不包含负债或负余额。" />
      </section>
      {chart !== null ? (
        <section title={selected ? "资产在哪里" : "资产构成"}>
          {chart}
          {selected && members && members.total > members.items.length && (
            <text text="显示本页成员，其余成员合并为一项。下方可逐页查看。" />
          )}
        </section>
      ) : (
        rows.length > 0 && (
          <text text="金额超出图形精确范围或当前分组为空；分组与成员明细保留完整金额。" />
        )
      )}
      {selected && members && (
        <section title={name(selected.key)}>
          <text text={`${share(selected)} · ${formatNativeAmount(selected.minor, "CNY")}`} />
          <text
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
            <action-button
              variant="ghost"
              label="上一页成员"
              action="allocation-prev"
              payload={{ offset: Math.max(0, members.offset - members.limit) }}
            />
          )}
          {members.offset + members.items.length < members.total && (
            <action-button
              variant="ghost"
              label="下一页成员"
              action="allocation-next"
              payload={{ offset: members.offset + members.limit }}
            />
          )}
        </section>
      )}
    </stack>
  );
}
