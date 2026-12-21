import {
  nativePrice,
  percentTenths,
  scaledUnits,
  signedNativeAmount,
} from "naviwealth-sdk/assets/format";
import {
  chartMillionths,
  displayAmount,
  displayMoneyLabel,
  formatNativeAmount,
} from "naviwealth-sdk/assets/money";
import type { Inspection } from "naviwealth-sdk/assets/trend";
import {
  ActionButton,
  ActionPair,
  ActionRow,
  Caption,
  Contributions,
  assetDate as dated,
  Facts,
  formatObservedTime,
  formatValuationSource,
  InteractiveTrend,
  MoneyMetric,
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
  seriesSelection,
} from "naviwealth-sdk/ui";
import type { JSX, Signal } from "nsh";
import { computed, fontScale, View } from "nsh";
import type { AssetPages } from "./continuous";
import { TransactionsHeading } from "./detail";
import { tr } from "./i18n";

type Detail = NaviExtension.HoldingDetailResult;
type Trade = NaviExtension.HoldingTrade;
export const TRADE_PAGE_SIZE = 4;
const KINDS: Record<NaviExtension.HoldingTradeKind, string> = {
  opening: tr("期初持仓"),
  buy: tr("买入"),
  sell: tr("卖出"),
  dividend: tr("分红"),
};
function sourceLabel(source: string | null): string {
  return formatValuationSource(source);
}
function quoteCaption(data: Detail): string | null {
  const { holding, quote_observation: obs } = data;
  if (holding.quote_day === null || holding.price_scaled === null) {
    return null;
  }
  const source = sourceLabel(holding.quote_source);
  const previous = obs?.previous_close === true ? tr(" · 前收盘价") : "";
  return `${source}${previous} · ${dated(holding.quote_day)}${obs?.earlier === true ? tr(" · 较早报价") : ""}`;
}
function Valuation(props: { data: Detail }): JSX.Element {
  const data = () => props.data;
  const holding = () => data().holding;
  const currency = () => holding().currency;
  const open = computed(() => BigInt(holding().quantity_scaled) > 0n);

  const caption = () => {
    const { binding, currency } = holding();
    const status = open()
      ? ""
      : data().closed_at !== null
        ? tr(" · 已清仓")
        : tr(" · 尚无在持数量");
    return `${currency}${binding === null ? "" : ` · ${binding.symbol}`}${status}`;
  };
  const gain = () => holding().unrealized_minor;
  const change = () => {
    const amount = gain();
    const tenths = holding().unrealized_tenths;
    return amount === null
      ? "—"
      : `${displayAmount(amount, currency(), true)}${tenths === null ? "" : ` · ${percentTenths(tenths)}`}`;
  };
  const tone = () => {
    const amount = gain();
    return amount !== null && BigInt(amount) > 0n
      ? "gain"
      : amount !== null && BigInt(amount) < 0n
        ? "loss"
        : "muted";
  };
  return (
    <Stack gap={8}>
      <View
        style={{
          flexDirection: "row",
          alignItems: "baseline",
          justifyContent: "space-between",
          flexWrap: "wrap",
          gap: 4,
        }}
      >
        <DesignText variant="subhead" tone="muted">
          {open()
            ? holding().basis === "cost"
              ? tr("成本估值")
              : tr("当前市值")
            : tr("累计实现收益")}
        </DesignText>
        <Caption text={caption()} />
      </View>
      {data().closed_at !== null && !open() && (
        <Caption text={tr("清仓时间 %{v}", { v: formatObservedTime(data().closed_at ?? "") })} />
      )}
      <MoneyMetric
        minor={
          open()
            ? holding().value_minor
            : data().trades.total > 0
              ? data().realized_total_minor
              : null
        }
        currency={currency()}
        scale="display"
        signed={!open()}
        testID="asset-holding-value"
      />
      {open() && holding().basis !== "cost" && (
        <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 6, alignItems: "baseline" }}>
          <Caption text={tr("未实现盈亏")} />
          <DesignText variant="callout" tone={tone()}>
            {change()}
          </DesignText>
        </View>
      )}
      {open() && holding().basis === "cost" && (
        <Caption text={tr("暂无可用报价，按成本估值；未实现盈亏不可用。")} />
      )}
    </Stack>
  );
}

function HoldingActions(props: { data: Detail }) {
  const open = computed(() => BigInt(props.data.holding.quantity_scaled) > 0n);
  return (
    <ActionPair
      primary={{
        icon: "pencil",
        label: tr("记录交易"),
        id: "holding-record",
        run: { type: "holding-action", id: props.data.holding.id, target: { type: "record" } },
      }}
      secondary={
        open()
          ? {
              icon: "chart",
              label: tr("手动录价"),
              id: "holding-update-price",
              run: {
                type: "holding-action",
                id: props.data.holding.id,
                target: { type: "update-price" },
              },
            }
          : null
      }
    />
  );
}
function HoldingFacts(props: { data: Detail }): JSX.Element {
  return () => {
    const { data } = props;
    const { holding } = data;
    const currency = holding.currency;

    const realized = [
      ...(BigInt(data.dividends_minor) !== 0n
        ? [{ title: tr("累计分红"), value: formatNativeAmount(data.dividends_minor, currency) }]
        : []),
      ...(BigInt(data.realized_minor) !== 0n
        ? [{ title: tr("已实现盈亏"), value: signedNativeAmount(data.realized_minor, currency) }]
        : []),
    ];
    const facts = [
      { label: tr("数量"), value: scaledUnits(holding.quantity_scaled, true) },
      {
        label: tr("单位成本"),
        value:
          data.average_price_scaled === null
            ? "—"
            : nativePrice(data.average_price_scaled, currency),
      },
      { label: tr("持仓成本"), value: formatNativeAmount(holding.cost_minor, currency) },
    ];
    const stacked =
      fontScale() > 1.15 || facts.some((item) => displayMoneyLabel(item.value).length > 10);
    return (
      <Stack gap={6}>
        <View style={{ flexDirection: stacked ? "column" : "row", gap: 10, paddingVertical: 6 }}>
          {facts.map(({ label, value }) => (
            <View
              style={{
                flex: stacked ? undefined : 1,
                minWidth: 0,
                flexDirection: stacked ? "row" : "column",
                flexWrap: "wrap",
                justifyContent: "space-between",
                gap: 5,
              }}
            >
              <DesignText variant="caption" tone="muted">
                {label}
              </DesignText>
              <DesignText variant="callout" accessibilityLabel={value}>
                {displayMoneyLabel(value)}
              </DesignText>
            </View>
          ))}
        </View>
        <Stack gap={0}>
          {realized.length > 0 && (
            <>
              <Hairline />
              <Facts items={realized} />
            </>
          )}
        </Stack>
      </Stack>
    );
  };
}
function PriceTrend(props: { inspection: Signal<Inspection | null>; data: Detail }): JSX.Element {
  const points = computed(
    () =>
      props.data.trend.map((point, index) => ({
        day: point.day,
        marker: props.data.overlay[index]?.[1]?.[1],
        comparison: chartMillionths(props.data.overlay[index]?.[0] ?? "0") || undefined,
        value: chartMillionths(point.price_scaled),
        amount: nativePrice(point.price_scaled, props.data.holding.currency),
      })),
    { equals: (old, next) => JSON.stringify(old) === JSON.stringify(next) },
  );
  const safe = computed(() => points().every((point) => point.value !== null));
  const chart = computed(() => (safe() && points().length >= 1 ? points() : []));
  return (
    <If when={points().length >= 2}>
      <InteractiveTrend
        headline={props.inspection}
        label={tr("单位价格走势")}
        height={136}
        points={chart()}
        status={safe() ? null : tr("价格超出图形精确范围，可在价格走势中查看原值。")}
        selectionKey={props.data.period}
        compact
        connect_observed
        sparse
      />
    </If>
  );
}

function TradeRow(props: {
  security: string;
  row: Trade;
  currency: string;
  index: number;
}): JSX.Element {
  return () => {
    const { row, currency, index } = props;
    const isDividend = row.kind === "dividend";
    return (
      <ActionRow
        label={KINDS[row.kind]}
        id={`holding-trade-${index}`}
        run={{
          type: "holding-action",
          id: props.security,
          target: { type: "open-trade", id: row.id, day: row.day },
        }}
        subtitle={`${dated(row.day)} ${row.time.slice(0, 5)}${isDividend ? "" : tr(" · %{v} 份", { v: scaledUnits(row.quantity_scaled, true) })}`}
        value={
          row.kind === "opening"
            ? formatNativeAmount(row.settlement_minor, currency)
            : signedNativeAmount(row.settlement_minor, currency)
        }
      />
    );
  };
}
function PriceReadout(props: {
  start: string | null;
  data: Detail;
  inspection: Inspection | null;
}) {
  return () => {
    const { holding, trend, period } = props.data;
    const selected =
      props.inspection?.key === period ? trend.find((p) => p.day === props.inspection?.day) : null;
    const point = selected ?? trend.at(-1);
    const value = point?.price_scaled ?? holding.price_scaled;
    if (value === null) {
      return null;
    }
    const historical = point && point.day !== holding.quote_day;
    const base = trend.find((p) => p.day === props.start) ?? trend[0];
    const delta = point ? BigInt(point.price_scaled) - BigInt(base.price_scaled) : null;
    return (
      <View
        style={{
          flexDirection: "row",
          justifyContent: "space-between",
          alignItems: "baseline",
          flexWrap: "wrap",
          gap: 6,
        }}
      >
        <DesignText variant="subhead" tone="muted">
          {historical ? tr("%{day} 单价", { day: dated(point.day) }) : tr("现价")}
        </DesignText>
        <DesignText variant="headline" numeric>
          {displayMoneyLabel(nativePrice(value, holding.currency))}
        </DesignText>
        {point && delta !== null && trend.length > 1 && (
          <DesignText
            variant="subhead"
            numeric
            tone={delta > 0n ? "gain" : delta < 0n ? "loss" : "muted"}
          >
            {point === base
              ? tr("区间起点")
              : tr("较 %{day}：%{v}", {
                  day: civilDate(base.day),
                  v:
                    (delta > 0n ? "+" : "") +
                    scaledUnits(delta.toString(), true) +
                    " · " +
                    percentTenths(((delta * 1000n) / BigInt(base.price_scaled)).toString()),
                })}
          </DesignText>
        )}
      </View>
    );
  };
}

export function HoldingPage(props: { data: Detail; trades: AssetPages<Trade> }): JSX.Element {
  const data = () => props.data;
  const start = seriesSelection<string | null>(() => data().period, null);
  const inspection = seriesSelection<Inspection | null>(() => data().period, null);
  const selectedTrades = computed(() => {
    const day = inspection()?.day;
    if (!day) {
      return [];
    }
    const trades = props.trades
      .items()
      .filter((t) => t.day === day)
      .map((t) => ({ day, id: t.id, kind: t.kind, time: t.time }));
    const marker = data().overlay[data().trend.findIndex((p) => p.day === day)]?.[1];
    if (marker && !trades.some((t) => t.id === marker[0])) {
      trades.push({ day, id: marker[0], kind: marker[1], time: dated(day) });
    }
    return trades;
  });
  return (
    <Stack testID="native-assets-holding" gap={20}>
      <FocusBand gap={10}>
        <If
          when={data().trades.total > 0}
          else={
            <Caption
              text={[data().holding.binding?.symbol, data().holding.currency]
                .filter(Boolean)
                .join(" · ")}
            />
          }
        >
          <Valuation data={data()} />
        </If>
        <Hairline />
        <PriceReadout start={start()} data={data()} inspection={inspection()} />
        <PriceTrend inspection={inspection} data={data()} />
        {() => {
          const i = inspection()?.day
            ? data().trend.findIndex((p) => p.day === inspection()?.day)
            : data().trend.length - 1;
          const price = data().overlay[i]?.[0];
          return price && data().trend.length > 1 ? (
            <DesignText variant="caption" tone="caution">
              {tr("当日单位成本")} · {nativePrice(price, data().holding.currency)}
            </DesignText>
          ) : null;
        }}
        <If when={!!inspection()?.day && data().trend.length > 1}>
          <ActionButton
            id="measure-price"
            variant="quiet"
            size="compact"
            label={start() ? tr("重置区间") : tr("从这天开始测量")}
            run={() => start.set(start() ? null : (inspection()?.day ?? null))}
          />
          {selectedTrades().map((trade, index) => (
            <ActionRow
              label={KINDS[trade.kind]}
              subtitle={trade.time}
              id={`marker-${index}`}
              run={{
                type: "holding-action",
                id: data().holding.id,
                target: { type: "open-trade", id: trade.id, day: trade.day },
              }}
            />
          ))}
        </If>
        <ActionRow
          label={tr("价格走势")}
          subtitle={
            inspection()?.key === data().period && inspection()?.day !== data().holding.quote_day
              ? sourceLabel(data().trend.find((p) => p.day === inspection()?.day)?.source ?? null)
              : (quoteCaption(data()) ?? tr("尚无报价"))
          }
          run={{
            type: "holding-action",
            id: data().holding.id,
            target: {
              type: "explore-prices",
              period: "month",
              cursor: inspection()?.key === data().period ? (inspection()?.day ?? null) : null,
            },
          }}
          id="holding-price-history"
        />
      </FocusBand>
      <HoldingActions data={data()} />
      {!data().holding.binding && (
        <ActionRow
          label={tr("关联市场标的")}
          id="holding-bind-listing"
          run={{ type: "holding-action", id: data().holding.id, target: { type: "bind-listing" } }}
        />
      )}
      <ActionRow
        id="investment-journal"
        label={tr("自选与投资笔记")}
        run={{ type: "holding-action", id: data().holding.id, target: { type: "journal" } }}
      />
      <ActionRow
        id="price-alert"
        label={tr("价格提醒")}
        run={{ type: "holding-action", id: data().holding.id, target: { type: "alert" } }}
      />
      {data().trades.total > 0 && <HoldingFacts data={data()} />}
      <Contributions />
      <Hairline />
      <Section>
        <TransactionsHeading count={data().trades.total} />
        <ContinuousList
          items={props.trades.items()}
          keyExtractor={(row) => row.id}
          resource={props.trades}
          testID="holding-trades"
          empty={<Caption text={tr("尚无交易记录。")} />}
        >
          {(row, index) => (
            <Stack gap={0}>
              {index() > 0 && <Hairline />}
              <TradeRow
                security={data().holding.id}
                row={row()}
                currency={data().holding.currency}
                index={index()}
              />
            </Stack>
          )}
        </ContinuousList>
      </Section>
    </Stack>
  );
}
