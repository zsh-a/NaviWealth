import {
  ActionRow,
  Caption,
  Choice,
  HistoryDisclosure,
  InfoRow,
  Section,
  Stack,
  StatusBanner,
} from "naviwealth-sdk/assets/ui";
import { type Inspection, InteractiveTrend } from "naviwealth-sdk/charts/trend";
import { shiftDay } from "naviwealth-sdk/dates";
import { civilDate } from "naviwealth-sdk/format";
import { displayAmount, percentTenths } from "naviwealth-sdk/money";
import { useInfiniteQuery } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, DesignText, Heatmap, SelectRow, seriesSelection } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { cleanup, computed, effect, signal, untracked, View } from "nsh";
import type { AssetPages } from "./continuous";
import { interval } from "./history";
import { tr } from "./i18n";
import { useMovement } from "./movement";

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

function ComparisonPlot(props: { data: Performance }) {
  const selected = signal(0);
  const picking = signal(false);
  const index = () => (props.data.comparisons[selected()] ? selected() : 0);
  const benchmark = () => props.data.comparisons[index()];
  const key = computed(() =>
    JSON.stringify([props.data.series[0][0], props.data.series.at(-1)?.[0], benchmark()?.[0]]),
  );
  const cursor = seriesSelection<Inspection | null>(key, null);
  const reading = computed(
    () =>
      props.data.series.find(([day]) => day === cursor()?.day) ??
      props.data.series[props.data.series.length - 1],
  );
  const movement = useMovement();
  return (
    <Stack gap={4}>
      <InfoRow
        label={cursor() ? civilDate(reading()[0]) : tr("时间加权收益率")}
        value={percentTenths(reading()[1][0])}
        valueTone={movement(reading()[1][0])}
      />
      <If when={benchmark()}>
        {(item) => (
          <InfoRow
            label={item()[0]}
            value={percentTenths(reading()[1][index() + 1])}
            valueTone={movement(reading()[1][index() + 1])}
          />
        )}
      </If>
      <InteractiveTrend
        label={tr("组合与同期单价涨跌")}
        sparse
        compact
        height={132}
        connect_observed
        selectionKey={key()}
        headline={cursor}
        points={props.data.series.map(([day, row]) => ({
          day,
          value: Number(row[0]),
          comparison: benchmark() ? Number(row[index() + 1]) : undefined,
          amount:
            percentTenths(row[0]) + (benchmark() ? ` / ${percentTenths(row[index() + 1])}` : ""),
        }))}
      />
      <If when={props.data.comparisons.length > 1}>
        <Action
          id="compare-picker"
          variant="inline"
          size="compact"
          label={picking() ? tr("收起") : tr("对比标的")}
          run={() => picking.set(!picking())}
        />
      </If>
      <If when={picking() && props.data.comparisons.length > 1}>
        <Each of={props.data.comparisons} key="index">
          {(item, i) => (
            <SelectRow
              id={`compare-${i()}`}
              title={item()[0]}
              value={percentTenths(item()[1])}
              selected={index() === i()}
              onPress={() => {
                selected.set(i());
                picking.set(false);
              }}
            />
          )}
        </Each>
      </If>
    </Stack>
  );
}

type Performance = NonNullable<NaviExtension.AssetHistoryBreakdownResult["performance"]>;

function ProfitRows(props: { rows: [string, string][]; total: string }) {
  const tone = useMovement();
  const rest = () => props.rows.reduce((n, [, v]) => n - BigInt(v), BigInt(props.total));
  return (
    <Stack gap={2}>
      <Each of={props.rows} key={(r, i) => `${i}:${r[0]}`}>
        {(row) => (
          <InfoRow
            label={row()[0]}
            value={displayAmount(row()[1], "CNY", true)}
            valueTone={tone(row()[1])}
          />
        )}
      </Each>
      <If when={rest() !== 0n}>
        <InfoRow
          label={tr("其余标的合计")}
          value={displayAmount(String(rest()), "CNY", true)}
          valueTone={tone(rest())}
        />
      </If>
    </Stack>
  );
}

function ProfitCalendar(props: { data: Performance; from: string; to: string }) {
  const selected = signal("");
  const days = computed(() => new Map(props.data.daily.map((row) => [row.day, row] as const)));
  const current = () => days().get(selected()) ?? props.data.daily.at(-1);
  const tone = useMovement();
  const points = computed(() => {
    const abs = (v: bigint) => (v < 0n ? -v : v);
    let peak = 1n;
    for (const { profit_minor: amount } of props.data.daily) {
      const v = abs(BigInt(amount));
      if (v > peak) {
        peak = v;
      }
    }
    const result = [];
    for (let i = 0; i < 62; i++) {
      const day = shiftDay(props.to, -i);
      if (day <= props.from) {
        break;
      }
      const row = days().get(day);
      if (!row) {
        result.push({ day, value: null });
      } else {
        const amount = BigInt(row.profit_minor);
        result.push({
          day,
          value: amount === 0n ? 0 : 25 + Number((abs(amount) * 75n) / peak),
          tone: tone(amount),
          label: displayAmount(row.profit_minor, "CNY", true),
        });
      }
    }
    return result.reverse();
  });
  return (
    <Stack gap={8}>
      <Heatmap
        actionPrefix="profit"
        label={tr("盈亏日历")}
        unit={points().length ? `${civilDate(points()[0].day)} – ${civilDate(props.to)}` : ""}
        points={points()}
        max={100}
        selected={current()?.day}
        onDay={selected.set}
      />
      <View style={{ flexDirection: "row", gap: 16 }}>
        <DesignText tone={tone(1n)} variant="caption">
          {tr("盈利 %{n} 天", {
            n: props.data.daily.filter((r) => BigInt(r.profit_minor) > 0n).length,
          })}
        </DesignText>
        <DesignText tone={tone(-1n)} variant="caption">
          {tr("亏损 %{n} 天", {
            n: props.data.daily.filter((r) => BigInt(r.profit_minor) < 0n).length,
          })}
        </DesignText>
      </View>
      <If when={current()}>
        {(row) => (
          <Stack gap={2} testID="profit-selected">
            <InfoRow
              label={civilDate(row().day)}
              value={displayAmount(row().profit_minor, "CNY", true)}
              valueTone={tone(row().profit_minor)}
            />
            <If
              when={row().leaders.length === 1 && row().leaders[0][1] === row().profit_minor}
              else={<ProfitRows total={row().profit_minor} rows={row().leaders} />}
            >
              <Caption text={row().leaders[0]?.[0] ?? ""} />
            </If>
          </Stack>
        )}
      </If>
    </Stack>
  );
}

function PerformanceDetails(props: { data: Performance; from: string; to: string }) {
  const choice = signal("returns");
  const details = signal(false);
  const movement = useMovement();
  const options = computed(() => [
    { value: "returns", label: tr("收益率") },
    { value: "impact", label: tr("持仓贡献") },
    ...(props.data.daily.length ? [{ value: "days", label: tr("日历") }] : []),
  ]);
  const tab = () => (options().some((o) => o.value === choice()) ? choice() : "returns");
  const share = (minor: string) =>
    percentTenths(
      String(
        (BigInt(minor) * 1000n + BigInt(props.data.closing_minor) / 2n) /
          BigInt(props.data.closing_minor),
      ),
    ).replace(/^\+/, "");
  return (
    <Stack gap={8}>
      <Choice
        controlKey="returns"
        label={tr("证券组合表现")}
        value={tab()}
        options={options()}
        onChange={choice.set}
      />
      <If when={tab() === "returns"}>
        <ComparisonPlot data={props.data} />
      </If>
      <If when={tab() === "impact"}>
        <If
          when={props.data.contributors.length > 0}
          else={<Caption text={tr("区间内没有盈亏变动")} />}
        >
          <ProfitRows total={props.data.profit_minor} rows={props.data.contributors} />
        </If>
        <If when={props.data.largest.length > 0}>
          <DesignText variant="headline">{tr("期末集中度")}</DesignText>
          <Each of={props.data.largest} key={(r, i) => `${i}:${r[0]}`}>
            {(row) => <InfoRow label={row()[0]} value={share(row()[1])} />}
          </Each>
        </If>
      </If>
      <If when={tab() === "days"}>
        <ProfitCalendar data={props.data} from={props.from} to={props.to} />
      </If>
      <HistoryDisclosure
        id="performance-details"
        title={tr("更多指标")}
        expanded={details()}
        toggle={() => details.set(!details())}
      >
        <InfoRow
          label={tr("净投入")}
          value={displayAmount(props.data.net_flow_minor, "CNY", true)}
        />
        <InfoRow label={tr("最大回撤")} value={percentTenths(props.data.drawdown_tenths)} />
        <InfoRow
          label={tr("资金加权年化收益率")}
          value={props.data.xirr_tenths === null ? "—" : percentTenths(props.data.xirr_tenths)}
          valueTone={movement(props.data.xirr_tenths)}
        />
        <Caption text={interval(props.from, props.to)} />
        <If when={props.data.xirr_tenths !== null && props.from > shiftDay(props.to, -365)}>
          <Caption text={tr("区间不足一年，年化收益率可能放大短期波动。")} />
        </If>
        <If when={tab() === "returns" && props.data.comparisons.length > 0}>
          <Caption text={tr("同期单价涨跌 · 折合人民币，未复权")} />
        </If>
        <If when={tab() === "impact" && props.data.largest.length > 0}>
          <Caption text={tr("按期末证券市值计算，列出占比最高的三项。")} />
        </If>
        <If when={tab() === "days"}>
          <Caption text={tr("展示区间末尾最多 62 天。空白日无持仓报价、相关汇率更新或交易。")} />
        </If>
      </HistoryDisclosure>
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
  const movement = useMovement();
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
            value={performance() ? undefined : percentTenths(result.twr_tenths)}
            id="performance"
            expanded={performance()}
            toggle={() => performance.set(!performance())}
          >
            <InfoRow
              label={tr("区间盈亏（含汇率）")}
              value={displayAmount(result.profit_minor, "CNY", true)}
              valueTone={movement(result.profit_minor)}
            />
            <PerformanceDetails data={result} from={props.data.from} to={props.data.to} />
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
