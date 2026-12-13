import { chartMillionths, formatMillionths } from "naviwealth-sdk/assets/money";
import {
  ActionButton,
  ActionPair,
  ActionRow,
  Caption,
  Choice,
  Facts,
  InteractiveTrend,
  Section,
  SelectableTile,
  Stack,
  StatusBanner,
} from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import type { InfiniteQueryResource } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, ContinuousList, DesignText, Hairline } from "naviwealth-sdk/ui";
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
type Pair = Result["current"][number];

function PairSwitcher(props: { pairs: readonly Pair[]; selected: RateCurrency }): JSX.Element {
  const meta = (pair: Pair) => {
    const notice = statusNotice(pair.status);
    if (notice) {
      return notice;
    }
    if (pair.rate === null) {
      return tr("暂无汇率");
    }
    return `${civilDate(pair.rate.day)} · ${sourceLabel(pair.rate.source)}`;
  };
  return (
    <View style={{ flexDirection: fontScale() > 1.25 ? "column" : "row", gap: 10 }}>
      {props.pairs.map((pair) => (
        <SelectableTile
          title={`${pair.currency} → CNY`}
          value={pair.rate === null ? "—" : formatMillionths(pair.rate.rate_scaled)}
          meta={meta(pair)}
          selected={pair.currency === props.selected}
          action={pair.currency === "USD" ? "pair-usd" : "pair-hkd"}
        />
      ))}
    </View>
  );
}

function RateTrend(props: { data: Result; requested: Period; pending: boolean }): JSX.Element {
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
      return `${rate.day} · ${formatMillionths(rate.rate_scaled)} · ${sourceLabel(rate.source)}`;
    }
    return null;
  };
  const notice = () => statusNotice(props.data.history_status);
  const secondaryAction = () => {
    if (canRetry()) {
      return {
        label: tr("重试获取"),
        action: "retry-rate",
        icon: "chart" as const,
        disabled: props.pending,
      };
    }
    if (canRefresh()) {
      return {
        label: tr("刷新本期汇率"),
        action: "refresh-rates",
        icon: "chart" as const,
        disabled: props.pending,
      };
    }
    return null;
  };
  return (
    <Stack gap={10}>
      <View
        style={{
          flexDirection: "row",
          flexWrap: "wrap",
          justifyContent: "space-between",
          alignItems: "baseline",
          gap: 6,
        }}
      >
        <DesignText variant="headline">
          {tr("1 %{currency} 兑人民币", { currency: props.data.currency })}
        </DesignText>
        <Caption
          text={`${props.data.from} — ${props.data.to}${props.pending ? tr(" · 上次结果") : ""}`}
        />
      </View>
      <InteractiveTrend
        label={`${props.data.currency} → CNY`}
        points={safe() && points().length >= 2 ? points() : []}
        status={chartStatus()}
        selectionKey={`${props.data.currency}:${props.data.period}`}
        compact={true}
        sparse={true}
        connect_observed={true}
      />
      <Choice
        controlKey="rate-period"
        label={tr("期间")}
        value={props.requested}
        options={PERIODS}
      />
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
      <ActionPair
        primary={{
          label: tr("手动录入今日汇率"),
          action: "edit-today-rate",
          icon: "pencil",
          disabled: props.pending,
        }}
        secondary={secondaryAction()}
      />
      <If when={canRetry() && canRefresh()}>
        <ActionButton
          variant="ghost"
          label={tr("刷新本期汇率")}
          action="refresh-rates"
          disabled={props.pending}
        />
      </If>
    </Stack>
  );
}

function RateHistory(props: {
  resource: InfiniteQueryResource<Result, NaviExtension.ValuationRate>;
  currency: RateCurrency;
  pending: boolean;
}): JSX.Element {
  return (
    <Section title={tr("本期汇率记录")}>
      <If when={!props.pending} else={<Caption text={tr("正在切换汇率记录…")} />}>
        <If when={(props.resource.total() ?? 0) > 0}>
          <Caption text={tr("共 %{v} 个汇率", { v: props.resource.total() })} />
        </If>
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
                label={rate().day}
                subtitle={sourceLabel(rate().source)}
                value={formatMillionths(rate().rate_scaled)}
                action={`edit-rate-${index()}`}
                payload={{ day: rate().day }}
                accessibilityLabel={tr("编辑 %{day} %{currency} 汇率 %{v}", {
                  day: rate().day,
                  currency: props.currency,
                  v: formatMillionths(rate().rate_scaled),
                })}
              />
            </Stack>
          )}
        </ContinuousList>
      </If>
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
  total: number;
}): JSX.Element {
  return (
    <If
      when={props.total === 0}
      else={
        <Section title={tr("未计入净资产")}>
          <StatusBanner tone="caution" title={tr("缺少汇率，以下资产或负债尚未折算。")} />
          <Caption text={tr("共 %{total} 个项目", { total: props.total })} />
          <ContinuousList
            items={props.resource.items()}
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
      }
    >
      <Caption text={tr("无受影响项目。")} />
    </If>
  );
}

export function RatesPage(props: {
  data: Result;
  requested: Period;
  requestedCurrency: RateCurrency;
  pending: boolean;
  rates: InfiniteQueryResource<Result, NaviExtension.ValuationRate>;
  affected: InfiniteQueryResource<Result, AffectedItem>;
}): JSX.Element {
  const open = signal(false);
  return (
    <Stack testID="native-valuation-rates" gap={20}>
      <PairSwitcher pairs={props.data.current} selected={props.requestedCurrency} />
      <RateTrend data={props.data} requested={props.requested} pending={props.pending} />
      <Hairline />
      {() =>
        !props.pending && props.data.affected !== null ? (
          <>
            <Affected resource={props.affected} total={props.data.affected.total} />
            <Hairline />
          </>
        ) : null
      }
      <If when={props.data.rates.total > 0}>
        <Action
          id="rate-history"
          label={open() ? tr("收起汇率记录") : tr("本期汇率记录")}
          run={() => open.set(!open())}
        />
        <If when={open()}>
          <RateHistory
            resource={props.rates}
            currency={props.data.currency}
            pending={props.pending}
          />
        </If>
      </If>
    </Stack>
  );
}
