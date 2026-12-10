import { formatMillionths } from "naviwealth-sdk/assets/money";
import {
  ActionPair,
  ActionRow,
  Caption,
  Metric,
  Section,
  Stack,
  StatusBanner,
} from "naviwealth-sdk/assets/ui";
import type { InfiniteQueryResource } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, DesignText, Hairline } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { sourceLabel, statusNotice } from "./common";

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
      <Section title={title}>
        <Metric
          value={formatMillionths(rate.rate_scaled)}
          caption={`${rate.day} · ${sourceLabel(rate.source)}`}
        />
        <Caption text={description} />
      </Section>
    );
  };
}

export function HistoricalRatesPage(props: {
  data: History;
  resource: InfiniteQueryResource<History, NaviExtension.ValuationRate>;
}): JSX.Element {
  const notice = () => statusNotice(props.data.status);
  return (
    <Stack gap={20}>
      <Stack gap={10}>
        <DesignText variant="headline">{`${props.data.currency} → CNY`}</DesignText>
        <Caption text={dateRange(props.data.from, props.data.to)} />
        {() =>
          props.data.missing !== null ? (
            <StatusBanner
              tone="caution"
              title={`缺少汇率 · ${dateRange(props.data.missing.from, props.data.missing.to)}`}
              detail="补录后将重新计入该区间净资产估值。"
            />
          ) : null
        }
        <If when={notice() !== null}>
          <StatusBanner
            title={notice() ?? ""}
            tone={props.data.status?.state === "failed" ? "caution" : "muted"}
          />
        </If>
        <ActionPair
          primary={{
            label: "手动补录汇率",
            action: "edit-historical-rate",
            icon: "pencil",
            payload: { day: props.data.missing?.from ?? props.data.from },
          }}
          secondary={
            props.data.status?.state !== "loading"
              ? {
                  label: "重试获取",
                  action: "retry-historical-rate",
                  icon: "chart",
                }
              : null
          }
        />
      </Stack>
      {() =>
        props.data.opening !== null ? (
          <>
            <Hairline />
            <ContextRate
              title="期初汇率"
              rate={props.data.opening}
              description="区间开始前最近一次留存，作为期初折算基准。"
            />
          </>
        ) : null
      }
      <Hairline />
      <Section title="区间内实际汇率记录">
        <If when={props.data.rates.total > 0}>
          <Caption text={`共 ${props.data.rates.total} 个汇率`} />
        </If>
        <ContinuousList
          items={props.resource.items()}
          keyExtractor={(rate) => rate.day}
          resource={props.resource}
          // When there is later context, keep it reachable without expanding every row.
          autoLoad={props.data.next === null}
          testID="historical-rates"
          empty={
            <Caption
              text={
                props.data.opening === null
                  ? "区间内暂无可用汇率。"
                  : "区间内没有新汇率记录，沿用期初汇率。"
              }
            />
          }
          moreLabel="加载更多汇率"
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
                action={`edit-historical-rate-${index()}`}
                payload={{ day: rate().day }}
                accessibilityLabel={`编辑 ${rate().day} 汇率 ${formatMillionths(rate().rate_scaled)}`}
              />
            </Stack>
          )}
        </ContinuousList>
      </Section>
      {() =>
        props.data.next !== null ? (
          <>
            <Hairline />
            <ContextRate
              title="下一条汇率记录"
              rate={props.data.next}
              description="区间结束后的第一条留存，仅作参考，不用于区间估值。"
            />
          </>
        ) : null
      }
    </Stack>
  );
}
