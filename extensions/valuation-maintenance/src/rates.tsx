import { chartMillionths, formatMillionths } from "naviwealth-sdk/assets/money";
import {
  ActionButton,
  Caption,
  Card,
  Choice,
  Facts,
  InteractiveTrend,
  Metric,
  Stack,
} from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import type { JSX } from "nsh";
import { computed } from "nsh";
import {
  Pager,
  PERIODS,
  type Period,
  type RateCurrency,
  refreshSupported,
  sourceLabel,
  statusText,
} from "./common";

type Result = NaviExtension.ValuationRatesResult;
type Pair = Result["current"][number];
function PairCard(props: { pair: Pair; selected: boolean }): JSX.Element {
  return (
    <Card title={`${props.pair.currency} → CNY`}>
      <Metric
        value={props.pair.rate === null ? "—" : formatMillionths(props.pair.rate.rate_scaled)}
        caption={props.pair.rate === null ? "暂无可用汇率" : `1 ${props.pair.currency} 兑人民币`}
      />
      <If when={props.pair.rate !== null}>
        <Caption text={props.pair.rate?.day} />
        <Caption text={sourceLabel(props.pair.rate?.source ?? null)} />
      </If>
      <Caption text={statusText(props.pair.status)} />
      <ActionButton
        label={`${props.selected ? "已选" : "查看"} ${props.pair.currency} 汇率`}
        action={props.pair.currency === "USD" ? "pair-usd" : "pair-hkd"}
      />
    </Card>
  );
}
function RateTrend(props: { data: Result; requested: Period; pending: boolean }): JSX.Element {
  const selected = computed(() =>
    props.data.current.find((pair) => pair.currency === props.data.currency),
  );
  const retry = () => {
    const active = selected()?.status ?? null;
    const retryStatus = active ?? props.data.history_status;
    return (
      active?.state !== "loading" &&
      (retryStatus?.state === "failed" ||
        retryStatus?.state === "empty" ||
        selected()?.rate === null)
    );
  };
  const points = computed(() =>
    props.data.trend.map((point) => ({
      day: point.day,
      value: chartMillionths(point.rate_scaled),
      amount: `${formatMillionths(point.rate_scaled)} CNY`,
    })),
  );
  const safe = computed(() => points().every((point) => point.value !== null));
  const status = () => {
    if (!safe()) {
      return "汇率超出图形精确范围，完整原始数值见下方。";
    }
    const trend = props.data.trend;
    if (trend.length === 0) {
      return "本期间没有已保存的汇率。";
    }
    if (trend.length === 1) {
      const rate = trend[0];
      return `${rate.day} · ${formatMillionths(rate.rate_scaled)} · ${sourceLabel(rate.source)}`;
    }
    return null;
  };
  return (
    <Card title={`1 ${props.data.currency} 兑人民币`}>
      <Choice controlKey="rate-period" label="期间" value={props.requested} options={PERIODS} />
      <Caption
        text={`${props.data.from} — ${props.data.to}${props.pending ? " · 上次结果" : ""}`}
      />
      <InteractiveTrend
        label={`${props.data.currency} → CNY`}
        points={safe() && points().length >= 2 ? points() : []}
        status={status()}
        selectionKey={`${props.data.currency}:${props.data.period}`}
        sparse={true}
        connect_observed={true}
      />
      <If when={props.data.rates.total > props.data.trend.length}>
        <Caption
          text={`本期共 ${props.data.rates.total} 个实际汇率，趋势数据保留 ${props.data.trend.length} 个代表日期（含首末）；下方记录完整分页。`}
        />
      </If>
      <If when={props.data.trend.length > 1 && safe()}>
        <Caption text="沿实际报价日期绘制，不填补缺失日期。" />
      </If>
      <Caption text={`历史刷新：${statusText(props.data.history_status)}`} />
      <ActionButton label="手动录入今日汇率" action="edit-today-rate" disabled={props.pending} />
      <If when={retry()}>
        <ActionButton label="重试获取" action="retry-rate" disabled={props.pending} />
      </If>
      <If
        when={refreshSupported(props.data.period) && props.data.history_status?.state !== "loading"}
      >
        <ActionButton label="刷新本期汇率" action="refresh-rates" disabled={props.pending} />
      </If>
    </Card>
  );
}
function RateHistory(props: { data: Result; pending: boolean }): JSX.Element {
  return (
    <Card title="本期汇率记录">
      {props.data.rates.total === 0 ? (
        <Caption text="本期尚无汇率记录。" />
      ) : (
        props.data.rates.items.map((rate, index) => (
          <Stack>
            <Caption text={`${rate.day} · ${props.data.currency} → CNY`} />
            <Caption text={formatMillionths(rate.rate_scaled)} />
            <Caption text={sourceLabel(rate.source)} />
            <ActionButton
              label={`编辑 ${rate.day} 汇率`}
              action={`edit-rate-${index}`}
              payload={{ day: rate.day }}
              disabled={props.pending}
            />
          </Stack>
        ))
      )}
      <Pager
        page={props.data.rates}
        prefix="rates"
        noun="个汇率"
        label="汇率"
        disabled={props.pending}
      />
    </Card>
  );
}
const AFFECTED: Record<"cash" | "debt" | "holding", string> = {
  cash: "资金账户",
  debt: "负债",
  holding: "持仓",
};
function Affected(props: { page: NonNullable<Result["affected"]>; pending: boolean }): JSX.Element {
  return (
    <Card title="未计入净资产">
      <Caption text="缺少汇率，以下实际资产或负债尚未折算。" />
      {props.page.total === 0 ? (
        <Caption text="无受影响项目。" />
      ) : (
        <Facts
          items={props.page.items.map((item) => ({ title: AFFECTED[item.kind], value: item.name }))}
        />
      )}
      <Pager
        page={props.page}
        prefix="affected"
        noun="个项目"
        label="项目"
        disabled={props.pending}
      />
    </Card>
  );
}
export function RatesPage(props: {
  data: Result;
  requested: Period;
  requestedCurrency: RateCurrency;
  pending: boolean;
}): JSX.Element {
  return (
    <Stack testID="native-valuation-rates">
      <PairCard
        pair={props.data.current[0]}
        selected={props.data.current[0].currency === props.requestedCurrency}
      />
      <PairCard
        pair={props.data.current[1]}
        selected={props.data.current[1].currency === props.requestedCurrency}
      />
      <RateTrend data={props.data} requested={props.requested} pending={props.pending} />
      <RateHistory data={props.data} pending={props.pending} />
      {() =>
        props.data.affected !== null ? (
          <Affected page={props.data.affected} pending={props.pending} />
        ) : null
      }
    </Stack>
  );
}
