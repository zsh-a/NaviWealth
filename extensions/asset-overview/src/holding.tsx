import { DetailPage } from "naviwealth-sdk/assets/detail";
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
  priceChange,
} from "naviwealth-sdk/assets/money";
import type { Inspection } from "naviwealth-sdk/assets/trend";
import {
  ActionRow,
  ASSET_PERIODS,
  Caption,
  Contributions,
  assetDate as dated,
  formatObservedTime,
  formatValuationSource,
  InteractiveTrend,
  MoneyMetric,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, DesignText, Hairline, seriesSelection } from "naviwealth-sdk/ui";
import type { JSX, Signal } from "nsh";
import { computed, View } from "nsh";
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

/** Position figures first, then today's move and whatever has been realized. */
function facts(data: Detail) {
  const { holding } = data;
  const currency = holding.currency;
  const day = holding.quote_day === data.day ? tr("今日") : civilDate(holding.quote_day ?? "");
  const change =
    holding.previous_close && holding.price_scaled !== null
      ? priceChange(holding.previous_close.price_scaled, holding.price_scaled)
      : null;
  const signed = (label: string, minor: string) => ({
    label,
    value: signedNativeAmount(minor, currency),
    tone: BigInt(minor) > 0n ? ("gain" as const) : ("loss" as const),
  });
  return [
    { label: tr("数量"), value: scaledUnits(holding.quantity_scaled, true) },
    {
      label: tr("单位成本"),
      value:
        data.average_price_scaled === null ? "—" : nativePrice(data.average_price_scaled, currency),
      // The same color as the cost line in the chart.
      tone: data.overlay.some((point) => point[0]) ? ("caution" as const) : undefined,
    },
    { label: tr("持仓成本"), value: formatNativeAmount(holding.cost_minor, currency) },
    ...(change
      ? [
          {
            label: tr("%{day}涨跌", { day }),
            value: `${change.amount} · ${change.percent}`,
            tone: change.tone,
          },
        ]
      : []),
    ...(BigInt(data.realized_minor) !== 0n ? [signed(tr("已实现盈亏"), data.realized_minor)] : []),
    ...(BigInt(data.dividends_minor) !== 0n
      ? [{ label: tr("累计分红"), value: formatNativeAmount(data.dividends_minor, currency) }]
      : []),
  ];
}
function PriceTrend(props: {
  anchor: Signal<string | null>;
  inspection: Signal<Inspection | null>;
  data: Detail;
}): JSX.Element {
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
        anchor={props.anchor}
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
  /** Without a position the unit price is the page's main figure. */
  lead: boolean;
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
          flexDirection: props.lead ? "column" : "row",
          alignItems: props.lead ? "flex-start" : "baseline",
          flexWrap: props.lead ? "nowrap" : "wrap",
          gap: 6,
        }}
      >
        <DesignText variant="subhead" tone="muted">
          {historical ? tr("%{day} 单价", { day: dated(point.day) }) : tr("现价")}
        </DesignText>
        <DesignText variant={props.lead ? "display" : "subhead"} numeric fit={props.lead}>
          {displayMoneyLabel(nativePrice(value, holding.currency))}
        </DesignText>
        {point && delta !== null && trend.length > 1 && (
          <DesignText
            variant="subhead"
            numeric
            accessibilityLabel={tr("较 %{day}：%{v}", {
              day: civilDate(base.day),
              v: `${delta > 0n ? "+" : ""}${scaledUnits(delta.toString(), true)}`,
            })}
            tone={delta > 0n ? "gain" : delta < 0n ? "loss" : "muted"}
          >
            {point === base
              ? tr("区间起点")
              : percentTenths(((delta * 1000n) / BigInt(base.price_scaled)).toString())}
          </DesignText>
        )}
      </View>
    );
  };
}

export function HoldingPage(props: {
  data: Detail;
  trades: AssetPages<Trade>;
  period: NaviExtension.HoldingPeriod;
  changePeriod: (period: NaviExtension.HoldingPeriod) => void;
}): JSX.Element {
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
  const act = (target: NaviExtension.HoldingActionTarget) => ({
    type: "holding-action" as const,
    id: data().holding.id,
    target,
  });
  const open = () => BigInt(data().holding.quantity_scaled) > 0n;
  const inspected = () => (inspection()?.key === data().period ? inspection()?.day : undefined);
  return (
    <DetailPage
      testID="native-assets-holding"
      summary={
        <>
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
          <PriceReadout
            lead={data().trades.total === 0}
            start={start()}
            data={data()}
            inspection={inspection()}
          />
        </>
      }
      chart={<PriceTrend anchor={start} inspection={inspection} data={data()} />}
      range={
        data().holding.price_scaled === null
          ? null
          : {
              controlKey: "holding-period",
              label: tr("期间"),
              value: props.period,
              options: ASSET_PERIODS,
              onChange: props.changePeriod,
            }
      }
      notes={
        <>
          {() => {
            // The key figures below give today's cost; a chosen day has its own.
            const i = inspected() ? data().trend.findIndex((p) => p.day === inspected()) : -1;
            const price = data().overlay[i]?.[0];
            return price && data().trend.length > 1 ? (
              <DesignText variant="caption" tone="caution">
                {tr("当日单位成本")} · {nativePrice(price, data().holding.currency)}
              </DesignText>
            ) : null;
          }}
          <If when={!!inspection()?.day && data().trend.length > 1}>
            {selectedTrades().map((trade, index) => (
              <ActionRow
                label={KINDS[trade.kind]}
                subtitle={trade.time}
                id={`marker-${index}`}
                run={act({ type: "open-trade", id: trade.id, day: trade.day })}
              />
            ))}
          </If>
        </>
      }
      facts={data().trades.total > 0 ? facts(data()) : []}
      primary={{
        icon: "plus",
        label: tr("记录交易"),
        id: "holding-record",
        run: act({ type: "record" }),
      }}
      menu={{
        label: tr("更多操作"),
        id: "holding-more",
        items: [
          ...(open()
            ? [
                {
                  icon: "chart" as const,
                  label: tr("手动录价"),
                  id: "holding-update-price",
                  run: act({ type: "update-price" }),
                },
              ]
            : []),
          {
            icon: "bell",
            label: tr("提醒我"),
            id: "price-alert",
            run: act({ type: "alert" }),
          },
          {
            icon: "pencil",
            label: tr("自选与投资笔记"),
            id: "investment-journal",
            run: act({ type: "journal" }),
          },
        ],
      }}
    >
      <Stack gap={0}>
        {!data().holding.binding && (
          <>
            <ActionRow
              label={tr("关联市场标的")}
              id="holding-bind-listing"
              run={act({ type: "bind-listing" })}
            />
            <Hairline />
          </>
        )}
        <ActionRow
          label={tr("价格走势")}
          subtitle={
            inspected() && inspected() !== data().holding.quote_day
              ? sourceLabel(data().trend.find((p) => p.day === inspected())?.source ?? null)
              : (quoteCaption(data()) ?? tr("尚无报价"))
          }
          run={act({
            type: "explore-prices",
            period: data().period,
            cursor: inspected() ?? null,
          })}
          id="holding-price-history"
        />
      </Stack>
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
    </DetailPage>
  );
}
