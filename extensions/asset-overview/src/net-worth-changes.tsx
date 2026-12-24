import {
  ActionRow,
  Caption,
  HistoryDisclosure,
  InfoRow,
  Section,
  Stack,
  StatusBanner,
} from "naviwealth-sdk/assets/ui";
import { InteractiveTrend } from "naviwealth-sdk/charts/trend";
import { civilDate } from "naviwealth-sdk/format";
import { displayAmount, percentTenths } from "naviwealth-sdk/money";
import { useInfiniteQuery } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, DesignText } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { cleanup, effect, signal, untracked, View } from "nsh";
import type { AssetPages } from "./continuous";
import { interval } from "./history";
import { tr } from "./i18n";

const PAGE_SIZE = 8;

type Event = NonNullable<NaviExtension.AssetHistoryBreakdownResult["events"]>[string][number];
const events: Record<Event, string> = {
  income: tr("收入"),
  spending: tr("支出"),
  trade: tr("交易"),
  dividend: tr("分红"),
  opening: tr("期初录入"),
  adjustment: tr("余额调整"),
};

function ComparisonPlot(props: {
  data: NonNullable<NaviExtension.AssetHistoryBreakdownResult["performance"]>;
}) {
  const selected = signal(0);
  const benchmark = () => props.data.comparisons[selected()];
  return (
    <Stack gap={6}>
      <DesignText variant="subhead" tone="accent">
        {tr("组合")} · {percentTenths(props.data.twr_tenths)}
      </DesignText>
      {benchmark() && (
        <DesignText variant="subhead" tone="caution">
          {benchmark()[0]} · {percentTenths(benchmark()[1])}
        </DesignText>
      )}
      <InteractiveTrend
        label={tr("组合与同期单价涨跌")}
        sparse
        compact
        height={132}
        connect_observed
        selectionKey={String(selected())}
        points={props.data.series.map(([day, row]) => ({
          day,
          value: Number(row[0]),
          comparison: benchmark() ? Number(row[selected() + 1]) : undefined,
          amount:
            percentTenths(row[0]) + (benchmark() ? ` / ${percentTenths(row[selected() + 1])}` : ""),
        }))}
      />
      {props.data.comparisons.length > 0 && (
        <Caption text={tr("同期单价涨跌 · 折合人民币，未复权")} />
      )}
      {props.data.comparisons.map(([name, change], i) => (
        <ActionRow
          label={name}
          value={percentTenths(change)}
          id={`compare-${i}`}
          run={() => selected.set(i)}
        />
      ))}
    </Stack>
  );
}

/** What moved the shown range: one row per source, opening into its records. */
function Sources(props: {
  data: NaviExtension.AssetHistoryBreakdownResult;
  period: NaviExtension.AssetHistoryPeriod;
  details: AssetPages<NaviExtension.AssetHistoryDetail>;
}): JSX.Element {
  type Kind = NaviExtension.AssetHistoryDetail["kind"];
  const open = signal<Kind | null>(null);
  const performance = signal(false);
  const showEvents = signal(false);
  function sources() {
    const value = props.data.contributions;
    const details = props.details.items().map((row, index) => ({ row, index }));
    const totals: [string, string | undefined, Kind?][] = [
      [tr("收入"), value?.income_minor],
      [tr("支出"), value?.spending_minor],
      [tr("投资收益"), value?.investment_minor, "holding"],
      [tr("期初录入"), value?.openings_minor, "opening"],
      [tr("余额调整"), value?.adjustments_minor, "adjustment"],
      [tr("汇率"), value?.exchange_minor],
    ];
    return totals.map(([title, minor, kind]) => {
      const rows = details.filter(({ row }) => row.kind === kind);
      const amount = minor === undefined ? undefined : displayAmount(minor, "CNY", true);
      if (!kind || rows.length === 0) {
        return minor && minor !== "0" ? <InfoRow label={title} value={amount} /> : null;
      }
      return (
        <Stack gap={0}>
          <HistoryDisclosure
            title={title}
            value={amount}
            id={`source-${kind}`}
            expanded={open() === kind}
            toggle={() => open.set(open() === kind ? null : kind)}
          >
            <View style={{ paddingLeft: 16 }}>
              {rows.map(({ row, index }) => {
                const subtitle = row.day ? civilDate(row.day, undefined, false, true) : undefined;
                return row.id === null || (row.kind !== "holding" && !row.day) ? (
                  <InfoRow
                    label={row.name}
                    subtitle={subtitle}
                    value={displayAmount(row.minor, "CNY", true)}
                  />
                ) : (
                  <ActionRow
                    label={row.name}
                    subtitle={subtitle}
                    value={displayAmount(row.minor, "CNY", true)}
                    id={`breakdown-row-${index}`}
                    run={{
                      type: "asset-history-action",
                      target:
                        row.kind === "holding"
                          ? {
                              type: "open-holding",
                              period: props.period,
                              end: props.data.to,
                              id: row.id,
                            }
                          : {
                              type: "open-transaction",
                              period: props.period,
                              end: props.data.to,
                              id: row.id,
                              day: row.day ?? "",
                            },
                    }}
                  />
                );
              })}
            </View>
          </HistoryDisclosure>
        </Stack>
      );
    });
  }
  return (
    <Section title={tr("变化来源")}>
      <Caption text={interval(props.data.from, props.data.to)} />
      <If when={props.data.status === "missing-fx"}>
        <StatusBanner
          tone="caution"
          title={tr("缺少汇率：%{v}", { v: props.data.missing_currencies.join(tr("、")) })}
        />
      </If>
      <If when={props.data.status === "unavailable"}>
        <StatusBanner tone="muted" title={tr("区间估值不完整")} />
      </If>
      <Stack gap={0}>
        {sources}
        <If when={props.details.hasMore() && !props.details.error()}>
          <Action
            id="breakdown-more"
            label={tr("加载更多明细")}
            disabled={props.details.loading()}
            run={props.details.loadMore}
          />
        </If>
      </Stack>
      <If when={Object.keys(props.data.events ?? {}).length > 0}>
        <HistoryDisclosure
          title={tr("区间事件")}
          id="history-events"
          expanded={showEvents()}
          toggle={() => showEvents.set(!showEvents())}
        >
          <Each of={Object.entries(props.data.events ?? {}).reverse()} key={(pair) => pair[0]}>
            {(pair) => (
              <ActionRow
                label={civilDate(pair()[0], undefined, true, true)}
                value={pair()[1]
                  .map((k) => events[k])
                  .join(" · ")}
                id={`event-${pair()[0]}`}
                run={{ type: "open-page", route: "history-at", params: { day: pair()[0] } }}
              />
            )}
          </Each>
        </HistoryDisclosure>
      </If>
      {() => {
        const result = props.data.performance;
        if (!result) {
          return null;
        }
        return (
          <HistoryDisclosure
            title={tr("证券组合表现")}
            value={percentTenths(result.twr_tenths)}
            id="performance"
            expanded={performance()}
            toggle={() => performance.set(!performance())}
          >
            <InfoRow
              label={tr("区间盈亏（含汇率）")}
              value={displayAmount(result.profit_minor, "CNY", true)}
            />
            <InfoRow
              label={tr("净投入")}
              value={displayAmount(result.net_flow_minor, "CNY", true)}
            />
            <InfoRow label={tr("时间加权收益率")} value={percentTenths(result.twr_tenths)} />
            <InfoRow
              label={tr("资金加权年化收益率")}
              value={result.xirr_tenths === null ? "—" : percentTenths(result.xirr_tenths)}
            />
            <InfoRow label={tr("最大回撤")} value={percentTenths(result.drawdown_tenths)} />
            <ComparisonPlot data={result} />
          </HistoryDisclosure>
        );
      }}
    </Section>
  );
}

/** Follows the chart's cursor, but reads only where the finger rests. */
export function ChangeSources(props: {
  scope: NaviExtension.Scope;
  active: boolean;
  period: NaviExtension.AssetHistoryPeriod;
  start: string;
  end: string;
}): JSX.Element {
  const target = () => ({ period: props.period, end: props.end });
  const rest = signal(untracked(target));
  let timer: ReturnType<typeof setTimeout> | undefined;
  cleanup(() => clearTimeout(timer));
  effect(() => {
    const next = target();
    clearTimeout(timer);
    if (next.period !== untracked(rest).period) {
      rest.set(next);
    } else if (next.end !== untracked(rest).end) {
      timer = setTimeout(() => rest.set(next), 200);
    }
  });
  const details = useInfiniteQuery(
    "asset-overview",
    () => props.scope,
    (page) => ({ type: "asset-history-breakdown", ...rest(), page }),
    () => props.active && rest().end > props.start,
    PAGE_SIZE,
    (value: NaviExtension.AssetHistoryBreakdownResult) => value.details,
    () => "sources",
  );
  return (
    <If when={props.end > props.start}>
      <If when={details.error()}>
        {(error) => (
          <Stack gap={4}>
            <Caption text={error()} />
            <Action label={tr("重试")} run={details.retry} variant="ghost" />
          </Stack>
        )}
      </If>
      <If when={details.display()}>
        {(data) => <Sources data={data()} period={rest().period} details={details} />}
      </If>
    </If>
  );
}
