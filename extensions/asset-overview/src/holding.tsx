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
  ActionPair,
  ActionRow,
  ASSET_PERIODS,
  Caption,
  Choice,
  Contributions,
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
import { ContinuousList, DesignText, FocusBand, Hairline, Metric } from "naviwealth-sdk/ui";
import type { JSX, Signal } from "nsh";
import { computed, fontScale, signal, View } from "nsh";
import type { AssetPages } from "./continuous";
import { HistoryDisclosure } from "./detail";
import { tr } from "./i18n";

type Detail = NaviExtension.HoldingDetailResult;
type Period = NaviExtension.HoldingPeriod;
type Price = NaviExtension.HoldingPrice;
type Trade = NaviExtension.HoldingTrade;
export const TRADE_PAGE_SIZE = 4;
export const PRICE_PAGE_SIZE = 8;
export const PERIODS = ASSET_PERIODS;
const KINDS: Record<NaviExtension.HoldingTradeKind, string> = {
  opening: tr("期初持仓"),
  buy: tr("买入"),
  sell: tr("卖出"),
  dividend: tr("分红"),
};
export function refreshSupported(period: Period): boolean {
  return period !== "week" && period !== "month";
}
const MARKET: Partial<Record<string, string>> = {
  cn_a: tr("A 股"),
  hk_stock: tr("港股"),
  us_stock: tr("美股"),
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
  return `${source}${previous} · ${civilDate(holding.quote_day)}${obs?.earlier === true ? tr(" · 较早报价") : ""}`;
}
function Valuation(props: { data: Detail }): JSX.Element {
  const data = () => props.data;
  const holding = () => data().holding;
  const currency = () => holding().currency;
  const open = computed(() => BigInt(holding().quantity_scaled) > 0n);
  const caption = () => {
    const { price_scaled, binding, currency } = holding();
    const price =
      open() && price_scaled !== null
        ? `${tr("现价")} ${displayMoneyLabel(nativePrice(price_scaled, currency))}`
        : currency;
    const status = open()
      ? ""
      : data().closed_at !== null
        ? tr(" · 已清仓")
        : tr(" · 尚无在持数量");
    return `${price}${binding === null ? "" : ` · ${binding.symbol}`}${status}`;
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
        <Caption text={tr("清仓时间 %{v}", { v: data().closed_at?.replace("T", " ") })} />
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
      {open() && (
        <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 6, alignItems: "baseline" }}>
          <Caption text={tr("未实现盈亏")} />
          <DesignText variant="callout" tone={tone()}>
            {change()}
          </DesignText>
          {() => {
            const day = holding().quote_day;
            return day ? <Caption text={civilDate(day)} /> : null;
          }}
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
      primary={{ icon: "pencil", label: tr("记录交易"), action: "holding-record" }}
      secondary={
        open() ? { icon: "chart", label: tr("更新价格"), action: "holding-update-price" } : null
      }
    />
  );
}
function HoldingFacts(props: { data: Detail }): JSX.Element {
  return () => {
    const { data } = props;
    const { holding } = data;
    const currency = holding.currency;
    const price = holding.price_scaled === null ? "—" : nativePrice(holding.price_scaled, currency);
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
      <Section title={tr("持仓信息")}>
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
          <Hairline />
          <ActionRow
            label={tr("现价")}
            subtitle={quoteCaption(data) ?? tr("尚无报价")}
            value={price}
            action="holding-price-history"
          />
          {realized.length > 0 && (
            <>
              <Hairline />
              <Facts items={realized} />
            </>
          )}
        </Stack>
      </Section>
    );
  };
}
function PriceTrend(props: {
  inspection: Signal<Inspection | null>;
  data: Detail;
  period: Period;
  previous: boolean;
  loading: boolean;
}): JSX.Element {
  const points = computed(
    () =>
      props.data.trend.map((point) => ({
        day: point.day,
        value: chartMillionths(point.price_scaled),
        amount: nativePrice(point.price_scaled, props.data.holding.currency),
      })),
    { equals: (old, next) => JSON.stringify(old) === JSON.stringify(next) },
  );
  const safe = computed(() => points().every((point) => point.value !== null));
  const chart = computed(() => (safe() && points().length >= 2 ? points() : []));
  const status = () => {
    if (props.previous) {
      const item = PERIODS.find((item) => item.value === props.data.period);
      return `${props.loading ? tr("读取中") : tr("上次结果")} · ${item?.shortLabel ?? item?.label ?? ""}`;
    }
    return !safe()
      ? tr("价格超出图形精确范围，完整价格可在价格记录中查看。")
      : chart().length < 2
        ? tr("本期没有足够的报价绘制趋势。")
        : null;
  };
  return (
    <Stack gap={8}>
      <If
        when={!props.loading && !props.previous && chart().length < 2}
        else={
          <InteractiveTrend
            headline={props.inspection}
            label={tr("单位价格走势")}
            points={chart()}
            status={status()}
            selectionKey={props.data.period}
            compact={true}
            connect_observed={true}
            sparse={true}
          />
        }
      >
        <View style={{ gap: 8 }}>
          <Caption text={status() ?? tr("本期暂无报价")} />
          {props.data.holding.binding !== null && (
            <ActionRow label={tr("刷新本期价格")} action="holding-refresh-prices" />
          )}
        </View>
      </If>
      <Choice
        controlKey="holding-period"
        label={tr("价格期间")}
        value={props.period}
        options={PERIODS}
      />
    </Stack>
  );
}

const dated = (day: string) => civilDate(day, undefined, false, true);

function PriceHistory(props: {
  data: Detail;
  expanded: Signal<boolean>;
  prices: AssetPages<Price>;
  previous: boolean;
}): JSX.Element {
  return () => {
    const { data, expanded } = props;
    const page = data.prices;
    const currency = data.holding.currency;
    const period = PERIODS.find((period) => period.value === data.period);
    return (
      <Stack gap={0}>
        <HistoryDisclosure
          title={tr("本期价格记录")}
          subtitle={tr("%{v} · %{total} 个报价", { v: period?.label ?? "", total: page.total })}
          id="holding-prices-toggle"
          expanded={expanded()}
          toggle={() => expanded.set(!expanded())}
        />
        <If when={expanded()}>
          <Hairline />
          <Caption text={`${dated(data.from)} — ${dated(data.to)}`} />
          {data.holding.binding !== null && refreshSupported(data.period) && (
            <ActionRow label={tr("刷新本期价格")} action="holding-refresh-prices" />
          )}
          {page.total > data.trend.length && (
            <Caption
              text={tr("本期共 %{total} 个实际报价，图中抽样 %{length} 点并保留首末日期。", {
                total: page.total,
                length: data.trend.length,
              })}
            />
          )}
          {props.previous ? (
            <Caption text={tr("正在读取所选期间…")} />
          ) : (
            <ContinuousList
              items={props.prices.items()}
              keyExtractor={(point) => point.day}
              resource={props.prices}
              autoLoad={false}
              testID="holding-prices"
              empty={<Caption text={tr("没有已保存的本期报价。")} />}
            >
              {(point, index) => (
                <Stack gap={0}>
                  {index() > 0 && <Hairline />}
                  <Facts
                    items={[
                      {
                        title: dated(point().day),
                        sub: sourceLabel(point().source),
                        value: nativePrice(point().price_scaled, currency),
                      },
                    ]}
                  />
                </Stack>
              )}
            </ContinuousList>
          )}
        </If>
      </Stack>
    );
  };
}
function PricingDetails(props: {
  data: Detail;
  pricesOpen: Signal<boolean>;
  prices: AssetPages<Price>;
  previous: boolean;
}) {
  const binding = () => props.data.holding.binding;
  const observation = () => props.data.quote_observation;
  const bindingLabel = () => {
    const current = binding();
    return current
      ? `${MARKET[current.market] ?? current.market} · ${current.symbol} · ${current.currency}`
      : undefined;
  };
  return (
    <Section title={tr("报价与标的")}>
      <Stack gap={0}>
        <ActionRow
          label={binding() === null ? tr("关联市场标的") : tr("修改关联标的")}
          subtitle={bindingLabel()}
          action="holding-bind-listing"
        />
        {observation()?.observed_at && (
          <Caption
            text={tr("采样时间 %{v}", { v: formatObservedTime(observation()?.observed_at ?? "") })}
          />
        )}
        <Hairline />
        <PriceHistory
          data={props.data}
          expanded={props.pricesOpen}
          previous={props.previous}
          prices={props.prices}
        />
      </Stack>
    </Section>
  );
}

function TradeRow(props: { row: Trade; currency: string; index: number }): JSX.Element {
  return () => {
    const { row, currency, index } = props;
    const isDividend = row.kind === "dividend";
    return (
      <ActionRow
        label={KINDS[row.kind]}
        action={`holding-trade-${index}`}
        payload={{ id: row.id, day: row.day }}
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
function HoldingSummary(props: { data: Detail; inspection: Inspection | null }): JSX.Element {
  return () => {
    const { trend, period, holding } = props.data;
    const selection = props.inspection;
    const point =
      selection?.key === period && trend.at(-1)?.day !== selection.day
        ? trend.find((p) => p.day === selection.day)
        : undefined;
    if (!point) {
      return <Valuation data={props.data} />;
    }
    const delta = BigInt(point.price_scaled) - BigInt(trend[0].price_scaled);
    return (
      <Stack gap={8}>
        <DesignText variant="subhead" tone="muted">
          {`${tr("单位价格走势")} · ${dated(point.day)}`}
        </DesignText>
        <Metric
          value={displayMoneyLabel(nativePrice(point.price_scaled, holding.currency))}
          scale="display"
        />
        <DesignText
          variant="callout"
          numeric
          tone={delta > 0n ? "gain" : delta < 0n ? "loss" : "muted"}
        >
          {point === trend[0]
            ? tr("区间起点")
            : tr("较 %{day}：%{v}", {
                day: civilDate(trend[0].day),
                v: (delta > 0n ? "+" : "") + scaledUnits(delta.toString(), true),
              })}
        </DesignText>
      </Stack>
    );
  };
}

export function HoldingPage(props: {
  data: Detail;
  pricesOpen: Signal<boolean>;
  trades: AssetPages<Trade>;
  prices: AssetPages<Price>;
  period: Period;
  previous: boolean;
  loading: boolean;
}): JSX.Element {
  const data = () => props.data;
  const inspection = signal<Inspection | null>(null);
  return (
    <Stack testID="native-assets-holding" gap={20}>
      <FocusBand gap={10}>
        <HoldingSummary data={data()} inspection={inspection()} />
        <PriceTrend
          inspection={inspection}
          data={data()}
          period={props.period}
          previous={props.previous}
          loading={props.loading}
        />
      </FocusBand>
      <HoldingActions data={data()} />
      <HoldingFacts data={data()} />
      <Contributions />
      <Hairline />
      <PricingDetails
        data={data()}
        pricesOpen={props.pricesOpen}
        prices={props.prices}
        previous={props.previous}
      />
      <Hairline />
      <Section title={tr("交易记录")}>
        <Caption text={tr("共 %{total} 笔交易", { total: data().trades.total })} />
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
              <TradeRow row={row()} currency={data().holding.currency} index={index()} />
            </Stack>
          )}
        </ContinuousList>
      </Section>
    </Stack>
  );
}
