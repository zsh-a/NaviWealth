import type { JSX } from "nsh";
import { fontScale, View } from "nsh";
import {
  nativePrice,
  percentTenths,
  scaledUnits,
  signedNativeAmount,
} from "../../native-sdk/assets/format";
import { formatNativeAmount } from "../../native-sdk/assets/money";
import {
  ActionButton,
  ActionRow,
  Caption,
  Choice,
  Contributions,
  Facts,
  Glass,
  Metric,
  MoneyMetric,
  Section,
  Sparkline,
  Stack,
} from "../../native-sdk/assets/ui";
import { DesignIcon, DesignText, Surface } from "../../native-sdk/ui";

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
  { value: "year-to-date", label: "今年以来", shortLabel: "今年" },
  { value: "year", label: "近 1 年", shortLabel: "1年" },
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
    const { holding, closed_at: closed, binding } = data;
    const currency = holding.currency;
    const open = BigInt(holding.quantity_scaled) > 0n;
    const gain = holding.unrealized_minor;
    const change =
      gain === null
        ? "—"
        : `${signedNativeAmount(gain, currency)}${data.unrealized_tenths === null ? "" : ` · ${percentTenths(data.unrealized_tenths)}`}`;
    return (
      <Stack gap={14}>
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
          label={open ? (holding.basis === "cost" ? "成本估值" : "市值") : "累计实现收益"}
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
      <View style={{ alignItems: "flex-start" }}>
        <ActionButton variant="ghost" label="编辑持仓" action="holding-edit-holding" />
      </View>
    </Stack>
  );
}
function HoldingFacts(props: { data: Detail }): JSX.Element {
  return () => {
    const { data } = props;
    const { holding } = data;
    const currency = holding.currency;
    return (
      <Section title="持仓信息">
        <Glass padding={14} gap={0}>
          <Facts
            items={[
              { title: "数量", value: scaledUnits(holding.quantity_scaled) },
              {
                title: "平均成本",
                value:
                  data.average_price_scaled === null
                    ? "—"
                    : nativePrice(data.average_price_scaled, currency),
              },
              { title: "持仓成本", value: formatNativeAmount(holding.cost_minor, currency) },
              {
                title: "最近单位价格",
                sub: holding.quote_day ?? undefined,
                value:
                  holding.price_scaled === null ? "—" : nativePrice(holding.price_scaled, currency),
              },
              { title: "已实现盈亏", value: signedNativeAmount(data.realized_minor, currency) },
              { title: "分红", value: formatNativeAmount(data.dividends_minor, currency) },
              {
                title: "累计实现收益",
                value: signedNativeAmount(data.realized_total_minor, currency),
              },
            ]}
          />
        </Glass>
      </Section>
    );
  };
}
function MarketBinding(props: { data: Detail }): JSX.Element {
  return () => {
    const { data } = props;
    const { holding, binding, quote_observation: obs } = data;
    const caption = quoteCaption(data);
    return (
      <Section title="报价与标的">
        {binding === null ? (
          <Caption text="尚未关联市场标的。" />
        ) : (
          <Facts
            items={[
              { title: "市场", value: MARKET[binding.market] ?? binding.market },
              { title: "标的代码", value: binding.symbol },
              { title: "报价币种", value: binding.currency },
            ]}
          />
        )}
        <ActionRow
          label={binding === null ? "关联市场标的" : "修改关联标的"}
          action="holding-bind-listing"
        />
        {caption === null || holding.price_scaled === null ? (
          <Caption text="尚无报价。" />
        ) : (
          [
            textParts(caption).map((part) => <Caption text={part} />),
            obs?.observed_at !== null && obs?.observed_at !== undefined && (
              <Caption text={`采样时间 ${obs.observed_at}`} />
            ),
          ]
        )}
        <ActionRow label="价格历史" action="holding-price-history" />
      </Section>
    );
  };
}
/** Only chart geometry may convert a validated scaled integer to a float;
 * reject even a representable integer if division loses its sixth digit. */
function chartPrice(scaled: string): number | null {
  const exact = BigInt(scaled);
  if (exact <= 0n || exact > BigInt(Number.MAX_SAFE_INTEGER)) {
    return null;
  }
  const value = Number(exact) / 1_000_000;
  return value <= 1_000_000_000_000 && BigInt(Math.round(value * 1_000_000)) === exact
    ? value
    : null;
}
function PriceTrend(props: { data: Detail }): JSX.Element {
  return () => {
    const { data } = props;
    const currency = data.holding.currency;
    const points = data.trend.map((point) => ({
      day: point.day,
      value: chartPrice(point.price_scaled),
    }));
    const safe = points.every((point) => point.value !== null);
    return (
      <Section title="单位价格走势">
        <Choice
          controlKey="holding-period"
          label="价格期间"
          value={data.period}
          options={PERIODS.map((period) => ({ ...period }))}
        />
        <Caption text={`${data.from} — ${data.to}`} />
        {data.binding !== null && refreshSupported(data.period) && (
          <ActionRow label="刷新本期价格" action="holding-refresh-prices" />
        )}
        {data.trend.length === 0 ? (
          <Caption text="本期间没有报价。" />
        ) : data.trend.length === 1 ? (
          [
            <Metric
              value={nativePrice(data.trend[0].price_scaled, currency)}
              caption={data.trend[0].day}
            />,
            <Caption text={sourceLabel(data.trend[0].source)} />,
          ]
        ) : safe ? (
          <Sparkline
            label="单位价格"
            unit={currency}
            points={points}
            inspect={true}
            compact={true}
            connect_observed={true}
            sparse={true}
          />
        ) : (
          <Caption text="价格超出图形精确范围，完整原始价格见下方。" />
        )}
        {data.prices.total > data.trend.length && (
          <Caption
            text={`本期共 ${data.prices.total} 个实际报价，图中抽样 ${data.trend.length} 点并保留首末日期；下方记录完整分页。`}
          />
        )}
        {data.trend.length > 1 && safe && <Caption text="沿真实报价日期绘制，不为缺失日期补价。" />}
      </Section>
    );
  };
}
type PageKind = "prices" | "trades";
function Pager(props: { page: NaviExtension.Page<unknown>; kind: PageKind }): JSX.Element {
  return () => {
    const { page, kind } = props;
    const noun = kind === "prices" ? "个报价" : "笔交易";
    const label = kind === "prices" ? "报价" : "交易";
    return (
      <Stack>
        <Caption
          text={
            page.total === 0
              ? `共 0 ${noun}`
              : `第 ${page.offset + 1}–${page.offset + page.items.length} / 共 ${page.total} ${noun}`
          }
        />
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
      </Stack>
    );
  };
}
function PriceHistory(props: { page: NaviExtension.Page<Price>; currency: string }): JSX.Element {
  return () => {
    const { page, currency } = props;
    return (
      <Section title="本期价格记录">
        {page.total === 0 ? (
          <Caption text="没有已保存的本期报价。" />
        ) : (
          <Facts
            items={page.items.map((point) => ({
              title: point.day,
              sub: sourceLabel(point.source),
              value: nativePrice(point.price_scaled, currency),
            }))}
          />
        )}
        <Pager page={page} kind="prices" />
      </Section>
    );
  };
}
function textParts(text: string): string[] {
  const chars = [...text];
  const parts: string[] = [];
  for (let i = 0; i < chars.length; i += 160) {
    parts.push(chars.slice(i, i + 160).join(""));
  }
  return parts;
}
function TradeRow(props: { row: Trade; currency: string; index: number }): JSX.Element {
  return () => {
    const { row, currency, index } = props;
    return (
      <Stack>
        <ActionRow
          label={`${KINDS[row.kind]} · ${row.day} ${row.time}`}
          action={`holding-trade-${index}`}
          payload={{ id: row.id, day: row.day }}
        />
        <Facts
          items={[
            ...(row.kind === "dividend"
              ? []
              : [
                  { title: "数量", value: scaledUnits(row.quantity_scaled) },
                  { title: "成交单位价格", value: nativePrice(row.price_scaled, currency) },
                ]),
            ...(row.kind === "dividend"
              ? [{ title: "分红金额", value: formatNativeAmount(row.amount_minor, currency) }]
              : []),
            { title: "费用", value: formatNativeAmount(row.fee_minor, currency) },
            ...(row.cash_account === null
              ? [{ title: "资金账户", value: "未关联" }]
              : textParts(row.cash_account).map((part, index) => ({
                  title: index === 0 ? "资金账户" : "资金账户（续）",
                  value: part,
                }))),
          ]}
        />
      </Stack>
    );
  };
}
export function HoldingPage(props: { data: Detail }): JSX.Element {
  return () => {
    const { data } = props;
    return (
      <Stack testID="native-assets-holding">
        <Valuation data={data} />
        <PriceTrend data={data} />
        <HoldingActions data={data} />
        <HoldingFacts data={data} />
        <MarketBinding data={data} />
        <PriceHistory page={data.prices} currency={data.holding.currency} />
        <Contributions />
        <Section title="交易记录">
          <Caption text="全部历史交易，不受价格期间影响。" />
          {data.trades.total === 0 ? (
            <Caption text="尚无交易记录。" />
          ) : (
            data.trades.items.map((row, index) => (
              <TradeRow row={row} currency={data.holding.currency} index={index} />
            ))
          )}
          <Pager page={data.trades} kind="trades" />
        </Section>
      </Stack>
    );
  };
}
