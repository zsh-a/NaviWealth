import { DetailPage } from "naviwealth-sdk/assets/detail";
import { chartMillionths, formatMillionths, priceChange } from "naviwealth-sdk/assets/money";
import {
  ActionRow,
  assetDate,
  Caption,
  Facts,
  HistoryDisclosure,
  InteractiveTrend,
  Section,
  SelectableTile,
  Stack,
  StatusBanner,
} from "naviwealth-sdk/assets/ui";
import type { InfiniteQueryResource } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, Hairline, useSwitchHint } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, fontScale, signal, View } from "nsh";
import {
  type AffectedItem,
  PERIODS,
  type Period,
  type RateCurrency,
  refreshSupported,
  sourceLabel,
  statusNotice,
} from "./common";
import { tr } from "./i18n";

type Result = NaviExtension.ValuationRatesResult;
type Rates = InfiniteQueryResource<Result, NaviExtension.ValuationRate>;
type Pair = Result["current"][number];

function PairSwitcher(props: {
  choose: (currency: RateCurrency) => void;
  pairs: readonly Pair[];
  selected: RateCurrency;
}): JSX.Element {
  const meta = (pair: Pair) => {
    const notice = statusNotice(pair.status);
    if (notice) {
      return notice;
    }
    if (pair.rate === null) {
      return tr("暂无汇率");
    }
    return `${assetDate(pair.rate.day)} · ${sourceLabel(pair.rate.source)}`;
  };
  return (
    <View style={{ flexDirection: fontScale() > 1.25 ? "column" : "row", gap: 10 }}>
      {props.pairs.map((pair) => (
        <SelectableTile
          title={`${pair.currency} → CNY`}
          value={pair.rate === null ? "—" : formatMillionths(pair.rate.rate_scaled)}
          meta={meta(pair)}
          selected={pair.currency === props.selected}
          run={() => props.choose(pair.currency)}
          id={pair.currency === "USD" ? "pair-usd" : "pair-hkd"}
        />
      ))}
    </View>
  );
}

function RateHistory(props: { resource: Rates; currency: RateCurrency }): JSX.Element {
  return (
    <Section>
      <ContinuousList
        items={props.resource.items()}
        keyExtractor={(rate) => rate.day}
        resource={props.resource}
        testID="rates"
        empty={<Caption text={tr("本期尚无汇率记录。")} />}
        moreLabel={tr("加载更多汇率")}
      >
        {(rate, index) => (
          <Stack gap={0}>
            <If when={index() > 0}>
              <Hairline />
            </If>
            <ActionRow
              disabled={props.resource.previous()}
              label={assetDate(rate().day)}
              subtitle={sourceLabel(rate().source)}
              value={formatMillionths(rate().rate_scaled)}
              id={`edit-rate-${index()}`}
              run={{
                type: "valuation-action",
                target: { type: "edit-rate", currency: props.currency, day: rate().day },
              }}
              accessibilityLabel={tr("编辑 %{day} %{currency} 汇率 %{v}", {
                day: rate().day,
                currency: props.currency,
                v: formatMillionths(rate().rate_scaled),
              })}
            />
          </Stack>
        )}
      </ContinuousList>
    </Section>
  );
}

const AFFECTED: Record<"cash" | "debt" | "holding", string> = {
  cash: tr("资金账户"),
  debt: tr("负债"),
  holding: tr("持仓"),
};

function Affected(props: {
  resource: InfiniteQueryResource<Result, AffectedItem>;
  page: NaviExtension.Page<AffectedItem>;
}): JSX.Element {
  return (
    <Section title={tr("未计入净资产")}>
      <StatusBanner tone="caution" title={tr("缺少汇率，以下资产或负债尚未折算。")} />
      <Caption text={tr("共 %{total} 个项目", { total: props.page.total })} />
      <ContinuousList
        items={props.resource.total() === undefined ? props.page.items : props.resource.items()}
        keyExtractor={(item, index) => JSON.stringify([item.kind, item.name, index])}
        resource={props.resource}
        autoLoad={false}
        testID="affected"
        moreLabel={tr("加载更多项目")}
      >
        {(item, index) => (
          <Stack gap={0}>
            <If when={index() > 0}>
              <Hairline />
            </If>
            <Facts items={[{ title: AFFECTED[item().kind], value: item().name }]} />
          </Stack>
        )}
      </ContinuousList>
    </Section>
  );
}

export function RatesPage(props: {
  choose: (currency: RateCurrency) => void;
  requestedCurrency: RateCurrency;
  affected: InfiniteQueryResource<Result, AffectedItem>;
  changePeriod: (period: Period) => void;
  data: Result;
  requested: Period;
  rates: Rates;
}): JSX.Element {
  const hint = useSwitchHint(props.rates);
  const selected = computed(() =>
    props.data.current.find((pair) => pair.currency === props.data.currency),
  );
  const canRetry = () => {
    const active = selected()?.status ?? null;
    const retryStatus = active ?? props.data.history_status;
    return (
      active?.state !== "loading" &&
      (retryStatus?.state === "failed" ||
        retryStatus?.state === "empty" ||
        selected()?.rate === null)
    );
  };
  const canRefresh = () =>
    refreshSupported(props.data.period) && props.data.history_status?.state !== "loading";
  const points = computed(() =>
    props.data.trend.map((point) => ({
      day: point.day,
      value: chartMillionths(point.rate_scaled),
      exact: point.rate_scaled,
      amount: `${formatMillionths(point.rate_scaled)} CNY`,
    })),
  );
  const safe = computed(() => points().every((point) => point.value !== null));
  const chartStatus = () => {
    if (!safe()) {
      return tr("汇率超出图形精确范围，完整原始数值见下方。");
    }
    const trend = props.data.trend;
    if (trend.length === 0) {
      return tr("本期间暂无已保存的汇率。");
    }
    if (trend.length === 1) {
      const rate = trend[0];
      return `${assetDate(rate.day)} · ${formatMillionths(rate.rate_scaled)} · ${sourceLabel(rate.source)}`;
    }
    return null;
  };
  const notice = () => statusNotice(props.data.history_status);
  const retry = () => ({
    label: tr("重试获取"),
    id: "retry-rate",
    run: {
      type: "valuation-action" as const,
      target: { type: "retry-rate" as const, currency: props.data.currency },
    },
    icon: "chart" as const,
    disabled: props.rates.previous(),
  });
  const facts = () => {
    const trend = props.data.trend;
    const first = trend[0];
    const last = trend.at(-1);
    if (!first || !last || first === last) {
      return [];
    }
    const move = priceChange(first.rate_scaled, last.rate_scaled);
    return [
      {
        label: tr("期初 · %{day}", { day: assetDate(first.day) }),
        value: formatMillionths(first.rate_scaled),
      },
      { label: tr("期间变动"), value: `${move.amount} · ${move.percent}`, tone: move.tone },
    ];
  };
  const refresh = () => ({
    label: tr("刷新本期汇率"),
    id: "refresh-rates",
    run: {
      type: "valuation-action" as const,
      target: {
        type: "refresh-rates" as const,
        currency: props.data.currency,
        period: props.data.period,
      },
    },
    icon: "clock" as const,
    disabled: props.rates.previous(),
  });
  const open = signal(false);
  return (
    <DetailPage
      testID="native-valuation-rates"
      summary={
        <PairSwitcher
          choose={props.choose}
          pairs={props.data.current}
          selected={props.requestedCurrency}
        />
      }
      chart={
        <If when={points().length > 0} else={<Caption text={chartStatus() ?? ""} />}>
          <InteractiveTrend
            formatDifference={(v) => `${BigInt(v) > 0n ? "+" : ""}${formatMillionths(v)} CNY`}
            label={`${props.data.currency} → CNY`}
            points={safe() && points().length >= 2 ? points() : []}
            status={chartStatus()}
            selectionKey={`${props.data.currency}:${props.data.period}`}
            compact={true}
            sparse={true}
            connect_observed={true}
          />
        </If>
      }
      range={{
        controlKey: "rate-period",
        label: tr("期间"),
        value: props.requested,
        options: PERIODS,
        onChange: props.changePeriod,
      }}
      notes={
        <>
          {hint() === "updating" && <Caption text={tr("正在切换汇率记录…")} />}
          <If when={props.data.rates.total > props.data.trend.length}>
            <Caption
              text={tr("本期共 %{total} 个汇率，图中抽样 %{length} 点（含首末）。", {
                total: props.data.rates.total,
                length: props.data.trend.length,
              })}
            />
          </If>
          <If when={notice() !== null}>
            <StatusBanner
              title={notice() ?? ""}
              tone={props.data.history_status?.state === "failed" ? "caution" : "muted"}
            />
          </If>
        </>
      }
      facts={facts()}
      primary={{
        label: tr("录入今日汇率"),
        id: "edit-today-rate",
        run: {
          type: "valuation-action",
          target: { type: "edit-rate", currency: props.data.currency, day: props.data.day },
        },
        icon: "pencil",
        disabled: props.rates.previous(),
      }}
      secondary={canRetry() ? retry() : canRefresh() ? refresh() : null}
      menu={
        canRetry() && canRefresh()
          ? { label: tr("更多操作"), id: "rate-more", items: [refresh()] }
          : null
      }
    >
      {() =>
        props.data.affected !== null && props.data.affected.total > 0 ? (
          <>
            <Affected resource={props.affected} page={props.data.affected} />
            <Hairline />
          </>
        ) : null
      }
      <If when={props.data.rates.total > 0}>
        <HistoryDisclosure
          id="rate-history"
          title={tr("本期汇率明细")}
          value={String(props.data.rates.total)}
          expanded={open()}
          toggle={() => open.set(!open())}
        >
          <RateHistory resource={props.rates} currency={props.data.currency} />
        </HistoryDisclosure>
      </If>
    </DetailPage>
  );
}
