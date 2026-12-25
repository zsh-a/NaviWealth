import {
  ActionRow,
  Caption,
  HistoryDisclosure,
  InfoRow,
  Stack,
  StatusBanner,
} from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import { displayAmount } from "naviwealth-sdk/money";
import { useInfiniteQuery } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, DesignText } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { cleanup, effect, Loading, signal, untracked, View } from "nsh";
import type { AssetPages } from "./continuous";
import { Contribution, peak } from "./contribution-row";
import { interval } from "./history";
import { tr } from "./i18n";
import { PerformanceDetails } from "./performance";

const PAGE_SIZE = 8;

type Kind = NaviExtension.AssetHistoryDetail["kind"];

// The screen owns selections, so inactive panels can unmount without losing them.
export function analysisState() {
  return {
    dimension: signal(""),
    slice: signal<{ dimension: string; key: string } | null>(null),
    daily: signal(false),
    sources: signal<Kind[]>([]),
    events: signal(false),
    benchmark: signal(""),
    panel: signal<"impact" | "days" | "metrics" | null>(null),
    day: signal(""),
  };
}
export type AnalysisState = ReturnType<typeof analysisState>;

type Event = NonNullable<NaviExtension.AssetHistoryBreakdownResult["events"]>[string][number];
const events: Record<Event, string> = {
  income: tr("收入"),
  spending: tr("支出"),
  trade: tr("交易"),
  dividend: tr("分红"),
  opening: tr("期初录入"),
  adjustment: tr("余额调整"),
};

/** What moved the shown range: one row per source, opening into its records. */
function Sources(props: {
  state: AnalysisState;
  data: NaviExtension.AssetHistoryBreakdownResult;
  period: NaviExtension.AssetHistoryPeriod;
  details: AssetPages<NaviExtension.AssetHistoryDetail>;
}): JSX.Element {
  const open = props.state.sources;
  const showEvents = props.state.events;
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
    if (
      props.data.status === "complete" &&
      !details.length &&
      !Object.keys(props.data.events ?? {}).length &&
      totals.every(([, minor]) => minor === "0")
    ) {
      return <Caption text={tr("区间无变化")} />;
    }
    const scale = peak(totals.map(([, minor]) => minor ?? "0"));
    return totals.map(([title, minor, kind]) => {
      const neutral = kind === "opening" || kind === "adjustment";
      const rows = details.filter(({ row }) => row.kind === kind);

      if (!kind || rows.length === 0 || minor === undefined) {
        return minor && minor !== "0" ? (
          <Contribution label={title} minor={minor} peak={scale} neutral={neutral} />
        ) : null;
      }
      return (
        <Stack gap={0}>
          <Contribution
            label={title}
            minor={minor}
            peak={scale}
            neutral={neutral}
            id={`source-${kind}`}
            expanded={open().includes(kind)}
            toggle={() =>
              open.set(open().includes(kind) ? open().filter((k) => k !== kind) : [...open(), kind])
            }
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
          </Contribution>
        </Stack>
      );
    });
  }
  return (
    <Stack gap={8}>
      <DesignText
        variant="headline"
        accessibilityLabel={`${tr("变化来源")} · ${interval(props.data.from, props.data.to)}`}
      >
        {tr("变化来源")}
      </DesignText>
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
    </Stack>
  );
}

/** Follows the chart's cursor, but reads only where the finger rests. */
export function ChangeSources(props: {
  state: AnalysisState;
  historical?: string;
  reset?: () => void;
  range?: () => JSX.Element;
  scope: NaviExtension.Scope;
  active: boolean;
  period: NaviExtension.AssetHistoryPeriod;
  start: string;
  end: string;
}): JSX.Element {
  const target = () => ({ period: props.period, end: props.end });
  // Only trend scrubbing needs a dwell time. A range or reset tap is final.
  const settled = signal(untracked(target));
  const rest = props.range ? target : settled;
  let timer: ReturnType<typeof setTimeout> | undefined;
  cleanup(() => clearTimeout(timer));
  if (!props.range) {
    effect(() => {
      const next = target();
      clearTimeout(timer);
      if (next.period !== untracked(settled).period) {
        settled.set(next);
      } else if (next.end !== untracked(settled).end) {
        timer = setTimeout(() => settled.set(next), 200);
      }
    });
  }
  const details = useInfiniteQuery(
    "asset-overview",
    () => props.scope,
    (page) => ({ type: "asset-history-breakdown", ...rest(), page }),
    () => props.active && rest().end > props.start,
    PAGE_SIZE,
    (value: NaviExtension.AssetHistoryBreakdownResult) => value.details,
    () => "sources",
  );
  const pending = () =>
    rest().end !== props.end || rest().period !== props.period || details.previous();
  return (
    <Stack gap={8}>
      <If when={props.historical && (!details.display()?.performance || props.end <= props.start)}>
        {() => (
          <Action
            variant="inline"
            id="performance-latest"
            label={tr("回到最新")}
            run={() => props.reset?.()}
          />
        )}
      </If>
      <If when={props.range && (!details.display()?.performance || props.end <= props.start)}>
        <If
          when={!details.display() && !details.error() && props.end > props.start}
          else={props.range?.()}
        >
          <Stack gap={6}>
            <View style={{ height: 320, justifyContent: "center" }}>
              <Loading />
            </View>
            {props.range?.()}
          </Stack>
        </If>
      </If>
      <If
        when={props.end > props.start}
        else={props.range ? <Caption text={tr("区间内暂无投资表现数据")} /> : null}
      >
        <If when={details.error()}>
          {(error) => (
            <Stack gap={4}>
              <Caption text={error()} />
              <Action label={tr("重试")} run={details.retry} variant="ghost" />
            </Stack>
          )}
        </If>
        <If when={!props.range && !details.display() && !details.error()}>
          <Loading />
        </If>
        <If when={details.display()}>
          {(data) => (
            <View
              style={{
                opacity: pending() ? 0.55 : 1,
                pointerEvents: !props.range && pending() ? "none" : "auto",
              }}
            >
              <If
                when={!!props.range}
                else={
                  <Sources
                    state={props.state}
                    data={data()}
                    period={rest().period}
                    details={details}
                  />
                }
              >
                <If
                  when={data().performance}
                  else={<Caption text={tr("区间内暂无投资表现数据")} />}
                >
                  {(result) => (
                    <PerformanceDetails
                      historical={props.historical}
                      reset={props.reset}
                      state={props.state}
                      data={result()}
                      from={data().from}
                      to={data().to}
                      range={props.range}
                    />
                  )}
                </If>
              </If>
            </View>
          )}
        </If>
      </If>
    </Stack>
  );
}
