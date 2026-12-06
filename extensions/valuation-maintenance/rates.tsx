import { chartMillionths, formatMillionths } from "../sdk/format";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../sdk/ui";
import { NativeDetail, Pager, PERIODS, refreshSupported, Sections, sourceLabel } from "./common";

type Result = NaviExtension.ValuationRatesResult;
type Pair = Result["current"][number];
type Status = NaviExtension.ValuationRateStatus | null;
function statusText(status: Status): string {
  if (status === null) {
    return "暂无刷新状态。";
  }
  switch (status.state) {
    case "loading":
      return "正在加载…";
    case "ready":
      return "记录已就绪。";
    case "empty":
      return "未返回可用记录。";
    case "failed":
      return status.failed_at === null ? "加载失败。" : `加载失败 · ${status.failed_at}`;
  }
}
function PairCard({ pair, selected }: { pair: Pair; selected: boolean }): JSX.Element {
  return (
    <card title={`${pair.currency} → CNY`}>
      <metric
        value={pair.rate === null ? "—" : formatMillionths(pair.rate.rate_scaled)}
        caption={pair.rate === null ? "暂无可用汇率" : `1 ${pair.currency} 兑人民币`}
      />
      {pair.rate !== null && [
        <text text={pair.rate.day} />,
        <text text={sourceLabel(pair.rate.source)} />,
      ]}
      <text text={statusText(pair.status)} />
      <button
        label={`${selected ? "已选" : "查看"} ${pair.currency} 汇率`}
        action={pair.currency === "USD" ? "pair-usd" : "pair-hkd"}
      />
    </card>
  );
}
function RateTrend({ data }: { data: Result }): JSX.Element {
  const { currency, period, trend } = data;
  const selected = data.current.find((pair) => pair.currency === currency);
  const active = selected?.status ?? null;
  const history = data.history_status;
  const retryStatus = active ?? history;
  const retry =
    active?.state !== "loading" &&
    (retryStatus?.state === "failed" || retryStatus?.state === "empty" || selected?.rate === null);
  const points = trend.map((point) => ({
    day: point.day,
    value: chartMillionths(point.rate_scaled),
  }));
  const safe = points.every((point) => point.value !== null);
  return (
    <card title={`1 ${currency} 兑人民币`}>
      <control
        control={{
          key: "rate-period",
          label: "期间",
          binding: "state",
          value: period,
          spec: { type: "chips", options: PERIODS.map((item) => ({ ...item })) },
        }}
      />
      <text text={`${data.from} — ${data.to}`} />
      {trend.length === 0 ? (
        <text text="本期间没有已保存的汇率。" />
      ) : trend.length === 1 ? (
        [
          <metric value={formatMillionths(trend[0].rate_scaled)} caption={trend[0].day} />,
          <text text={sourceLabel(trend[0].source)} />,
        ]
      ) : safe ? (
        <sparkline
          label={`${currency} → CNY`}
          unit="CNY"
          points={points}
          sparse={true}
          connect_observed={true}
          inspect={true}
        />
      ) : (
        <text text="汇率超出图形精确范围，完整原始数值见下方。" />
      )}
      {data.rates.total > trend.length && (
        <text
          text={`本期共 ${data.rates.total} 个实际汇率，趋势数据保留 ${trend.length} 个代表日期（含首末）；下方记录完整分页。`}
        />
      )}
      {trend.length > 1 && safe && <text text="沿实际报价日期绘制，不填补缺失日期。" />}
      <text text={`历史刷新：${statusText(history)}`} />
      <button label="手动录入今日汇率" action="edit-today-rate" />
      {retry && <button label="重试获取" action="retry-rate" />}
      {refreshSupported(period) && history?.state !== "loading" && (
        <button label="刷新本期汇率" action="refresh-rates" />
      )}
    </card>
  );
}
function RateHistory({ data }: { data: Result }): JSX.Element {
  return (
    <card title="本期汇率记录">
      {data.rates.total === 0 ? (
        <text text="本期尚无汇率记录。" />
      ) : (
        data.rates.items.map((rate, index) => (
          <stack>
            <text text={`${rate.day} · ${data.currency} → CNY`} />
            <text text={formatMillionths(rate.rate_scaled)} />
            <text text={sourceLabel(rate.source)} />
            <button
              label={`编辑 ${rate.day} 汇率`}
              action={`edit-rate-${index}`}
              payload={{ day: rate.day }}
            />
          </stack>
        ))
      )}
      <Pager page={data.rates} prefix="rates" noun="个汇率" label="汇率" />
    </card>
  );
}
const AFFECTED: Record<"cash" | "debt" | "holding", string> = {
  cash: "资金账户",
  debt: "负债",
  holding: "持仓",
};
function Affected({ page }: { page: NonNullable<Result["affected"]> }): JSX.Element {
  return (
    <card title="未计入净资产">
      <text text="缺少汇率，以下实际资产或负债尚未折算。" />
      {page.total === 0 ? (
        <text text="无受影响项目。" />
      ) : (
        <list
          items={page.items.map((item) => ({ title: AFFECTED[item.kind], value: item.name }))}
        />
      )}
      <Pager page={page} prefix="affected" noun="个项目" label="项目" />
    </card>
  );
}
export function RatesPage({ data }: { data: Result }): JSX.Element {
  return (
    <stack>
      <Sections security={null} section="rates" />
      {data.current.map((pair) => (
        <PairCard pair={pair} selected={pair.currency === data.currency} />
      ))}
      <RateTrend data={data} />
      <RateHistory data={data} />
      {data.affected !== null && <Affected page={data.affected} />}
      <NativeDetail />
    </stack>
  );
}
