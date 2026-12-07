import { formatNativeAmount } from "../../sdk/format";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { nativePrice, percentTenths, scaledUnits, signedNativeAmount } from "./format";

type Detail = NaviExtension.HoldingDetailResult;
type Period = NaviExtension.HoldingPeriod;
type Price = NaviExtension.HoldingPrice;
type Trade = NaviExtension.HoldingTrade;
export const TRADE_PAGE_SIZE = 4;
export const PRICE_PAGE_SIZE = 8;
export const PERIODS: readonly { value: Period; label: string }[] = [
  { value: "week", label: "近 7 天" },
  { value: "month", label: "近 30 天" },
  { value: "quarter", label: "近 90 天" },
  { value: "year-to-date", label: "今年以来" },
  { value: "year", label: "近 1 年" },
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
function Valuation({ data }: { data: Detail }): JSX.Element {
  const { holding, closed_at: closed, binding } = data;
  const currency = holding.currency;
  const open = BigInt(holding.quantity_scaled) > 0n;
  const realized = data.realized_total_minor;
  const gain = holding.unrealized_minor;
  const change =
    gain === null
      ? "—"
      : `${signedNativeAmount(gain, currency)}${data.unrealized_tenths === null ? "" : ` · ${percentTenths(data.unrealized_tenths)}`}`;
  const hasTrades = data.trades.total > 0;
  return (
    <section title={holding.name}>
      <text
        text={`${currency}${binding === null ? "" : ` · ${binding.symbol}`}${open ? "" : closed !== null ? " · 已清仓" : " · 尚无在持数量"}`}
      />
      {closed !== null && !open && <text text={`清仓时间 ${closed.replace("T", " ")}`} />}
      <figure
        scale="display"
        value={
          open
            ? formatNativeAmount(holding.value_minor, currency)
            : hasTrades
              ? signedNativeAmount(realized, currency)
              : "—"
        }
        label={open ? (holding.basis === "cost" ? "成本估值" : "市值") : "累计实现收益"}
      />
      {open && <list items={[{ title: "未实现盈亏", value: change }]} />}
      {open && holding.basis === "cost" && (
        <text text="暂无可用报价，按成本估值；未实现盈亏不可用。" />
      )}
      <action-button variant="primary" label="记录交易" action="holding-record" />
      {open && <action-button variant="tonal" label="更新价格" action="holding-update-price" />}
      <action-button variant="ghost" label="编辑持仓" action="holding-edit-holding" />
    </section>
  );
}
function Facts({ data }: { data: Detail }): JSX.Element {
  const { holding } = data;
  const currency = holding.currency;
  return (
    <section title="持仓信息">
      <list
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
          { title: "已实现盈亏", value: signedNativeAmount(data.realized_minor, currency) },
          { title: "分红", value: formatNativeAmount(data.dividends_minor, currency) },
          { title: "累计实现收益", value: signedNativeAmount(data.realized_total_minor, currency) },
        ]}
      />
    </section>
  );
}
function MarketBinding({ data }: { data: Detail }): JSX.Element {
  const { holding, binding, quote_observation: obs } = data;
  const caption = quoteCaption(data);
  return (
    <section title="报价与标的">
      {binding === null ? (
        <text text="尚未关联市场标的。" />
      ) : (
        <list
          items={[
            { title: "市场", value: MARKET[binding.market] ?? binding.market },
            { title: "标的代码", value: binding.symbol },
            { title: "报价币种", value: binding.currency },
          ]}
        />
      )}
      <action-row
        label={binding === null ? "关联市场标的" : "修改关联标的"}
        action="holding-bind-listing"
      />
      {caption === null || holding.price_scaled === null ? (
        <text text="尚无报价。" />
      ) : (
        [
          <metric
            value={nativePrice(holding.price_scaled, holding.currency)}
            caption="最近单位价格"
          />,
          textParts(caption).map((part) => <text text={part} />),
          obs?.observed_at !== null && obs?.observed_at !== undefined && (
            <text text={`采样时间 ${obs.observed_at}`} />
          ),
        ]
      )}
      <action-row label="价格历史" action="holding-price-history" />
    </section>
  );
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
function PriceTrend({ data }: { data: Detail }): JSX.Element {
  const currency = data.holding.currency;
  const points = data.trend.map((point) => ({
    day: point.day,
    value: chartPrice(point.price_scaled),
  }));
  const safe = points.every((point) => point.value !== null);
  return (
    <section title="单位价格走势">
      <control
        control={{
          key: "holding-period",
          label: "价格期间",
          binding: "state",
          value: data.period,
          spec: { type: "chips", options: PERIODS.map((period) => ({ ...period })) },
        }}
      />
      <text text={`${data.from} — ${data.to}`} />
      {data.binding !== null && refreshSupported(data.period) && (
        <action-row label="刷新本期价格" action="holding-refresh-prices" />
      )}
      {data.trend.length === 0 ? (
        <text text="本期间没有报价。" />
      ) : data.trend.length === 1 ? (
        [
          <metric
            value={nativePrice(data.trend[0].price_scaled, currency)}
            caption={data.trend[0].day}
          />,
          <text text={sourceLabel(data.trend[0].source)} />,
        ]
      ) : safe ? (
        <sparkline
          label="单位价格"
          unit={currency}
          points={points}
          inspect={true}
          connect_observed={true}
          sparse={true}
        />
      ) : (
        <text text="价格超出图形精确范围，完整原始价格见下方。" />
      )}
      {data.prices.total > data.trend.length && (
        <text
          text={`本期共 ${data.prices.total} 个实际报价，图中抽样 ${data.trend.length} 点并保留首末日期；下方记录完整分页。`}
        />
      )}
      {data.trend.length > 1 && safe && <text text="沿真实报价日期绘制，不为缺失日期补价。" />}
    </section>
  );
}
type PageKind = "prices" | "trades";
function Pager({ page, kind }: { page: NaviExtension.Page<unknown>; kind: PageKind }): JSX.Element {
  const noun = kind === "prices" ? "个报价" : "笔交易";
  const label = kind === "prices" ? "报价" : "交易";
  return (
    <stack>
      <text
        text={
          page.total === 0
            ? `共 0 ${noun}`
            : `第 ${page.offset + 1}–${page.offset + page.items.length} / 共 ${page.total} ${noun}`
        }
      />
      {page.offset > 0 && (
        <action-button
          variant="ghost"
          label={`上一页${label}`}
          action={`holding-${kind}-prev`}
          payload={{ offset: Math.max(0, page.offset - page.limit) }}
        />
      )}
      {page.offset + page.items.length < page.total && (
        <action-button
          variant="ghost"
          label={`下一页${label}`}
          action={`holding-${kind}-next`}
          payload={{ offset: page.offset + page.limit }}
        />
      )}
    </stack>
  );
}
function PriceHistory({
  page,
  currency,
}: {
  page: NaviExtension.Page<Price>;
  currency: string;
}): JSX.Element {
  return (
    <section title="本期价格记录">
      {page.total === 0 ? (
        <text text="没有已保存的本期报价。" />
      ) : (
        <list
          items={page.items.map((point) => ({
            title: point.day,
            sub: sourceLabel(point.source),
            value: nativePrice(point.price_scaled, currency),
          }))}
        />
      )}
      <Pager page={page} kind="prices" />
    </section>
  );
}
function textParts(text: string): string[] {
  const chars = [...text];
  const parts: string[] = [];
  for (let i = 0; i < chars.length; i += 160) {
    parts.push(chars.slice(i, i + 160).join(""));
  }
  return parts;
}
function TradeRow({
  row,
  currency,
  index,
}: {
  row: Trade;
  currency: string;
  index: number;
}): JSX.Element {
  return (
    <stack>
      <action-row
        label={`${KINDS[row.kind]} · ${row.day} ${row.time}`}
        action={`holding-trade-${index}`}
        payload={{ id: row.id, day: row.day }}
      />
      <list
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
    </stack>
  );
}
export function HoldingPage({ data }: { data: Detail }): JSX.Element {
  return (
    <stack>
      <Valuation data={data} />
      <Facts data={data} />
      <MarketBinding data={data} />
      <PriceTrend data={data} />
      <PriceHistory page={data.prices} currency={data.holding.currency} />
      <holding-contributions />
      <section title="交易记录">
        <text text="全部历史交易，不受价格期间影响。" />
        {data.trades.total === 0 ? (
          <text text="尚无交易记录。" />
        ) : (
          data.trades.items.map((row, index) => (
            <TradeRow row={row} currency={data.holding.currency} index={index} />
          ))
        )}
        <Pager page={data.trades} kind="trades" />
      </section>
    </stack>
  );
}
export function HoldingDenied(): JSX.Element {
  return <text text="请在扩展权限中允许读取持仓详情与当前资产，才能查看此持仓。" />;
}
