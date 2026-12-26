import { type AssetPageProps, actionOwner, useCommand } from "naviwealth-sdk/assets/page-tools";
import {
  ActionRow,
  Contributions,
  assetDate as dated,
  formatObservedTime,
  HistoryDisclosure,
  InfoRow,
  KeyValueGrid,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import {
  displayAmount,
  displayPrice,
  formatMillionths,
  formatNativeAmount,
  nativePrice,
  percentTenths,
} from "naviwealth-sdk/money";
import { useInfiniteQuery, useQuery } from "naviwealth-sdk/queries";
import type { FeatureInput } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, ContinuousList, Hairline, QueryContent } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { signal } from "nsh";
import type { AssetPages } from "./continuous";
import { TransactionsHeading } from "./detail";
import { tr } from "./i18n";
import { usePortfolioLayout } from "./layout";
import { useMovement } from "./movement";
import { chartSource, PriceSources } from "./price-sources";
import { type PriceCursor, PriceView, type PriceWindow, usePriceCursor } from "./price-view";

type Detail = NaviExtension.HoldingDetailResult;
type Trade = NaviExtension.HoldingTrade;
type Target = NaviExtension.HoldingActionTarget;
const EXT = "asset-overview";
const TRADE_PAGE_SIZE = 8;
const KINDS: Record<NaviExtension.HoldingTradeKind, string> = {
  opening: tr("期初持仓"),
  buy: tr("买入"),
  sell: tr("卖出"),
  dividend: tr("分红"),
  split: tr("拆股"),
  consolidation: tr("合股"),
  bonus: tr("送股"),
};
const MARKETS: Partial<Record<string, string>> = {
  cn_a: tr("A 股"),
  hk_stock: tr("港股"),
  us_stock: tr("美股"),
};

/** What the owner holds, or what a closed position left behind. */
function Position(props: { data: Detail }): JSX.Element {
  const movement = useMovement();
  const expanded = signal(false);
  const items = () => {
    const { data } = props;
    const { holding } = data;
    const { currency, unrealized_minor: gain, unrealized_tenths: tenths } = holding;
    const signed = (label: string, minor: string, share?: string | null) => ({
      label,
      value: [displayAmount(minor, currency, true), share && percentTenths(share)]
        .filter(Boolean)
        .join("  "),
      tone: movement(minor),
    });
    if (BigInt(holding.quantity_scaled) <= 0n) {
      return [
        signed(tr("累计实现收益"), data.realized_total_minor),
        ...(data.closed_at
          ? [{ label: tr("清仓时间"), value: formatObservedTime(data.closed_at) }]
          : []),
      ];
    }
    return [
      {
        label: holding.basis === "cost" ? tr("成本估值") : tr("当前市值"),
        value: formatNativeAmount(holding.value_minor, currency),
      },
      ...(gain === null ? [] : [signed(tr("未实现盈亏"), gain, tenths)]),
      { label: tr("数量"), value: formatMillionths(holding.quantity_scaled, true) },
      {
        label: tr("单位成本"),
        value:
          data.average_price_scaled === null
            ? "—"
            : nativePrice(data.average_price_scaled, currency),
        // The same color as the cost line in the chart.
        tone: holding.basis === "quote" ? ("caution" as const) : undefined,
      },
    ];
  };
  const report = () => {
    const { holding, dividends_minor, realized_minor } = props.data;
    const m = holding.metrics;
    return m &&
      (m.currency !== holding.currency ||
        dividends_minor !== "0" ||
        m.fees_minor !== "0" ||
        (realized_minor !== "0" && BigInt(holding.quantity_scaled) > 0n))
      ? m
      : undefined;
  };
  return (
    <Stack testID="asset-holding-value" gap={0}>
      <KeyValueGrid items={items()} />
      <If when={report()}>
        {(value) => {
          const native = () => props.data.holding.currency;
          const total = () => value().lifetime_minor;
          const exchange = () => value().exchange_minor;
          const fees = () => value().fees_minor;
          return (
            <HistoryDisclosure
              id="holding-return"
              title={tr("累计收益")}
              value={total() === null ? "—" : displayAmount(total() ?? "0", value().currency, true)}
              subtitle={
                total() === null
                  ? props.data.holding.basis === "cost" &&
                    BigInt(props.data.holding.quantity_scaled) > 0n
                    ? tr("缺少行情")
                    : tr("缺少历史汇率")
                  : undefined
              }
              expanded={expanded()}
              toggle={() => expanded.set(!expanded())}
            >
              <InfoRow
                label={tr("已实现盈亏")}
                value={formatNativeAmount(props.data.realized_minor, native(), true)}
              />
              <If
                when={
                  props.data.holding.unrealized_minor !== null &&
                  BigInt(props.data.holding.quantity_scaled) > 0n
                }
              >
                <InfoRow
                  label={tr("未实现盈亏")}
                  value={formatNativeAmount(
                    props.data.holding.unrealized_minor ?? "0",
                    native(),
                    true,
                  )}
                />
              </If>
              <If when={props.data.dividends_minor !== "0"}>
                <InfoRow
                  label={tr("累计分红")}
                  value={formatNativeAmount(props.data.dividends_minor, native())}
                />
              </If>
              <If when={value().currency !== native() && exchange() !== null}>
                <InfoRow
                  label={tr("汇率影响")}
                  value={formatNativeAmount(exchange() ?? "0", value().currency, true)}
                />
              </If>
              <If when={fees() !== null && fees() !== "0"}>
                <InfoRow
                  label={tr("已含费用")}
                  value={formatNativeAmount(fees() ?? "0", native())}
                />
              </If>
            </HistoryDisclosure>
          );
        }}
      </If>
    </Stack>
  );
}

function TradeRow(props: {
  row: Trade;
  currency: string;
  index: number;
  run: (t: Target) => void;
}) {
  return () => {
    const { row, currency, index } = props;
    const adjustment = row.kind === "split" || row.kind === "consolidation" || row.kind === "bonus";
    return (
      <ActionRow
        label={KINDS[row.kind]}
        id={`holding-trade-${index}`}
        run={() => props.run({ type: "open-trade", id: row.id, day: row.day })}
        subtitle={`${dated(row.day)} ${row.time.slice(0, 5)}${row.kind === "dividend" || adjustment ? "" : tr(" · %{v} 份", { v: formatMillionths(row.quantity_scaled, true) })}`}
        value={
          adjustment
            ? `${row.kind === "consolidation" ? "−" : "+"}${formatMillionths(row.quantity_scaled, true)}`
            : row.kind === "opening"
              ? formatNativeAmount(row.settlement_minor, currency)
              : formatNativeAmount(row.settlement_minor, currency, true)
        }
      />
    );
  };
}

function HoldingPage(props: {
  input?: FeatureInput;
  scope: NaviExtension.Scope;
  active: boolean;
  data: Detail;
  trades: AssetPages<Trade>;
  series: ReturnType<typeof useQuery<NaviExtension.ValuationSeriesResult>>;
  cursor: PriceCursor;
  focus: Parameters<typeof PriceView>[0]["focus"];
  run: (target: Target) => void;
}): JSX.Element {
  const data = () => props.data;
  const holding = () => data().holding;

  const explain = (): NaviExtension.Command => {
    const chart = props.series.display();
    const last = chart?.points.at(-1);
    const to = props.cursor.inspected()?.day ?? (last?.next ? last.day : data().day);
    const first = chart?.points[0];
    const from = first?.bucket?.first ?? first?.day ?? to;
    return {
      type: "ask-asset",
      question: { type: "holding", id: holding().id },
      from,
      to,
      currency: holding().metrics?.currency ?? "CNY",
    };
  };
  const caption = () => {
    const { binding, currency } = holding();
    const point = props.cursor.point();
    const source = point ? point.source : holding().quote_source;
    return [
      binding?.market === "us_stock" || binding?.symbol === holding().name ? "" : binding?.symbol,
      binding ? (MARKETS[binding.market] ?? binding.market) : currency,
      source === "manual" ? tr("手动") : "",
      refresh()?.state === "loading"
        ? tr("正在刷新…")
        : refresh()?.state === "failed"
          ? tr("刷新失败")
          : "",
    ]
      .filter(Boolean)
      .join(" · ");
  };
  const quote = () => {
    const p = props.cursor.point();
    const { quote_day: day, quote_source: source, price_scaled: price } = holding();
    if (p && (p.day !== day || p.source !== source || p.price_scaled !== price)) {
      return `${chartSource(p.source)} · ${dated(p.day)}`;
    }
    if (day === null) {
      return tr("尚无报价");
    }
    const obs = data().quote_observation;
    return [
      chartSource(source),
      obs?.previous_close ? tr("前收盘价") : "",
      dated(day),
      obs?.earlier ? tr("较早报价") : "",
    ]
      .filter(Boolean)
      .join(" · ");
  };
  const refresh = () => props.series.display()?.refresh;
  // Compare only the newest market quote with the valuation mark. Scrubbing
  // changes the readout, never the price that values the position below it.
  const manualMark = () => {
    const h = holding();
    const last = props.series.display()?.points.at(-1);
    if (h.metrics?.adjusted_price_scaled) {
      return null;
    }
    return h.binding &&
      h.quote_source === "manual" &&
      h.price_scaled &&
      h.quote_day &&
      BigInt(h.quantity_scaled) > 0n &&
      last &&
      !last.next &&
      last.source !== "manual" &&
      last.price_scaled !== h.price_scaled
      ? { day: h.quote_day, price: h.price_scaled }
      : null;
  };
  return (
    <>
      <Stack testID="native-assets-holding" gap={20}>
        <PriceView
          holding={holding()}
          observations={data().prices.total}
          caption={caption()}
          today={data().day}
          series={props.series}
          focus={props.focus}
          cursor={props.cursor}
          marks={data().marks}
          cost={data().average_price_scaled}
          remember={(mode) => props.run({ type: "chart-mode", mode })}
        />
        <If when={holding().binding && refresh()?.state === "failed"}>
          <Action
            label={tr("重试刷新价格")}
            variant="ghost"
            size="compact"
            run={() => props.run({ type: "refresh-prices", period: "all" })}
          />
        </If>
        <If when={data().trades.total > 0}>
          <Stack gap={6}>
            <If when={holding().metrics?.adjusted_price_scaled}>
              {(price) => (
                <ActionRow
                  id="share-adjusted-price"
                  label={tr("按变动后份额折算")}
                  value={nativePrice(price(), holding().currency)}
                  subtitle={
                    holding().quote_day
                      ? tr("原报价 %{day}", { day: dated(holding().quote_day ?? "") })
                      : undefined
                  }
                  run={() => props.run({ type: "update-price", day: data().day })}
                />
              )}
            </If>
            <If when={manualMark()}>
              {(mark) => (
                <ActionRow
                  label={tr("按手动价格 %{price} 估值", {
                    price: displayPrice(mark().price, holding().currency),
                  })}
                  value={dated(mark().day)}
                  id="holding-valuation-price"
                  run={() => props.run({ type: "update-price", day: mark().day })}
                />
              )}
            </If>
            <Position data={data()} />
          </Stack>
        </If>
        <If
          when={
            holding().price_scaled === null &&
            (BigInt(holding().quantity_scaled) > 0n || !data().trades.total)
          }
        >
          <ActionRow
            id="holding-first-price"
            label={tr("录入价格")}
            run={() => props.run({ type: "update-price", day: data().day })}
          />
        </If>
        <If when={!holding().binding}>
          <ActionRow
            label={tr("关联市场标的")}
            subtitle={tr("自动获取每日价格")}
            id="holding-bind-listing"
            run={() => props.run({ type: "bind-listing" })}
          />
        </If>
        <Contributions />
        <If when={data().trades.total > 0}>
          <Section>
            <TransactionsHeading count={data().trades.total} explain={explain()} />
            <ContinuousList
              items={props.trades.items()}
              keyExtractor={(row) => row.id}
              resource={props.trades}
              autoLoad={false}
              testID="holding-trades"
            >
              {(row, index) => (
                <Stack gap={0}>
                  {index() > 0 && <Hairline />}
                  <TradeRow
                    row={row()}
                    currency={holding().currency}
                    index={index()}
                    run={props.run}
                  />
                </Stack>
              )}
            </ContinuousList>
          </Section>
        </If>
      </Stack>
      <PriceSources
        input={props.input}
        scope={props.scope}
        active={props.active}
        security={holding().id}
        instrument={props.series.display()?.instrument}
        point={props.cursor.point()}
        summary={quote()}
        name={
          holding().binding?.market === "us_stock" && holding().name !== holding().binding?.symbol
            ? holding().name
            : undefined
        }
      />
    </>
  );
}

export function HoldingScreen(
  props: AssetPageProps & { id: string; input?: FeatureInput },
): JSX.Element {
  const native = useCommand(EXT, props);
  const active = () => props.active !== false;
  const layout = usePortfolioLayout(() => props.scope, native.error.set);
  const focus = signal<PriceWindow>({ period: "month", cursor: null });
  const series = useQuery<NaviExtension.ValuationSeriesResult>(
    EXT,
    () => props.scope,
    () => ({ type: "valuation-series", security: props.id, ...focus() }),
    active,
    () => props.id,
  );
  const trades = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => ({
      type: "holding-detail",
      currency: layout.settings().currency,
      id: props.id,
      // Count all observed days separately from the selected chart window.
      period: "all",
      trades: page,
      prices: { offset: 0, limit: 1 },
    }),
    () => active() && layout.ready(),
    TRADE_PAGE_SIZE,
    (data: Detail) => data.trades,
    () => "holding",
  );
  const cursor = usePriceCursor(series);
  return actionOwner(props, native, () => (
    <QueryContent
      query={trades}
      render={(data) => (
        <HoldingPage
          input={props.input}
          scope={props.scope}
          active={active()}
          data={data()}
          trades={trades}
          series={series}
          cursor={cursor}
          focus={focus}
          run={(target) => native.run({ type: "holding-action", id: props.id, target })}
        />
      )}
    />
  ));
}
