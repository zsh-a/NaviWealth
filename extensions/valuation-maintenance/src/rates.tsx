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
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, Hairline } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, fontScale, View } from "nsh";
import {
  Pager,
  PERIODS,
  type Period,
  type RateCurrency,
  refreshSupported,
  sourceLabel,
  statusNotice,
} from "./common";

type Result = NaviExtension.ValuationRatesResult;
type Pair = Result["current"][number];

function PairSwitcher(props: { pairs: readonly Pair[]; selected: RateCurrency }): JSX.Element {
  const meta = (pair: Pair) => {
    const notice = statusNotice(pair.status);
    if (notice) {
      return notice;
    }
    if (pair.rate === null) {
      return "暂无汇率";
    }
    return `${pair.rate.day.slice(5)} · ${sourceLabel(pair.rate.source)}`;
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
      return "汇率超出图形精确范围，完整原始数值见下方。";
    }
    const trend = props.data.trend;
    if (trend.length === 0) {
      return "本期间暂无已保存的汇率。";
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
        label: "重试获取",
        action: "retry-rate",
        icon: "chart" as const,
        disabled: props.pending,
      };
    }
    if (canRefresh()) {
      return {
        label: "刷新本期汇率",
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
        <DesignText variant="headline">{`1 ${props.data.currency} 兑人民币`}</DesignText>
        <Caption
          text={`${props.data.from} — ${props.data.to}${props.pending ? " · 上次结果" : ""}`}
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
      <Choice controlKey="rate-period" label="期间" value={props.requested} options={PERIODS} />
      <If when={props.data.rates.total > props.data.trend.length}>
        <Caption
          text={`本期共 ${props.data.rates.total} 个汇率，图中抽样 ${props.data.trend.length} 点（含首末）。`}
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
          label: "手动录入今日汇率",
          action: "edit-today-rate",
          icon: "pencil",
          disabled: props.pending,
        }}
        secondary={secondaryAction()}
      />
      <If when={canRetry() && canRefresh()}>
        <ActionButton
          variant="ghost"
          label="刷新本期汇率"
          action="refresh-rates"
          disabled={props.pending}
        />
      </If>
    </Stack>
  );
}

function RateHistory(props: { data: Result; pending: boolean }): JSX.Element {
  return (
    <Section title="本期汇率记录">
      {props.data.rates.total === 0 ? (
        <Caption text="本期尚无汇率记录。" />
      ) : (
        <Stack gap={0}>
          {props.data.rates.items.map((rate, index) => (
            <Stack gap={0}>
              {index > 0 && <Hairline />}
              <ActionRow
                label={rate.day}
                subtitle={sourceLabel(rate.source)}
                value={formatMillionths(rate.rate_scaled)}
                action={`edit-rate-${index}`}
                payload={{ day: rate.day }}
                disabled={props.pending}
                accessibilityLabel={`编辑 ${rate.day} ${props.data.currency} 汇率 ${formatMillionths(rate.rate_scaled)}`}
              />
            </Stack>
          ))}
        </Stack>
      )}
      <Pager page={props.data.rates} prefix="rates" noun="个汇率" disabled={props.pending} />
    </Section>
  );
}

const AFFECTED: Record<"cash" | "debt" | "holding", string> = {
  cash: "资金账户",
  debt: "负债",
  holding: "持仓",
};

function Affected(props: { page: NonNullable<Result["affected"]>; pending: boolean }): JSX.Element {
  return () => {
    const { page } = props;
    if (page.total === 0) {
      return <Caption text="无受影响项目。" />;
    }
    return (
      <Section title="未计入净资产">
        <StatusBanner tone="caution" title="缺少汇率，以下资产或负债尚未折算。" />
        <Facts
          items={page.items.map((item) => ({ title: AFFECTED[item.kind], value: item.name }))}
        />
        <Pager page={page} prefix="affected" noun="个项目" disabled={props.pending} />
      </Section>
    );
  };
}

export function RatesPage(props: {
  data: Result;
  requested: Period;
  requestedCurrency: RateCurrency;
  pending: boolean;
}): JSX.Element {
  return (
    <Stack testID="native-valuation-rates" gap={20}>
      <PairSwitcher pairs={props.data.current} selected={props.requestedCurrency} />
      <RateTrend data={props.data} requested={props.requested} pending={props.pending} />
      <Hairline />
      <RateHistory data={props.data} pending={props.pending} />
      {() =>
        props.data.affected !== null ? (
          <>
            <Hairline />
            <Affected page={props.data.affected} pending={props.pending} />
          </>
        ) : null
      }
    </Stack>
  );
}
