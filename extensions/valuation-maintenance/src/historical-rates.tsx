import { formatMillionths } from "../../sdk/format";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { NativeDetail, Pager, sourceLabel, statusText } from "./common";

type History = NaviExtension.HistoricalRatesResult;

function dateRange(from: string, to: string): string {
  return from === to ? from : `${from} — ${to}`;
}

function ContextRate({
  title,
  rate,
  description,
}: {
  title: string;
  rate: NaviExtension.ValuationRate;
  description: string;
}): JSX.Element {
  return (
    <card title={title}>
      <metric value={formatMillionths(rate.rate_scaled)} caption={rate.day} />
      <text text={sourceLabel(rate.source)} />
      <text text={description} />
    </card>
  );
}

export function HistoricalRatesPage({ data }: { data: History }): JSX.Element {
  const editDay = data.missing?.from ?? data.from;
  return (
    <stack>
      <card title={`${data.currency} → CNY`}>
        <text text={dateRange(data.from, data.to)} />
        {data.missing !== null && (
          <text text={`缺少汇率 · ${dateRange(data.missing.from, data.missing.to)}`} />
        )}
        <text text={`历史刷新：${statusText(data.status)}`} />
        <button label="手动补录汇率" action="edit-historical-rate" payload={{ day: editDay }} />
        {data.status?.state !== "loading" && (
          <button label="重试获取" action="retry-historical-rate" />
        )}
      </card>
      {data.opening !== null && (
        <ContextRate
          title="期初汇率"
          rate={data.opening}
          description="区间开始前最近一次留存，作为期初汇率。"
        />
      )}
      <card title="区间内实际汇率记录">
        {data.rates.total === 0 ? (
          <text
            text={
              data.opening === null
                ? "区间内暂无可用汇率。"
                : "区间内没有新汇率记录，沿用期初汇率。"
            }
          />
        ) : (
          data.rates.items.map((rate, index) => (
            <stack>
              <text text={`${rate.day} · ${sourceLabel(rate.source)}`} />
              <text text={formatMillionths(rate.rate_scaled)} />
              <button
                label={`编辑 ${rate.day} 汇率`}
                action={`edit-historical-rate-${index}`}
                payload={{ day: rate.day }}
              />
            </stack>
          ))
        )}
        <Pager page={data.rates} prefix="historical-rates" noun="个汇率" label="汇率" />
      </card>
      {data.next !== null && (
        <ContextRate
          title="下一条汇率记录"
          rate={data.next}
          description="区间结束后的第一条留存，仅作参考，不用于区间估值。"
        />
      )}
      <NativeDetail label="打开原生历史汇率" />
    </stack>
  );
}
