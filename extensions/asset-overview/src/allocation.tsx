import { displayAmount, formatNativeAmount } from "naviwealth-sdk/assets/money";
import {
  ActionRow,
  Caption,
  DistributionBar,
  HistoryDisclosure,
  Stack,
} from "naviwealth-sdk/assets/ui";
import { useInfiniteQuery } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, Hairline, Reveal, selectionHaptic, Tabs } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, signal, View } from "nsh";
import { tr } from "./i18n";

type Allocation = NaviExtension.PortfolioAllocationSummary;
type Slice = NaviExtension.PortfolioAllocationSlice;
type Dimension = NaviExtension.PortfolioAllocationDimension;
type Member = NaviExtension.PortfolioAllocationMember;
const PAGE_SIZE = 6;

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
function share(slice: Slice): string {
  return `${(slice.share_tenths / 10).toFixed(1)}%`;
}
function slices(allocation: Allocation, dimension: Dimension): Slice[] {
  return dimension === "type" ? allocation.by_type : allocation.by_currency;
}
function exclusions(allocation: Allocation): JSX.Element[] {
  const rows: JSX.Element[] = [];
  if (allocation.excluded_currencies.length) {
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
  if (allocation.debt_minor !== "0") {
    rows.push(
      <Caption text={tr("负债另计 %{v}", { v: displayAmount(allocation.debt_minor, "CNY") })} />,
    );
  }
  return rows;
}

const DIMENSIONS = [
  { value: "type" as const, label: tr("按类型"), id: "allocation-type" },
  { value: "currency" as const, label: tr("按币种"), id: "allocation-currency" },
];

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
        subtitle={member.kind === "holding" && member.at_cost ? tr("成本估值") : undefined}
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

/** How the assets are split. The bar opens into its groups, and a group into
 * its members, without leaving the page. */
export function AllocationOverview(props: {
  scope: NaviExtension.Scope;
  active: boolean;
  allocation: Allocation;
}): JSX.Element {
  // Start with the split that has something to compare.
  const fallback = (): Dimension =>
    props.allocation.by_type.length < 2 && props.allocation.by_currency.length > 1
      ? "currency"
      : "type";
  const chosen = signal<Dimension | null>(null);
  const dimension = () => chosen() ?? fallback();
  const open = signal(false);
  const group = signal<string | null>(null);
  const rows = computed(() => slices(props.allocation, dimension()));
  const members = useInfiniteQuery<NaviExtension.PortfolioAllocationResult, Member>(
    "asset-overview",
    () => props.scope,
    (page) => {
      const key = group();
      return key === null
        ? null
        : { type: "portfolio-allocation", dimension: dimension(), key, page };
    },
    () => props.active && open(),
    PAGE_SIZE,
    (data) => data.members,
  );
  const bar = () =>
    rows().map((slice) => ({
      label: name(slice.key),
      value: slice.share_tenths,
      share: share(slice),
    }));
  // One group with one member has nothing to compare or open.
  const visible = () => rows().length > 1 || (rows()[0]?.member_count ?? 0) > 1;
  return (
    <If when={visible()}>
      <Reveal
        open={open()}
        gap={8}
        content={
          <Stack gap={8} testID="native-assets-allocation">
            <Tabs
              label={tr("资产分布")}
              selected={dimension()}
              options={DIMENSIONS}
              onChange={(value) => {
                chosen.set(value);
                group.set(null);
              }}
            />
            <Stack gap={0}>
              <Each of={rows()} key={(slice) => slice.key}>
                {(slice, index) => (
                  <HistoryDisclosure
                    id={`allocation-slice-${index()}`}
                    title={name(slice().key)}
                    subtitle={share(slice())}
                    value={displayAmount(slice().minor, "CNY")}
                    expanded={group() === slice().key}
                    toggle={() => {
                      selectionHaptic();
                      group.set(group() === slice().key ? null : slice().key);
                    }}
                  >
                    <View style={{ paddingLeft: 12 }}>
                      <If when={!!members.error()}>
                        <Caption text={members.error()} />
                      </If>
                      <ContinuousList
                        items={members.previous() ? [] : members.items()}
                        keyExtractor={(member) => `${member.kind}:${member.id}`}
                        resource={members}
                        autoLoad={false}
                        testID="allocation"
                      >
                        {(member, i) => (
                          <Stack gap={0}>
                            {i() > 0 && <Hairline />}
                            <MemberRow member={member()} index={i()} />
                          </Stack>
                        )}
                      </ContinuousList>
                    </View>
                  </HistoryDisclosure>
                )}
              </Each>
            </Stack>
            {exclusions(props.allocation)}
          </Stack>
        }
      >
        <DistributionBar
          label={tr("资产分布")}
          id="open-allocation"
          expanded={open()}
          run={() => open.set(!open())}
          items={bar()}
        />
      </Reveal>
    </If>
  );
}
