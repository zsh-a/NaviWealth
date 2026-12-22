import {
  nativePrice,
  percentTenths,
  scaledUnits,
  signedNativeAmount,
} from "naviwealth-sdk/assets/format";
import { displayAmount, formatNativeAmount } from "naviwealth-sdk/assets/money";
import { type AssetPageProps, actionOwner, useCommand } from "naviwealth-sdk/assets/page-tools";
import {
  ActionRow,
  Caption,
  Contributions,
  assetDate as dated,
  formatObservedTime,
  formatValuationSource,
  KeyValueGrid,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import { useInfiniteQuery, useQuery } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, FocusBand, Hairline, IconMenu, QueryContent } from "naviwealth-sdk/ui";
import type { JSX, ViewRef } from "nsh";
import { computed, signal, View } from "nsh";
import type { AssetPages } from "./continuous";
import { TransactionsHeading } from "./detail";
import { tr } from "./i18n";
import { PriceSources } from "./price-sources";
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
};
const MARKETS: Partial<Record<string, string>> = {
  cn_a: tr("A 股"),
  hk_stock: tr("港股"),
  us_stock: tr("美股"),
};

/** What the owner holds, or what a closed position left behind. */
function Position(props: { data: Detail }): JSX.Element {
  const items = () => {
    const { data } = props;
    const { holding } = data;
    const { currency, unrealized_minor: gain, unrealized_tenths: tenths } = holding;
    const signed = (label: string, minor: string, share?: string | null) => ({
      label,
      value: `${displayAmount(minor, currency, true)}${share ? ` · ${percentTenths(share)}` : ""}`,
      tone:
        BigInt(minor) > 0n
          ? ("gain" as const)
          : BigInt(minor) < 0n
            ? ("loss" as const)
            : ("muted" as const),
    });
    const income =
      BigInt(data.dividends_minor) === 0n
        ? []
        : [{ label: tr("累计分红"), value: formatNativeAmount(data.dividends_minor, currency) }];
    if (BigInt(holding.quantity_scaled) <= 0n) {
      return [
        signed(tr("累计实现收益"), data.realized_total_minor),
        ...(data.closed_at
          ? [{ label: tr("清仓时间"), value: formatObservedTime(data.closed_at) }]
          : []),
        ...income,
      ];
    }
    return [
      {
        label: holding.basis === "cost" ? tr("成本估值") : tr("当前市值"),
        value: formatNativeAmount(holding.value_minor, currency),
      },
      ...(gain === null ? [] : [signed(tr("未实现盈亏"), gain, tenths)]),
      { label: tr("数量"), value: scaledUnits(holding.quantity_scaled, true) },
      {
        label: tr("单位成本"),
        value:
          data.average_price_scaled === null
            ? "—"
            : nativePrice(data.average_price_scaled, currency),
        // The same color as the cost line in the chart.
        tone: data.overlay.some((point) => point[0]) ? ("caution" as const) : undefined,
      },
      ...(BigInt(data.realized_minor) === 0n
        ? []
        : [signed(tr("已实现盈亏"), data.realized_minor)]),
      ...income,
    ];
  };
  return (
    <FocusBand testID="asset-holding-value">
      <KeyValueGrid items={items()} />
    </FocusBand>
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
    return (
      <ActionRow
        label={KINDS[row.kind]}
        id={`holding-trade-${index}`}
        run={() => props.run({ type: "open-trade", id: row.id, day: row.day })}
        subtitle={`${dated(row.day)} ${row.time.slice(0, 5)}${row.kind === "dividend" ? "" : tr(" · %{v} 份", { v: scaledUnits(row.quantity_scaled, true) })}`}
        value={
          row.kind === "opening"
            ? formatNativeAmount(row.settlement_minor, currency)
            : signedNativeAmount(row.settlement_minor, currency)
        }
      />
    );
  };
}

function HoldingPage(props: {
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
  const sources = signal(false);
  let sourceView: ViewRef | undefined;
  const caption = () => {
    const { binding, currency } = holding();
    return [binding?.symbol, binding && (MARKETS[binding.market] ?? binding.market), currency]
      .filter(Boolean)
      .join(" · ");
  };
  const marks = computed(() =>
    data().overlay.flatMap(([, trade], i) =>
      trade ? [{ id: trade[0], kind: trade[1], day: data().trend[i].day }] : [],
    ),
  );
  const costs = computed(
    () =>
      new Map(
        data().overlay.flatMap(([cost], i) =>
          cost ? [[data().trend[i].day, cost] as [string, string]] : [],
        ),
      ),
  );
  /** Trades of the day being looked at, one press from their receipt. */
  const inspectedTrades = computed(() => {
    const p = props.cursor.inspected();
    if (!p) {
      return [];
    }
    const from = p.bucket?.first ?? p.day;
    return marks().filter((mark) => mark.day >= from && mark.day <= p.day);
  });
  const quote = () => {
    const p = props.cursor.inspected();
    if (p) {
      return `${formatValuationSource(p.source)} · ${dated(p.day)}`;
    }
    const { quote_day: day, quote_source: source } = holding();
    if (day === null) {
      return tr("尚无报价");
    }
    const obs = data().quote_observation;
    return [
      formatValuationSource(source),
      obs?.previous_close ? tr("前收盘价") : "",
      dated(day),
      obs?.earlier ? tr("较早报价") : "",
    ]
      .filter(Boolean)
      .join(" · ");
  };
  const refresh = () => props.series.display()?.refresh;
  const menu = () => [
    {
      icon: "chart" as const,
      label: tr("更新价格"),
      id: "holding-update-price",
      run: () =>
        props.run({ type: "update-price", day: props.cursor.inspected()?.day ?? data().day }),
    },
    {
      icon: "info" as const,
      label: tr("价格来源"),
      id: "holding-price-sources",
      run: () => {
        sources.set(true);
        sourceView?.reveal({ vertical: "center" });
      },
    },
    {
      icon: "pencil" as const,
      label: tr("投资笔记"),
      id: "investment-journal",
      run: () => props.run({ type: "journal" }),
    },
    {
      icon: "settings" as const,
      label: tr("编辑标的"),
      id: "holding-edit",
      run: () => props.run({ type: "edit-holding" }),
    },
    ...(holding().binding
      ? [
          {
            icon: "clock" as const,
            label: tr("补全历史行情"),
            id: "price-refresh",
            disabled: refresh()?.state === "loading",
            run: () => props.run({ type: "refresh-prices", period: props.focus().period }),
          },
        ]
      : []),
  ];
  return (
    <Stack testID="native-assets-holding" gap={20}>
      <PriceView
        holding={holding()}
        today={data().day}
        series={props.series}
        focus={props.focus}
        cursor={props.cursor}
        marks={marks()}
        costs={costs()}
        remember={(mode) => props.run({ type: "chart-mode", mode })}
      >
        <View
          style={{
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 8,
            marginTop: -8,
          }}
        >
          <View style={{ flex: 1, minWidth: 0 }}>
            <Caption text={caption()} />
          </View>
          <View style={{ marginRight: -12 }}>
            <IconMenu icon="more" id="holding-more" label={tr("更多操作")} items={menu()} />
          </View>
        </View>
      </PriceView>
      <If when={inspectedTrades().length > 0}>
        <Stack gap={0}>
          {inspectedTrades().map((trade, index) => (
            <ActionRow
              label={KINDS[trade.kind]}
              subtitle={dated(trade.day)}
              id={`marker-${index}`}
              run={() => props.run({ type: "open-trade", id: trade.id, day: trade.day })}
            />
          ))}
        </Stack>
      </If>
      <If when={data().trades.total > 0}>
        <Position data={data()} />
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
          <TransactionsHeading count={data().trades.total} />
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
      <View
        ref={(node) => {
          sourceView = node;
        }}
      >
        <PriceSources
          scope={props.scope}
          active={props.active}
          security={holding().id}
          instrument={props.series.display()?.instrument}
          point={props.cursor.point()}
          summary={[
            quote(),
            refresh()?.state === "loading"
              ? tr("正在刷新…")
              : refresh()?.state === "failed"
                ? tr("刷新失败")
                : "",
          ]
            .filter(Boolean)
            .join(" · ")}
          open={sources}
        />
      </View>
    </Stack>
  );
}

export function HoldingScreen(props: AssetPageProps & { id: string }): JSX.Element {
  const native = useCommand(EXT, props);
  const active = () => props.active !== false;
  const focus = signal<PriceWindow>({ period: "month", cursor: null, span: 0 });
  const series = useQuery<NaviExtension.ValuationSeriesResult>(
    EXT,
    () => props.scope,
    () => ({ type: "valuation-series", security: props.id, ...focus() }),
    active,
    () => props.id,
  );
  // Candles always reach across every saved day; so do their trade marks.
  const period = () =>
    (series.display()?.mode ?? "line") === "line" ? focus().period : ("all" as const);
  const trades = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => ({
      type: "holding-detail",
      id: props.id,
      period: period(),
      trades: page,
      prices: { offset: 0, limit: 1 },
    }),
    active,
    TRADE_PAGE_SIZE,
    (data: Detail) => data.trades,
    () => "holding",
  );
  const cursor = usePriceCursor(series, focus);
  return actionOwner(props, native, () => (
    <QueryContent
      query={trades}
      render={(data) => (
        <HoldingPage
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
