import { formatMillionths } from "naviwealth-sdk/assets/money";
import { ActionButton, Caption, Card, Metric, Stack } from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import type { JSX } from "nsh";
import { Pager, sourceLabel, statusText } from "./common";

type History = NaviExtension.HistoricalRatesResult;

function dateRange(from: string, to: string): string {
  return from === to ? from : `${from} — ${to}`;
}

function ContextRate(props: {
  title: string;
  rate: NaviExtension.ValuationRate;
  description: string;
}): JSX.Element {
  return () => {
    const { title, rate, description } = props;
    return (
      <Card title={title}>
        <Metric value={formatMillionths(rate.rate_scaled)} caption={rate.day} />
        <Caption text={sourceLabel(rate.source)} />
        <Caption text={description} />
      </Card>
    );
  };
}

export function HistoricalRatesPage(props: { data: History }): JSX.Element {
  return () => {
    const { data } = props;
    const editDay = data.missing?.from ?? data.from;
    return (
      <Stack>
        <Card title={`${data.currency} → CNY`}>
          <Caption text={dateRange(data.from, data.to)} />
          {data.missing !== null && (
            <Caption text={`缺少汇率 · ${dateRange(data.missing.from, data.missing.to)}`} />
          )}
          <Caption text={`历史刷新：${statusText(data.status)}`} />
          <ActionButton
            label="手动补录汇率"
            action="edit-historical-rate"
            payload={{ day: editDay }}
          />
          {data.status?.state !== "loading" && (
            <ActionButton label="重试获取" action="retry-historical-rate" />
          )}
        </Card>
        {data.opening !== null && (
          <ContextRate
            title="期初汇率"
            rate={data.opening}
            description="区间开始前最近一次留存，作为期初汇率。"
          />
        )}
        <Card title="区间内实际汇率记录">
          {data.rates.total === 0 ? (
            <Caption
              text={
                data.opening === null
                  ? "区间内暂无可用汇率。"
                  : "区间内没有新汇率记录，沿用期初汇率。"
              }
            />
          ) : (
            data.rates.items.map((rate, index) => (
              <Stack>
                <Caption text={`${rate.day} · ${sourceLabel(rate.source)}`} />
                <Caption text={formatMillionths(rate.rate_scaled)} />
                <ActionButton
                  label={`编辑 ${rate.day} 汇率`}
                  action={`edit-historical-rate-${index}`}
                  payload={{ day: rate.day }}
                />
              </Stack>
            ))
          )}
          <Pager page={data.rates} prefix="historical-rates" noun="个汇率" label="汇率" />
        </Card>
        {data.next !== null && (
          <ContextRate
            title="下一条汇率记录"
            rate={data.next}
            description="区间结束后的第一条留存，仅作参考，不用于区间估值。"
          />
        )}
      </Stack>
    );
  };
}
