import type { JSX, Signal } from "nsh";
import { fontScale, View } from "nsh";
import {
  nativePrice,
  percentTenths,
  scaledUnits,
  signedNativeAmount,
} from "../../native-sdk/assets/format";
import { chartMillionths, displayAmount, formatNativeAmount } from "../../native-sdk/assets/money";
import {
  ActionButton,
  ActionRow,
  Caption,
  Choice,
  Contributions,
  Facts,
  Glass,
  InteractiveTrend,
  MoneyMetric,
  Section,
  Stack,
} from "../../native-sdk/assets/ui";
import { DesignIcon, DesignText, Hairline, Surface } from "../../native-sdk/ui";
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
  return () => {
    const { data } = props;
    const { holding, closed_at: closed } = data;
    const { binding } = holding;
    const currency = holding.currency;
    const open = BigInt(holding.quantity_scaled) > 0n;
    const gain = holding.unrealized_minor;
    const change =
      gain === null
        ? "—"
        : `${displayAmount(gain, currency, true)}${holding.unrealized_tenths === null ? "" : ` · ${percentTenths(holding.unrealized_tenths)}`}`;
    return (
      <Stack gap={9}>
        <View style={{ flexDirection: "row", alignItems: "center", gap: 12 }}>
          <Surface kind="control" padding={11} radius={14}>
            <DesignIcon icon="chart" size={22} />
          </Surface>
          <View style={{ flex: 1, minWidth: 0, gap: 3 }}>
            <DesignText variant="headline">{holding.name}</DesignText>
            <Caption
              text={`${currency}${binding === null ? "" : ` · ${binding.symbol}`} · ${scaledUnits(holding.quantity_scaled, true)}${open ? "" : closed !== null ? " · 已清仓" : " · 尚无在持数量"}`}
            />
          </View>
        </View>
        {closed !== null && !open && <Caption text={`清仓时间 ${closed.replace("T", " ")}`} />}
        <MoneyMetric
          minor={
            open ? holding.value_minor : data.trades.total > 0 ? data.realized_total_minor : null
          }
          currency={currency}
          scale="display"
          label={open ? (holding.basis === "cost" ? "成本估值" : undefined) : "累计实现收益"}
          signed={!open}
          testID="asset-holding-value"
        />
        {open && (
          <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 6, alignItems: "baseline" }}>
            <Caption text="未实现盈亏" />
            <DesignText
              variant="callout"
              tone={
                gain !== null && BigInt(gain) > 0n
                  ? "positive"
                  : gain !== null && BigInt(gain) < 0n
                    ? "danger"
                    : "muted"
              }
            >
              {change}
            </DesignText>
            {holding.quote_day && <Caption text={holding.quote_day} />}
          </View>
        )}
        {open && holding.basis === "cost" && (
          <Caption text="暂无可用报价，按成本估值；未实现盈亏不可用。" />
        )}
      </Stack>
    );
  };
}
function HoldingActions(props: { data: Detail }) {
  const open = BigInt(props.data.holding.quantity_scaled) > 0n;
  return (
    <Stack gap={8}>
      <View style={{ flexDirection: fontScale() > 1.2 ? "column" : "row", gap: 10 }}>
        <View style={{ flex: 1 }}>
          <ActionButton variant="glass" icon="pencil" label="记录交易" action="holding-record" />
        </View>
        {open && (
          <View style={{ flex: 1 }}>
            <ActionButton
              variant="glass"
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
        <Glass padding={14} gap={0}>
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
        </Glass>
      </Section>
    );
  };
}
function PriceTrend(props: { data: Detail }): JSX.Element {
  return () => {
    const { data } = props;
    const currency = data.holding.currency;
    if (data.trend.length < 2) {
      return null;
    }
    const points = data.trend.map((point) => ({
      day: point.day,
      value: chartMillionths(point.price_scaled),
      amount: nativePrice(point.price_scaled, currency),
    }));
    if (!points.every((point) => point.value !== null)) {
      return <Caption text="价格超出图形精确范围，完整价格可在价格记录中查看。" />;
    }
    return (
      <InteractiveTrend
        label="单位价格走势"
        points={points}
        selectionKey={data.period}
        compact={true}
        connect_observed={true}
        sparse={true}
      />
    );
  };
}
type PageKind = "prices" | "trades";
function Pager(props: { page: NaviExtension.Page<unknown>; kind: PageKind }): JSX.Element {
  return () => {
    const { page, kind } = props;
    if (page.total <= page.limit) {
      return null;
    }
    const label = kind === "prices" ? "报价" : "交易";
    return (
      <View style={{ flexDirection: "row", flexWrap: "wrap", alignItems: "center", gap: 4 }}>
        <View style={{ flex: 1 }}>
          <Caption text={`${page.offset + 1}–${page.offset + page.items.length} / ${page.total}`} />
        </View>
        {page.offset > 0 && (
          <ActionButton
            variant="ghost"
            label={`上一页${label}`}
            action={`holding-${kind}-prev`}
            payload={{ offset: Math.max(0, page.offset - page.limit) }}
          />
        )}
        {page.offset + page.items.length < page.total && (
          <ActionButton
            variant="ghost"
            label={`下一页${label}`}
            action={`holding-${kind}-next`}
            payload={{ offset: page.offset + page.limit }}
          />
        )}
      </View>
    );
  };
}
function PriceHistory(props: { data: Detail; expanded: Signal<boolean> }): JSX.Element {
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
          <Choice
            controlKey="holding-period"
            label="价格期间"
            value={data.period}
            options={PERIODS}
          />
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
          <Pager page={page} kind="prices" />
        </If>
      </Stack>
    );
  };
}
function PricingDetails(props: { data: Detail; pricesOpen: Signal<boolean> }) {
  return () => {
    const { data, pricesOpen } = props;
    const { quote_observation: observation } = data;
    const { binding } = data.holding;
    return (
      <Section title="报价与标的">
        <Stack gap={0}>
          <ActionRow
            label={binding === null ? "关联市场标的" : "修改关联标的"}
            subtitle={
              binding
                ? `${MARKET[binding.market] ?? binding.market} · ${binding.symbol} · ${binding.currency}`
                : undefined
            }
            action="holding-bind-listing"
          />
          {observation?.observed_at && <Caption text={`采样时间 ${observation.observed_at}`} />}
          <Hairline />
          <PriceHistory data={data} expanded={pricesOpen} />
        </Stack>
      </Section>
    );
  };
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
export function HoldingPage(props: { data: Detail; pricesOpen: Signal<boolean> }): JSX.Element {
  return () => {
    const { data } = props;
    return (
      <Stack testID="native-assets-holding" gap={20}>
        <Stack gap={10}>
          <Valuation data={data} />
          <PriceTrend data={data} />
          <HoldingActions data={data} />
        </Stack>
        <HoldingFacts data={data} />
        <Contributions />
        <Section title="交易记录">
          <Glass padding={14} gap={0}>
            {data.trades.total === 0 ? (
              <Caption text="尚无交易记录。" />
            ) : (
              data.trades.items.map((row, index) => (
                <Stack gap={0}>
                  {index > 0 && <Hairline />}
                  <TradeRow row={row} currency={data.holding.currency} index={index} />
                </Stack>
              ))
            )}
            <Pager page={data.trades} kind="trades" />
          </Glass>
        </Section>
        <PricingDetails data={data} pricesOpen={props.pricesOpen} />
      </Stack>
    );
  };
}
