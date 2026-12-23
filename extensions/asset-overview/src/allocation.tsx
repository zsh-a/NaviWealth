import { Caption, Choice, DistributionBar, InfoRow, Stack } from "naviwealth-sdk/assets/ui";
import { displayAmount } from "naviwealth-sdk/money";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, Hairline, palette, Reveal } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { Canvas, signal, View } from "nsh";
import { tr } from "./i18n";

const LABELS: Partial<Record<string, string>> = {
  holdings: tr("持仓"),
  funds: tr("资金账户"),
  unbound: tr("未绑定市场"),
  cn_a: tr("A 股"),
  hk_stock: tr("港股"),
  us_stock: tr("美股"),
  remainder: tr("其他资产"),
  bank: tr("银行账户"),
  wallet: tr("电子钱包"),
  cash: tr("现金"),
  brokerage: tr("证券资金"),
  "unclassified-cash": tr("资金账户"),
};
export function shareLabel(tenths: number): string {
  return `${(tenths / 10).toFixed(1)}%`;
}

/** The debt ratio uses all assets, not the positive-only distribution below. */
function BalanceSheet(props: { data: NaviExtension.PortfolioSummary }) {
  const ratio = () => {
    const assets = BigInt(props.data.assets_minor);
    if (assets <= 0n || props.data.missing_currencies.length) {
      return "—";
    }
    const debt = BigInt(props.data.debt_minor);
    const tenths = ((debt < 0n ? -debt : debt) * 1000n + assets / 2n) / assets;
    return `${debt < 0n ? "−" : ""}${tenths / 10n}.${tenths % 10n}%`;
  };
  return (
    <View
      testID="asset-balance-sheet"
      style={{ flexDirection: "row", justifyContent: "space-between", flexWrap: "wrap", gap: 12 }}
    >
      {[
        [tr("总资产"), displayAmount(props.data.assets_minor, "CNY")],
        [tr("总负债"), displayAmount(props.data.debt_minor, "CNY")],
        [tr("负债率"), ratio()],
      ].map(([label, value]) => (
        <Stack gap={3}>
          <DesignText tone="muted" variant="caption">
            {label}
          </DesignText>
          <DesignText numeric variant="callout">
            {value}
          </DesignText>
        </Stack>
      ))}
    </View>
  );
}

function AllocationRing(props: { slices: NaviExtension.PortfolioAllocationSlice[] }) {
  const p = palette();
  const color = (index: number) => p().allocation[index % p().allocation.length];
  return (
    <View
      style={{
        flexDirection: "row",
        alignItems: "center",
        flexWrap: "wrap",
        gap: 20,
        paddingVertical: 12,
      }}
    >
      <Canvas
        accessibilityElementsHidden
        style={{ width: 108, height: 108 }}
        draw={(cx) => {
          let angle = -Math.PI / 2;
          props.slices.forEach((slice, index) => {
            const sweep = (Math.PI * 2 * slice.share_tenths) / 1000;
            if (!sweep) {
              return;
            }
            const gap = props.slices.length > 1 ? Math.min(0.025, sweep / 5) : 0;
            cx.beginPath();
            cx.arc(54, 54, 44, angle + gap, angle + sweep - gap);
            cx.lineWidth = 14;
            cx.strokeStyle = color(index);
            cx.stroke();
            angle += sweep;
          });
        }}
      />
      <View style={{ flex: 1, minWidth: 142, gap: 10 }}>
        <Each of={props.slices} key={(slice) => slice.key}>
          {(slice, i) => (
            <View style={{ flexDirection: "row", gap: 8, alignItems: "center" }}>
              <View style={{ width: 8, height: 8, borderRadius: 4, backgroundColor: color(i()) }} />
              <View style={{ flex: 1, gap: 2 }}>
                <DesignText variant="caption" tone="muted">
                  {LABELS[slice().key] ?? slice().key.replace(/^[1-6]:/, "")} ·{" "}
                  {shareLabel(slice().share_tenths)}
                </DesignText>
                <DesignText numeric variant="callout">
                  {displayAmount(slice().minor, "CNY")}
                </DesignText>
              </View>
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}

export function AllocationOverview(props: {
  data: NaviExtension.PortfolioSummary;
  expanded: boolean;
}): JSX.Element {
  const open = signal(false);
  const mode = signal<"type" | "currency" | "market" | "member">("type");
  const allocation = () => props.data.allocation;
  const detailed = () => props.expanded || open();
  const slices = () => {
    const a = allocation();
    if (props.expanded && mode() === "member" && a.by_member) {
      return a.by_member;
    }
    if (props.expanded && mode() === "market" && a.by_market) {
      return a.by_market;
    }
    return (detailed() ? mode() === "currency" : a.by_type.length < 2) ? a.by_currency : a.by_type;
  };
  const bar = () =>
    slices().map((slice) => ({
      label: LABELS[slice.key] ?? slice.key,
      value: slice.share_tenths,
      share: shareLabel(slice.share_tenths),
    }));
  return (
    <Stack gap={8}>
      <If when={props.expanded || props.data.debts.total > 0}>
        <BalanceSheet data={props.data} />
        <If when={props.data.missing_currencies.length > 0}>
          <Caption text={tr("合计仅含可折算部分")} />
        </If>
      </If>
      <If when={props.expanded && bar().length > 0}>
        <Choice
          controlKey="allocation-mode"
          label={tr("资产分布")}
          options={
            [
              { value: "type", label: tr("按类型") },
              { value: "currency", label: tr("按币种") },
              ...(allocation().by_market
                ? [{ value: "market" as const, label: tr("按市场") }]
                : []),
              ...(allocation().by_member
                ? [{ value: "member" as const, label: tr("按单项") }]
                : []),
            ] as const
          }
          value={mode()}
          onChange={mode.set}
        />
      </If>
      <If when={props.expanded && bar().length > 0}>
        <AllocationRing slices={slices()} />
      </If>
      <If when={!props.expanded && (bar().length > 1 || (open() && bar().length > 0))}>
        <Reveal
          open={detailed()}
          gap={4}
          content={
            <Stack gap={0} testID="native-assets-allocation">
              <Each of={slices()} key={(slice) => slice.key}>
                {(slice, index) => (
                  <Stack gap={0}>
                    {index() > 0 && <Hairline />}
                    <InfoRow
                      label={LABELS[slice().key] ?? slice().key}
                      subtitle={shareLabel(slice().share_tenths)}
                      value={displayAmount(slice().minor, "CNY")}
                    />
                  </Stack>
                )}
              </Each>
            </Stack>
          }
        >
          <DistributionBar
            label={tr("资产分布")}
            id="open-allocation"
            expanded={open()}
            run={() => {
              mode.set(!open() && allocation().by_currency.length > 1 ? "currency" : "type");
              open.set(!open());
            }}
            items={bar()}
          />
        </Reveal>
      </If>
      <If when={allocation().negative_asset_accounts > 0}>
        <Caption
          text={tr("分布不含 %{n} 个账户的负余额：%{v}", {
            n: allocation().negative_asset_accounts,
            v: Object.entries(allocation().negative_balances)
              .map(([code, minor]) => displayAmount(minor, code))
              .join(tr("、")),
          })}
        />
      </If>
    </Stack>
  );
}
