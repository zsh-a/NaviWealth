import { chartMillionths, currencySymbol, formatMillionths } from "naviwealth-sdk/assets/money";
import { Sparkline } from "naviwealth-sdk/assets/trend";
import { Caption, Stack } from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import type { InfiniteQueryResource } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, DesignText, Hairline } from "naviwealth-sdk/ui";
import { fontScale, View, windowSize } from "nsh";
import { Button } from "nsh/base";
import { tr } from "./i18n";

type Instrument = NaviExtension.ValuationInstrument;
export function quote(value: string, currency: string) {
  return currencySymbol(currency) + formatMillionths(value, true);
}
export function change(start: string, end: string) {
  const base = BigInt(start),
    delta = BigInt(end) - base;
  const magnitude = delta < 0n ? -delta : delta;
  const bp = (magnitude * 10000n + base / 2n) / base;
  const sign = delta < 0n ? "−" : delta > 0n ? "+" : "";
  return {
    tone: delta < 0n ? ("loss" as const) : delta > 0n ? ("gain" as const) : ("muted" as const),
    amount: (delta > 0n ? "+" : "") + formatMillionths(delta.toString(), true),
    percent: `${sign}${bp / 100n}.${(bp % 100n).toString().padStart(2, "0")}%`,
  };
}
function SecurityRow(props: { item: Instrument; index: number; open: (id: string) => void }) {
  return () => {
    const { item } = props;
    const points = item.recent.map((p) => ({
      day: p.day,
      amount: quote(p.price_scaled, item.currency),
      value: chartMillionths(p.price_scaled),
    }));
    const last = item.recent.at(-1),
      prior = item.recent.at(-2);
    const delta = prior && last ? change(prior.price_scaled, last.price_scaled) : null;
    const amount = last ? quote(last.price_scaled, item.currency) : "—";
    const date = last ? civilDate(last.day, undefined, false, true) : tr("尚无报价");
    const showChart =
      points.length > 1 &&
      points.every((p) => p.value !== null) &&
      windowSize().width / fontScale() >= 346 &&
      amount.length < 13;
    return (
      <Button
        testID={`extension-action-security-${props.index}`}
        accessibilityLabel={[item.name, item.symbol, date, amount, delta?.percent]
          .filter(Boolean)
          .join(" · ")}
        onPress={() => props.open(item.id)}
        activeStyle={{ opacity: 0.65 }}
        style={{
          backgroundColor: "transparent",
          flexDirection: "row",
          flexWrap: "wrap",
          alignItems: "center",
          gap: 12,
          paddingVertical: 14,
        }}
      >
        <View style={{ flex: 1, minWidth: 112, gap: 4 }}>
          <DesignText variant="headline">{item.name}</DesignText>
          <DesignText variant="caption" tone="muted">
            {[item.symbol, date].filter(Boolean).join(" · ")}
          </DesignText>
        </View>
        {showChart && (
          <View style={{ width: 72 }}>
            <Sparkline
              points={points}
              label={item.name}
              height={38}
              sparse={true}
              connect_observed={true}
            />
          </View>
        )}
        <View style={{ alignItems: "flex-end", gap: 4 }}>
          <DesignText variant="headline" numeric>
            {amount}
          </DesignText>
          {delta && (
            <DesignText variant="subhead" numeric tone={delta.tone}>
              {delta.percent}
            </DesignText>
          )}
        </View>
      </Button>
    );
  };
}
export function Securities(props: {
  resource: InfiniteQueryResource<NaviExtension.ValuationSecuritiesResult, Instrument>;
  open: (id: string) => void;
}) {
  return (
    <Stack gap={4}>
      <If when={(props.resource.total() ?? 0) > 0}>
        <Caption text={tr("近 30 天走势 · 较上次报价")} />
      </If>
      <ContinuousList
        testID="price-securities"
        items={props.resource.items()}
        keyExtractor={(item) => item.id}
        resource={props.resource}
        empty={<Caption text={tr("尚无证券，记录交易后可查看价格。")} />}
      >
        {(row, index) => (
          <Stack gap={0}>
            {index() > 0 && <Hairline />}
            <SecurityRow item={row()} index={index()} open={props.open} />
          </Stack>
        )}
      </ContinuousList>
    </Stack>
  );
}
