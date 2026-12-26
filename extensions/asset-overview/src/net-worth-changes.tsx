import {
  ActionRow,
  AssetActions,
  Caption,
  HistoryDisclosure,
  InfoRow,
  Stack,
  StatusBanner,
} from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import { displayAmount } from "naviwealth-sdk/money";
import { useInfiniteQuery, useQuery } from "naviwealth-sdk/queries";
import { setPreference, usePreference } from "naviwealth-sdk/storage";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, ContinuousList, DesignText, QueryContent } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { cleanup, effect, Loading, signal, untracked, View } from "nsh";
import { Contribution, peak } from "./contribution-row";
import { interval } from "./history";
import { tr } from "./i18n";
import { PerformanceDetails } from "./performance";

const PAGE_SIZE = 8;

type Kind = NaviExtension.AssetHistoryDetail["kind"] | "exchange";
type Selection = {
  currency: NaviExtension.CurrencyCode;
  period: NaviExtension.AssetHistoryPeriod;
  end: string;
  range?: NaviExtension.AssetRange;
};
type Breakdown = NaviExtension.AssetHistoryBreakdownResult;

function link(
  selection: Selection,
  target: NaviExtension.AssetHistoryAction,
): NaviExtension.Command {
  return {
    type: "asset-history-action",
    currency: selection.currency,
    range: selection.range,
    target,
  };
}

// The screen owns selections, so inactive panels can unmount without losing them.
export function analysisState(scope: NaviExtension.Scope, error: (message: string) => void) {
  const preference = usePreference("asset-overview", () => scope, "benchmark");
  const compare = (id: string) => {
    const previous = preference.data();
    if (previous !== undefined && previous !== id) {
      void setPreference("asset-overview", scope, "benchmark", id, previous).catch(
        (cause: unknown) => error(String(cause)),
      );
    }
  };
  return {
    dimension: signal(""),
    investments: signal(false),
    slice: signal<{ dimension: NaviExtension.PortfolioDimension; key: string } | null>(null),
    daily: signal(false),
    sources: signal<Kind[]>([]),
    events: signal(false),
    benchmark: preference.data,
    compare,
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

/** The order and the distinction between earnings and book corrections
 * are identical in the overview sheet and full analysis. */
export function changeParts(
  value: NaviExtension.AssetHistoryBreakdownResult["contributions"],
): [string, string | undefined, Kind][] {
  return [
    [tr("收入"), value?.income_minor, "income"],
    [tr("支出"), value?.spending_minor, "spending"],
    [tr("投资收益"), value?.investment_minor, "holding"],
    [tr("汇率"), value?.exchange_minor, "exchange"],
    [tr("期初录入"), value?.openings_minor, "opening"],
    [tr("余额调整"), value?.adjustments_minor, "adjustment"],
  ];
}

function SourceRows(props: {
  source: Exclude<Kind, "exchange">;
  scope: NaviExtension.Scope;
  selection: Selection;
  active: boolean;
}) {
  const rows = useInfiniteQuery<Breakdown, NaviExtension.AssetHistoryDetail>(
    "asset-overview",
    () => props.scope,
    (page) => ({ type: "asset-history-breakdown", ...props.selection, source: props.source, page }),
    () => props.active,
    PAGE_SIZE,
    (value) => value.details,
  );
  return (
    <QueryContent
      query={rows}
      render={() => (
        <ContinuousList
          items={rows.items()}
          keyExtractor={(row) => row.id ?? "other"}
          resource={rows}
          testID={`contribution-${props.source}`}
          autoLoad={false}
        >
          {(item, i) => () => {
            const row = item();
            const subtitle = row.day ? civilDate(row.day, undefined, false, true) : undefined;
            const value = displayAmount(row.minor, props.selection.currency, true);
            const { period, end } = props.selection;
            return row.id === null ? (
              <InfoRow label={row.name} subtitle={subtitle} value={value} />
            ) : (
              <ActionRow
                label={row.name}
                subtitle={subtitle}
                value={value}
                id={`breakdown-${props.source}-${i()}`}
                run={link(
                  props.selection,
                  row.kind === "holding"
                    ? { type: "open-holding", period, end, id: row.id }
                    : { type: "open-transaction", period, end, id: row.id, day: row.day ?? "" },
                )}
              />
            );
          }}
        </ContinuousList>
      )}
    />
  );
}

/** What moved the shown range: one row per source, opening into its records. */
function Sources(props: {
  state: AnalysisState;
  data: NaviExtension.AssetHistoryBreakdownResult;
  selection: Selection;
  scope: NaviExtension.Scope;
  active: boolean;
}): JSX.Element {
  const run = AssetActions();
  const open = props.state.sources;
  const showEvents = props.state.events;
  function sources() {
    const { data, selection } = props;
    const totals = changeParts(data.contributions);
    const available = totals.filter(
      ([, minor, kind]) =>
        minor && (minor !== "0" || data.details.items.some((row) => row.kind === kind)),
    );
    if (data.status === "complete" && !available.length) {
      return <Caption text={tr("区间无变化")} />;
    }
    const max = peak(available.map(([, minor]) => minor ?? "0"));
    return available.map(([title, minor, kind]) => {
      const fx = data.exchange_currencies ?? [];
      const expandable = kind !== "exchange" || fx.length > 0;
      return (
        <Contribution
          currency={data.currency}
          label={title}
          minor={minor ?? "0"}
          peak={max}
          neutral={kind === "opening" || kind === "adjustment"}
          id={`source-${kind}`}
          expanded={open().includes(kind)}
          toggle={
            expandable
              ? () =>
                  open.set(
                    open().includes(kind) ? open().filter((k) => k !== kind) : [...open(), kind],
                  )
              : undefined
          }
        >
          <If when={open().includes(kind)}>
            <View style={{ paddingLeft: 16 }}>
              {kind === "exchange" ? (
                fx.map((currency) => (
                  <ActionRow
                    id={`source-fx-${currency}`}
                    label={tr("查看 %{currency} 汇率", { currency })}
                    run={link(selection, {
                      type: "exchange-rate",
                      period: selection.period,
                      end: selection.end,
                      currency,
                    })}
                  />
                ))
              ) : (
                <SourceRows
                  scope={props.scope}
                  source={kind}
                  selection={selection}
                  active={props.active}
                />
              )}
            </View>
          </If>
        </Contribution>
      );
    });
  }
  return (
    <Stack gap={8}>
      <View
        style={{
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          flexWrap: "wrap",
          gap: 4,
        }}
      >
        <DesignText
          variant="headline"
          accessibilityLabel={`${tr("变化来源")} · ${interval(props.data.from, props.data.to)}`}
        >
          {tr("变化来源")}
        </DesignText>
        <Action
          id="ask-history"
          variant="inline"
          size="compact"
          label={tr("解读变动")}
          run={() =>
            run({
              type: "ask-asset",
              question: { type: "change" },
              currency: props.data.currency,
              from: props.data.from,
              to: props.data.to,
            })
          }
        />
      </View>
      <If when={props.data.status === "missing-fx"}>
        <StatusBanner
          tone="caution"
          title={tr("缺少汇率：%{v}", { v: props.data.missing_currencies.join(tr("、")) })}
        />
      </If>
      <If when={props.data.status === "unavailable"}>
        <StatusBanner tone="muted" title={tr("区间估值不完整")} />
      </If>
      <Stack gap={0}>{sources}</Stack>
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
                run={link(props.selection, {
                  type: "open-day",
                  period: props.selection.period,
                  end: props.data.to,
                  day: pair()[0],
                })}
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
  custom?: NaviExtension.AssetRange;
  currency: NaviExtension.CurrencyCode;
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
  const run = AssetActions();
  const target = () => ({
    period: props.period,
    end: props.end,
    currency: props.currency,
    range: props.custom,
  });
  // Only trend scrubbing needs a dwell time. A range or reset tap is final.
  const settled = signal(untracked(target));
  const rest = props.range ? target : settled;
  let timer: ReturnType<typeof setTimeout> | undefined;
  cleanup(() => clearTimeout(timer));
  if (!props.range) {
    effect(() => {
      const next = target();
      clearTimeout(timer);
      if (
        next.currency !== untracked(settled).currency ||
        next.range?.from !== untracked(settled).range?.from ||
        next.range?.to !== untracked(settled).range?.to ||
        next.period !== untracked(settled).period
      ) {
        settled.set(next);
      } else if (next.end !== untracked(settled).end) {
        timer = setTimeout(() => settled.set(next), 200);
      }
    });
  }
  const details = useQuery<Breakdown>(
    "asset-overview",
    () => props.scope,
    () => ({ type: "asset-history-breakdown", ...rest(), page: { offset: 0, limit: PAGE_SIZE } }),
    () => props.active && rest().end > props.start,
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
                    scope={props.scope}
                    selection={rest()}
                    active={props.active && !pending()}
                  />
                }
              >
                <If
                  when={data().performance}
                  else={<Caption text={tr("区间内暂无投资表现数据")} />}
                >
                  {(result) => (
                    <PerformanceDetails
                      openHolding={(id) => {
                        if (!pending()) {
                          run(
                            link(rest(), {
                              type: "open-holding",
                              period: rest().period,
                              end: rest().end,
                              id,
                            }),
                          );
                        }
                      }}
                      openDay={(day) => {
                        if (!pending()) {
                          run(
                            link(rest(), {
                              type: "open-day",
                              period: rest().period,
                              end: rest().end,
                              day,
                            }),
                          );
                        }
                      }}
                      currency={data().currency}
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
