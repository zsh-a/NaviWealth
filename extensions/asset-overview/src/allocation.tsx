import { Caption, Choice, DistributionBar, InfoRow, Stack } from "naviwealth-sdk/assets/ui";
import { displayAmount } from "naviwealth-sdk/money";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, Hairline, palette, pressed, Reveal } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { Canvas, signal, View } from "nsh";
import { Button } from "nsh/base";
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
  return tenths === 1000 ? "100%" : `${(tenths / 10).toFixed(1)}%`;
}

function Metric(props: { label: string; value: string }) {
  return (
    <Stack gap={3}>
      <DesignText tone="muted" variant="caption">
        {props.label}
      </DesignText>
      <DesignText numeric variant="callout">
        {props.value}
      </DesignText>
    </Stack>
  );
}

/** The debt ratio uses all assets, not the positive-only distribution below. */
function BalanceSheet(props: {
  data: NaviExtension.PortfolioSummary;
  interactive: boolean;
  open: boolean;
  toggle: () => void;
}) {
  const total = () => displayAmount(props.data.assets_minor, "CNY");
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
      style={{
        flexDirection: "row",
        justifyContent: "space-between",
        alignItems: "center",
        flexWrap: "wrap",
        gap: 12,
      }}
    >
      <If when={props.interactive} else={<Metric label={tr("总资产")} value={total()} />}>
        <Button
          testID="extension-action-total-assets"
          accessibilityLabel={`${tr("总资产")} ${total()} · ${tr("资产分布")}`}
          accessibilityState={{ expanded: props.open }}
          onPress={props.toggle}
          activeStyle={pressed("row")}
          style={{ minHeight: 48, justifyContent: "center", backgroundColor: "transparent" }}
        >
          <Metric label={tr("总资产")} value={total()} />
        </Button>
      </If>
      <Metric label={tr("总负债")} value={displayAmount(props.data.debt_minor, "CNY")} />
      <Metric label={tr("负债率")} value={ratio()} />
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
  const toggle = () => open.set(!open());
  const overviewMode = signal<"type" | "currency" | null>(null);
  const analysisMode = signal<"type" | "currency" | "market" | "member">("type");
  const allocation = () => props.data.allocation;
  const diverse = () => allocation().by_type.length > 1 || allocation().by_currency.length > 1;
  const summaryMode = () =>
    overviewMode() ??
    (allocation().by_type.length < 2 && allocation().by_currency.length > 1 ? "currency" : "type");
  const slices = () => {
    const a = allocation();
    const mode = props.expanded ? analysisMode() : summaryMode();
    if (mode === "member" && a.by_member) {
      return a.by_member;
    }
    if (mode === "market" && a.by_market) {
      return a.by_market;
    }
    return mode === "currency" ? a.by_currency : a.by_type;
  };
  const dimensions = [
    { value: "type", label: tr("按类型") },
    { value: "currency", label: tr("按币种") },
  ] as const;
  const bar = () =>
    slices().map((slice) => ({
      label: LABELS[slice.key] ?? slice.key,
      value: slice.share_tenths,
      share: shareLabel(slice.share_tenths),
    }));
  return (
    <Stack gap={8}>
      <BalanceSheet
        data={props.data}
        interactive={!props.expanded && slices().length > 0}
        open={open()}
        toggle={toggle}
      />
      <If when={props.data.missing_currencies.length > 0}>
        <Caption text={tr("合计仅含可折算部分")} />
      </If>
      <If when={props.expanded && bar().length > 0}>
        <Choice
          controlKey="allocation-mode"
          label={tr("资产分布")}
          options={
            [
              ...dimensions,
              ...(allocation().by_market
                ? [{ value: "market" as const, label: tr("按市场") }]
                : []),
              ...(allocation().by_member
                ? [{ value: "member" as const, label: tr("按单项") }]
                : []),
            ] as const
          }
          value={analysisMode()}
          onChange={analysisMode.set}
        />
      </If>
      <If when={props.expanded && bar().length > 0}>
        <AllocationRing slices={slices()} />
      </If>
      <If when={!props.expanded && slices().length > 0}>
        <Reveal
          open={open()}
          gap={4}
          content={
            <Stack gap={0} testID="native-assets-allocation">
              <Choice
                controlKey="allocation-summary-mode"
                label={tr("资产分布")}
                options={dimensions}
                value={summaryMode()}
                onChange={overviewMode.set}
              />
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
          <If when={diverse()}>
            <DistributionBar
              label={tr("资产分布")}
              id="open-allocation"
              expanded={open()}
              run={toggle}
              items={bar()}
            />
          </If>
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
