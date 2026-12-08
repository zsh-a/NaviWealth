import {
  nativePrice,
  percentTenths,
  scaledUnits,
  signedNativeAmount,
} from "naviwealth-sdk/assets/format";
import { chartMillionths, displayAmount, formatNativeAmount } from "naviwealth-sdk/assets/money";
import {
  ActionButton,
  ActionRow,
  Caption,
  Choice,
  Contributions,
  Facts,
  InteractiveTrend,
  MoneyMetric,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, Hairline } from "naviwealth-sdk/ui";
import type { JSX, Signal } from "nsh";
import { computed, fontScale, View } from "nsh";
import { HistoryDisclosure } from "./detail";

type Detail = NaviExtension.HoldingDetailResult;
type Period = NaviExtension.HoldingPeriod;
type Price = NaviExtension.HoldingPrice;
type Trade = NaviExtension.HoldingTrade;
export const TRADE_PAGE_SIZE = 4;
export const PRICE_PAGE_SIZE = 8;
export const PERIODS: readonly { value: Period; label: string; shortLabel?: string }[] = [
  { value: "week", label: "近 7 天", shortLabel: "7天" },
  { value: "month", label: "近 30 天", shortLabel: "30天" },
  { value: "quarter", label: "近 90 天", shortLabel: "90天" },
  { value: "year", label: "近 1 年", shortLabel: "1年" },
  { value: "year-to-date", label: "今年以来", shortLabel: "今年" },
  { value: "all", label: "全部" },
];
const KINDS: Record<NaviExtension.HoldingTradeKind, string> = {
  opening: "期初持仓",
  buy: "买入",
  sell: "卖出",
  dividend: "分红",
};
export function refreshSupported(period: Period): boolean {
  return period !== "week" && period !== "month";
}
const MARKET: Partial<Record<string, string>> = {
  cn_a: "A 股",
  hk_stock: "港股",
  us_stock: "美股",
};
function sourceLabel(source: string | null): string {
  return source === "manual"
    ? "手动录入"
    : source === "tencent"
      ? "腾讯行情"
      : (source ?? "来源未记录");
}
function quoteCaption(data: Detail): string | null {
  const { holding, quote_observation: obs } = data;
  if (holding.quote_day === null || holding.price_scaled === null) {
    return null;
  }
  const source = sourceLabel(holding.quote_source);
  const previous = obs?.previous_close === true ? " · 前收盘价" : "";
  return `${source}${previous} · ${holding.quote_day}${obs?.earlier === true ? " · 较早报价" : ""}`;
}
function Valuation(props: { data: Detail }): JSX.Element {
  const data = () => props.data;
  const holding = () => data().holding;
  const binding = () => holding().binding;
  const currency = () => holding().currency;
  const open = computed(() => BigInt(holding().quantity_scaled) > 0n);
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
      ? "positive"
      : amount !== null && BigInt(amount) < 0n
        ? "danger"
        : "muted";
  };
  return (
    <Stack gap={8}>
      <Caption
        text={`${currency()}${binding() === null ? "" : ` · ${binding()?.symbol}`}${open() ? "" : data().closed_at !== null ? " · 已清仓" : " · 尚无在持数量"}`}
      />
      {data().closed_at !== null && !open() && (
        <Caption text={`清仓时间 ${data().closed_at?.replace("T", " ")}`} />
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
        label={open() ? (holding().basis === "cost" ? "成本估值" : "当前市值") : "累计实现收益"}
        signed={!open()}
        testID="asset-holding-value"
      />
      {open() && (
        <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 6, alignItems: "baseline" }}>
          <Caption text="未实现盈亏" />
          <DesignText variant="callout" tone={tone()}>
            {change()}
          </DesignText>
          {() => {
            const day = holding().quote_day;
            return day ? <Caption text={day} /> : null;
          }}
        </View>
      )}
      {open() && holding().basis === "cost" && (
        <Caption text="暂无可用报价，按成本估值；未实现盈亏不可用。" />
      )}
    </Stack>
  );
}

function HoldingActions(props: { data: Detail }) {
  const open = computed(() => BigInt(props.data.holding.quantity_scaled) > 0n);
  return (
    <Stack gap={8}>
      <View style={{ flexDirection: fontScale() > 1.2 ? "column" : "row", gap: 8 }}>
        <View style={{ flex: 1 }}>
          <ActionButton variant="tonal" icon="pencil" label="记录交易" action="holding-record" />
        </View>
        {open() && (
          <View style={{ flex: 1 }}>
            <ActionButton
              variant="ghost"
              icon="chart"
              label="更新价格"
              action="holding-update-price"
            />
          </View>
        )}
      </View>
    </Stack>
  );
}
function HoldingFacts(props: { data: Detail }): JSX.Element {
  return () => {
    const { data } = props;
    const { holding } = data;
    const currency = holding.currency;
    const price = holding.price_scaled === null ? "—" : nativePrice(holding.price_scaled, currency);
    const realized = [
      { title: "累计分红", value: formatNativeAmount(data.dividends_minor, currency) },
      { title: "已实现盈亏", value: signedNativeAmount(data.realized_minor, currency) },
    ];
    return (
      <Section title="持仓信息">
        <Stack gap={0}>
          <Facts
            items={[
              { title: "数量", value: scaledUnits(holding.quantity_scaled, true) },
              {
                title: "单位成本",
                value:
                  data.average_price_scaled === null
                    ? "—"
                    : nativePrice(data.average_price_scaled, currency),
              },
              { title: "持仓成本", value: formatNativeAmount(holding.cost_minor, currency) },
            ]}
          />
          <Hairline />
          <ActionRow
            label="现价"
            subtitle={quoteCaption(data) ?? "尚无报价"}
            value={price}
            action="holding-price-history"
          />
          <Hairline />
          <Facts items={realized} />
        </Stack>
      </Section>
    );
  };
}
function PriceTrend(props: {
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
      return `${props.loading ? "读取中" : "上次结果"} · ${item?.shortLabel ?? item?.label ?? ""}`;
    }
    return !safe()
      ? "价格超出图形精确范围，完整价格可在价格记录中查看。"
      : chart().length < 2
        ? "本期没有足够的报价绘制趋势。"
        : null;
  };
  return (
    <Stack gap={8}>
      <DesignText variant="headline">单位价格走势</DesignText>
      <InteractiveTrend
        label="单位价格走势"
        points={chart()}
        status={status()}
        selectionKey={props.data.period}
        compact={true}
        connect_observed={true}
        sparse={true}
      />
      <Choice controlKey="holding-period" label="价格期间" value={props.period} options={PERIODS} />
    </Stack>
  );
}

type PageKind = "prices" | "trades";
function Pager(props: {
  page: NaviExtension.Page<unknown>;
  kind: PageKind;
  previous: boolean;
  loading: boolean;
}): JSX.Element {
  return () => {
    const { page, kind } = props;
    if (page.total <= page.limit) {
      return null;
    }
    const label = kind === "prices" ? "报价" : "交易";
    return (
      <View style={{ flexDirection: "row", flexWrap: "wrap", alignItems: "center", gap: 4 }}>
        <View style={{ flex: 1 }}>
          <Caption
            text={`${page.offset + 1}–${page.offset + page.items.length} / ${page.total}${props.previous ? (props.loading ? " · 读取中" : " · 上次结果") : ""}`}
          />
        </View>
        {page.offset > 0 && (
          <ActionButton
            variant="ghost"
            label={`上一页${label}`}
            action={`holding-${kind}-prev`}
            disabled={props.previous}
            payload={{ offset: Math.max(0, page.offset - page.limit) }}
          />
        )}
        {page.offset + page.items.length < page.total && (
          <ActionButton
            variant="ghost"
            label={`下一页${label}`}
            action={`holding-${kind}-next`}
            disabled={props.previous}
            payload={{ offset: page.offset + page.limit }}
          />
        )}
      </View>
    );
  };
}
function PriceHistory(props: {
  data: Detail;
  expanded: Signal<boolean>;
  previous: boolean;
  loading: boolean;
}): JSX.Element {
  return () => {
    const { data, expanded } = props;
    const page = data.prices;
    const currency = data.holding.currency;
    const period = PERIODS.find((period) => period.value === data.period);
    return (
      <Stack gap={0}>
        <HistoryDisclosure
          title="本期价格记录"
          subtitle={`${period?.label ?? ""} · ${page.total} 个报价`}
          id="holding-prices-toggle"
          expanded={expanded()}
          toggle={() => expanded.set(!expanded())}
        />
        <If when={expanded()}>
          <Hairline />
          <Caption text={`${data.from} — ${data.to}`} />
          {data.holding.binding !== null && refreshSupported(data.period) && (
            <ActionRow label="刷新本期价格" action="holding-refresh-prices" />
          )}
          {page.total > data.trend.length && (
            <Caption
              text={`本期共 ${page.total} 个实际报价，图中抽样 ${data.trend.length} 点并保留首末日期。`}
            />
          )}
          {page.total === 0 ? (
            <Caption text="没有已保存的本期报价。" />
          ) : (
            <Facts
              items={page.items.map((point: Price) => ({
                title: point.day,
                sub: sourceLabel(point.source),
                value: nativePrice(point.price_scaled, currency),
              }))}
            />
          )}
          <Pager page={page} kind="prices" previous={props.previous} loading={props.loading} />
        </If>
      </Stack>
    );
  };
}
function PricingDetails(props: {
  data: Detail;
  pricesOpen: Signal<boolean>;
  previous: boolean;
  loading: boolean;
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
    <Section title="报价与标的">
      <Stack gap={0}>
        <ActionRow
          label={binding() === null ? "关联市场标的" : "修改关联标的"}
          subtitle={bindingLabel()}
          action="holding-bind-listing"
        />
        {observation()?.observed_at && <Caption text={`采样时间 ${observation()?.observed_at}`} />}
        <Hairline />
        <PriceHistory
          data={props.data}
          expanded={props.pricesOpen}
          previous={props.previous}
          loading={props.loading}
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
        subtitle={`${row.day} ${row.time.slice(0, 5)}${isDividend ? "" : ` · ${scaledUnits(row.quantity_scaled, true)} 份`}`}
        value={
          row.kind === "opening"
            ? formatNativeAmount(row.settlement_minor, currency)
            : signedNativeAmount(row.settlement_minor, currency)
        }
      />
    );
  };
}
export function HoldingPage(props: {
  data: Detail;
  pricesOpen: Signal<boolean>;
  period: Period;
  previous: boolean;
  loading: boolean;
}): JSX.Element {
  const data = () => props.data;
  const trades = computed(() => data().trades, {
    equals: (old, next) => JSON.stringify(old) === JSON.stringify(next),
  });
  return (
    <Stack testID="native-assets-holding" gap={20}>
      <Stack gap={12}>
        <Valuation data={data()} />
        <HoldingActions data={data()} />
        <Hairline />
        <PriceTrend
          data={data()}
          period={props.period}
          previous={props.previous}
          loading={props.loading}
        />
      </Stack>
      <Hairline />
      <HoldingFacts data={data()} />
      <Contributions />
      <Hairline />
      <Section title="交易记录">
        <Stack gap={0}>
          {trades().total === 0 ? (
            <Caption text="尚无交易记录。" />
          ) : (
            trades().items.map((row, index) => (
              <Stack gap={0}>
                {index > 0 && <Hairline />}
                <TradeRow row={row} currency={data().holding.currency} index={index} />
              </Stack>
            ))
          )}
          <Pager page={trades()} kind="trades" previous={props.previous} loading={props.loading} />
        </Stack>
      </Section>
      <Hairline />
      <PricingDetails
        data={data()}
        pricesOpen={props.pricesOpen}
        previous={props.previous}
        loading={props.loading}
      />
    </Stack>
  );
}
