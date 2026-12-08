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
import { Pager, PERIODS, refreshSupported, Sections, sourceLabel, statusText } from "./common";

type Result = NaviExtension.ValuationRatesResult;
type Pair = Result["current"][number];
function PairCard(props: { pair: Pair; selected: boolean }): JSX.Element {
  return () => {
    const { pair, selected } = props;
    return (
      <Card title={`${pair.currency} → CNY`}>
        <Metric
          value={pair.rate === null ? "—" : formatMillionths(pair.rate.rate_scaled)}
          caption={pair.rate === null ? "暂无可用汇率" : `1 ${pair.currency} 兑人民币`}
        />
        {pair.rate !== null && [
          <Caption text={pair.rate.day} />,
          <Caption text={sourceLabel(pair.rate.source)} />,
        ]}
        <Caption text={statusText(pair.status)} />
        <ActionButton
          label={`${selected ? "已选" : "查看"} ${pair.currency} 汇率`}
          action={pair.currency === "USD" ? "pair-usd" : "pair-hkd"}
        />
      </Card>
    );
  };
}
function RateTrend(props: { data: Result }): JSX.Element {
  return () => {
    const { data } = props;
    const { currency, period, trend } = data;
    const selected = data.current.find((pair) => pair.currency === currency);
    const active = selected?.status ?? null;
    const history = data.history_status;
    const retryStatus = active ?? history;
    const retry =
      active?.state !== "loading" &&
      (retryStatus?.state === "failed" ||
        retryStatus?.state === "empty" ||
        selected?.rate === null);
    const points = trend.map((point) => ({
      day: point.day,
      value: chartMillionths(point.rate_scaled),
      amount: `${formatMillionths(point.rate_scaled)} CNY`,
    }));
    const safe = points.every((point) => point.value !== null);
    return (
      <Card title={`1 ${currency} 兑人民币`}>
        <Choice
          controlKey="rate-period"
          label="期间"
          value={period}
          options={PERIODS.map((item) => ({ ...item }))}
        />
        <Caption text={`${data.from} — ${data.to}`} />
        {trend.length === 0 ? (
          <Caption text="本期间没有已保存的汇率。" />
        ) : trend.length === 1 ? (
          [
            <Metric value={formatMillionths(trend[0].rate_scaled)} caption={trend[0].day} />,
            <Caption text={sourceLabel(trend[0].source)} />,
          ]
        ) : safe ? (
          <InteractiveTrend
            label={`${currency} → CNY`}
            points={points}
            selectionKey={`${currency}:${period}`}
            sparse={true}
            connect_observed={true}
          />
        ) : (
          <Caption text="汇率超出图形精确范围，完整原始数值见下方。" />
        )}
        {data.rates.total > trend.length && (
          <Caption
            text={`本期共 ${data.rates.total} 个实际汇率，趋势数据保留 ${trend.length} 个代表日期（含首末）；下方记录完整分页。`}
          />
        )}
        {trend.length > 1 && safe && <Caption text="沿实际报价日期绘制，不填补缺失日期。" />}
        <Caption text={`历史刷新：${statusText(history)}`} />
        <ActionButton label="手动录入今日汇率" action="edit-today-rate" />
        {retry && <ActionButton label="重试获取" action="retry-rate" />}
        {refreshSupported(period) && history?.state !== "loading" && (
          <ActionButton label="刷新本期汇率" action="refresh-rates" />
        )}
      </Card>
    );
  };
}
function RateHistory(props: { data: Result }): JSX.Element {
  return () => {
    const { data } = props;
    return (
      <Card title="本期汇率记录">
        {data.rates.total === 0 ? (
          <Caption text="本期尚无汇率记录。" />
        ) : (
          data.rates.items.map((rate, index) => (
            <Stack>
              <Caption text={`${rate.day} · ${data.currency} → CNY`} />
              <Caption text={formatMillionths(rate.rate_scaled)} />
              <Caption text={sourceLabel(rate.source)} />
              <ActionButton
                label={`编辑 ${rate.day} 汇率`}
                action={`edit-rate-${index}`}
                payload={{ day: rate.day }}
              />
            </Stack>
          ))
        )}
        <Pager page={data.rates} prefix="rates" noun="个汇率" label="汇率" />
      </Card>
    );
  };
}
const AFFECTED: Record<"cash" | "debt" | "holding", string> = {
  cash: "资金账户",
  debt: "负债",
  holding: "持仓",
};
function Affected(props: { page: NonNullable<Result["affected"]> }): JSX.Element {
  return () => {
    const { page } = props;
    return (
      <Card title="未计入净资产">
        <Caption text="缺少汇率，以下实际资产或负债尚未折算。" />
        {page.total === 0 ? (
          <Caption text="无受影响项目。" />
        ) : (
          <Facts
            items={page.items.map((item) => ({ title: AFFECTED[item.kind], value: item.name }))}
          />
        )}
        <Pager page={page} prefix="affected" noun="个项目" label="项目" />
      </Card>
    );
  };
}
export function RatesPage(props: { data: Result }): JSX.Element {
  return () => {
    const { data } = props;
    return (
      <Stack>
        <Sections security={null} section="rates" />
        {data.current.map((pair) => (
          <PairCard pair={pair} selected={pair.currency === data.currency} />
        ))}
        <RateTrend data={data} />
        <RateHistory data={data} />
        {data.affected !== null && <Affected page={data.affected} />}
      </Stack>
    );
  };
}
