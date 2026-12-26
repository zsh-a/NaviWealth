import { Stack } from "naviwealth-sdk/assets/ui";
import { displayAmount } from "naviwealth-sdk/money";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText } from "naviwealth-sdk/ui";
import { View } from "nsh";
import { tr } from "./i18n";

function Metric(props: { label: string; value: string }) {
  return (
    <Stack gap={3}>
      <DesignText tone="muted" variant="subhead">
        {props.label}
      </DesignText>
      <DesignText numeric variant="callout">
        {props.value}
      </DesignText>
    </Stack>
  );
}

/** The debt ratio uses all assets, not the positive-only distribution below. */
export function BalanceSheet(props: { data: NaviExtension.PortfolioSummary; historical: boolean }) {
  const total = () => displayAmount(props.data.assets_minor, props.data.currency);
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
      <View testID={props.historical ? "asset-current" : undefined}>
        <Metric label={props.historical ? tr("当前资产") : tr("总资产")} value={total()} />
      </View>
      <Metric
        label={tr("总负债")}
        value={displayAmount(props.data.debt_minor, props.data.currency)}
      />
      <Metric label={tr("负债率")} value={ratio()} />
    </View>
  );
}
