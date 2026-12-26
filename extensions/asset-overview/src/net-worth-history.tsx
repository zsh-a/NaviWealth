import type { AssetPageProps } from "naviwealth-sdk/assets/page-tools";
import { actionOwner, useCommand } from "naviwealth-sdk/assets/page-tools";
import {
  ActionRow,
  ASSET_PERIODS,
  Caption,
  Choice,
  HistoryDisclosure,
  InfoRow,
  Section,
  Stack,
  StatusBanner,
} from "naviwealth-sdk/assets/ui";
import { ChartRange } from "naviwealth-sdk/charts/range";
import type { Inspection } from "naviwealth-sdk/charts/trend";
import { civilDate } from "naviwealth-sdk/format";
import { formatNativeAmount } from "naviwealth-sdk/money";
import { useInfiniteQuery, usePageGroup, useQuery } from "naviwealth-sdk/queries";
import type { FeatureInput } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  Calendar,
  ContinuousList,
  DesignText,
  Hairline,
  IconAction,
  QueryContent,
  seriesSelection,
  TaskSheet,
} from "naviwealth-sdk/ui";
import type { JSX, Signal } from "nsh";
import { cleanup, computed, createMotion, effect, signal, untracked, View } from "nsh";
import { AllocationOverview } from "./allocation";
import type { AssetPages } from "./continuous";
import { HistoryPage, interval, selectedDay } from "./history";
import { tr } from "./i18n";
import { usePortfolioLayout } from "./layout";
import { type AnalysisState, analysisState, ChangeSources } from "./net-worth-changes";
import { CompareSnapshots, SnapshotDetailView, SnapshotRow } from "./net-worth-snapshots";

const EXT = "asset-overview";
const PAGE_SIZE = 8;

type HistoryPeriod = NaviExtension.AssetHistoryPeriod;
function rangeOf(data: NaviExtension.AssetHistoryResult): NaviExtension.AssetRange | undefined {
  return data.period === "comparison" ? { from: data.from, to: data.to } : undefined;
}

function AnalysisPeriod(props: {
  shown: NaviExtension.AssetHistoryResult;
  requested: HistoryPeriod;
  change: (period: HistoryPeriod, custom?: NaviExtension.AssetRange) => void;
}) {
  const draft = signal<NaviExtension.AssetRange | null>(null);
  const pending = signal("");
  const open = () => {
    pending.set("");
    draft.set({ from: props.shown.baseline?.day ?? props.shown.from, to: props.shown.to });
  };
  const close = () => draft.set(null);
  const pick = (day: string) => {
    const first = pending();
    if (!first) {
      pending.set(day);
      return;
    }
    draft.set(first > day ? { from: day, to: first } : { from: first, to: day });
    pending.set("");
  };
  return (
    <Stack gap={0}>
      <View style={{ flexDirection: "row", alignItems: "center", gap: 4 }}>
        <View style={{ flex: 1, minWidth: 0 }}>
          <ChartRange
            controlKey="history-period"
            label={tr("期间")}
            value={props.requested}
            options={ASSET_PERIODS}
            onChange={(v) => props.change(v)}
          />
        </View>
        <IconAction icon="calendar" label={tr("自定义区间")} id="history-custom" run={open} />
      </View>
      <If when={props.shown.period === "comparison"}>
        <Action
          id="history-dates"
          size="compact"
          variant="inline"
          run={open}
          label={interval(props.shown.from, props.shown.to)}
        />
      </If>
      <TaskSheet
        id="history-range"
        mode="compact"
        title={tr("自定义区间")}
        close={close}
        closeLabel={tr("取消")}
        open={!!draft()}
        footer={
          <Action
            primary
            id="apply-history-range"
            label={tr("应用")}
            disabled={!!pending()}
            run={() => {
              const next = draft();
              if (next && !pending()) {
                props.change("comparison", next);
                close();
              }
            }}
          />
        }
      >
        <If when={draft()}>
          {(value) => (
            <Stack gap={8}>
              <DesignText numeric variant="callout" tone={pending() ? "muted" : "accent"}>
                {pending()
                  ? tr("%{from} 起，选择结束日期", {
                      from: civilDate(pending(), undefined, false, true),
                    })
                  : interval(value().from, value().to)}
              </DesignText>
              <Calendar
                mode="range"
                value={pending() || value().from}
                through={pending() ? undefined : value().to}
                earliest={props.shown.first_record ?? props.shown.day}
                latest={props.shown.day}
                onChange={pick}
              />
            </Stack>
          )}
        </If>
      </TaskSheet>
    </Stack>
  );
}

function pointStatus(point: NaviExtension.PortfolioHistoryPoint, currency: string): string {
  if (point.net_minor !== null) {
    return formatNativeAmount(point.net_minor, currency);
  }
  return point.missing_currencies.length > 0
    ? tr("缺少汇率：%{v}", { v: point.missing_currencies.join(tr("、")) })
    : tr("无法估值");
}

function loadable(pages: AssetPages<unknown>): boolean {
  return pages.hasMore() && !pages.loading() && !pages.previous() && !pages.error();
}

type DayRecord = {
  key: string;
  day: string;
  point?: NaviExtension.PortfolioHistoryPoint;
  snapshot?: NaviExtension.SnapshotSummary;
};

/** Newest first: each day's estimate with what was saved that day. A later
 * save of the same day keeps its own row. Snapshots wait until the estimates
 * reach their day, so scrolling never inserts rows above the reader. */
function dayRecords(
  points: readonly NaviExtension.PortfolioHistoryPoint[],
  snapshots: readonly NaviExtension.SnapshotSummary[],
  complete: boolean,
): DayRecord[] {
  const rows: DayRecord[] = [];
  const reached = complete ? "" : (points.at(-1)?.day ?? "");
  const waiting = snapshots.filter((row) => row.day >= reached);
  const seen = new Set(points.map((point) => point.day));
  for (const point of points) {
    const saved = waiting.filter((row) => row.day === point.day);
    rows.push({ key: point.day, day: point.day, point, snapshot: saved[0] });
    rows.push(
      ...saved.slice(1).map((snapshot) => ({ key: snapshot.id, day: point.day, snapshot })),
    );
  }
  const older = waiting
    .filter((row) => !seen.has(row.day))
    .map((snapshot) => ({ key: snapshot.id, day: snapshot.day, snapshot }));
  return older.length ? [...rows, ...older].sort((a, b) => (a.day < b.day ? 1 : -1)) : rows;
}

function DayRecords(props: {
  currency: string;
  points: AssetPages<NaviExtension.PortfolioHistoryPoint>;
  snapshots: AssetPages<NaviExtension.SnapshotSummary>;
}): JSX.Element {
  const rows = computed(() =>
    dayRecords(props.points.items(), props.snapshots.items(), !props.points.hasMore()),
  );
  // Read as many snapshots as the estimates already shown have days for.
  effect(() => {
    const { snapshots } = props;
    const oldest = props.points.items().at(-1)?.day;
    const saved = snapshots.items().at(-1)?.day;
    if (loadable(snapshots) && saved && (!props.points.hasMore() || (oldest && saved >= oldest))) {
      snapshots.loadMore();
    }
  });
  return (
    <Stack gap={4}>
      <Caption text={tr("按当时的持仓、价格和汇率逐日估算；无行情时按成本。")} />
      <ContinuousList
        items={rows()}
        keyExtractor={(row) => row.key}
        resource={props.points}
        testID="history-days"
        empty={<Caption text={tr("本区间没有每日估值。")} />}
      >
        {(row, index) => (
          <Stack gap={0}>
            {index() > 0 && <Hairline />}
            {() => {
              const { day, point, snapshot } = row();
              const label = civilDate(day, undefined, false, true);
              return snapshot ? (
                <SnapshotRow
                  row={snapshot}
                  id={`history-day-${index()}`}
                  label={label}
                  value={point ? pointStatus(point, props.currency) : undefined}
                  disabled={props.points.previous()}
                />
              ) : (
                <InfoRow
                  label={label}
                  value={point ? pointStatus(point, props.currency) : undefined}
                />
              );
            }}
          </Stack>
        )}
      </ContinuousList>
    </Stack>
  );
}

function EstimatedGaps(props: {
  data: NaviExtension.AssetHistoryResult;
  pending: boolean;
  list: AssetPages<NaviExtension.AssetHistoryGap>;
}): JSX.Element {
  return (
    <If when={props.data.gaps.total > 0}>
      <Section title={tr("估值缺失区间")}>
        <ContinuousList
          items={props.list.total() === undefined ? props.data.gaps.items : props.list.items()}
          keyExtractor={(gap) => `${gap.kind}:${gap.currency}:${gap.from}:${gap.to}`}
          resource={props.list}
          autoLoad={false}
          testID="history-gaps"
        >
          {(item, index) => {
            const gap = item;
            return (
              <>
                <If when={index() > 0}>
                  <Hairline />
                </If>
                {gap().currency !== null ? (
                  <ActionRow
                    label={tr("缺少 %{currency} 汇率", { currency: gap().currency })}
                    subtitle={interval(gap().from, gap().to)}
                    id={`history-gap-${index()}`}
                    run={{
                      type: "asset-history-action",
                      currency: props.data.currency,
                      range: rangeOf(props.data),
                      target: {
                        type: "historical-rate",
                        period: props.data.period,
                        currency: gap().currency ?? "",
                        from: gap().from,
                        to: gap().to,
                      },
                    }}
                    disabled={props.pending}
                  />
                ) : (
                  <View
                    style={{
                      minHeight: 48,
                      paddingVertical: 8,
                      justifyContent: "center",
                      gap: 4,
                    }}
                  >
                    <DesignText variant="body" tone="caution">
                      {tr("无法估值")}
                    </DesignText>
                    <Caption text={interval(gap().from, gap().to)} />
                  </View>
                )}
              </>
            );
          }}
        </ContinuousList>
      </Section>
    </If>
  );
}

function EstimatedHistoryView(props: {
  data: NaviExtension.AssetHistoryResult;
  range: () => JSX.Element;
  points: AssetPages<NaviExtension.PortfolioHistoryPoint>;
  state: AnalysisState;
  inspection: Signal<Inspection | null>;
  gaps: AssetPages<NaviExtension.AssetHistoryGap>;
  snapshots: AssetPages<NaviExtension.SnapshotSummary>;
  canSnapshots: boolean;
  scope: NaviExtension.Scope;
  active: boolean;
}): JSX.Element {
  const daily = props.state.daily;
  const start = () => props.data.baseline?.day ?? props.data.from;
  const end = () => selectedDay(props.data, props.inspection())?.day;
  const listed = () => props.snapshots.items().find((row) => row.day === end());
  // A sampled trend does not include every recorded day. Seek the selected
  // day directly rather than fetching every page between it and today.
  const seek = signal("");
  let timer: ReturnType<typeof setTimeout> | undefined;
  cleanup(() => clearTimeout(timer));
  effect(() => {
    clearTimeout(timer);
    const day = end();
    seek.set("");
    if (day && props.active && props.canSnapshots && !listed() && props.snapshots.hasMore()) {
      timer = setTimeout(() => seek.set(day), 180);
    }
  });
  const exact = useQuery<NaviExtension.SnapshotHistoryResult>(
    EXT,
    () => props.scope,
    () => {
      const day = seek();
      const first = { offset: 0, limit: 1 };
      return day && day === end() && props.canSnapshots
        ? {
            type: "snapshot-history",
            period: "all",
            range: { from: day, to: day },
            page: first,
            gaps: first,
          }
        : null;
    },
    () => props.active,
  );
  const kept = () => listed() ?? exact.display()?.page.items.find((row) => row.day === end());
  return (
    <HistoryPage
      range={props.range}
      data={props.data}
      inspection={props.inspection}
      resource={props.points}
    >
      <ChangeSources
        state={props.state}
        scope={props.scope}
        active={props.active}
        currency={props.data.currency}
        custom={rangeOf(props.data)}
        period={props.data.period}
        start={start()}
        end={end() ?? ""}
      />
      <EstimatedGaps data={props.data} pending={props.points.previous()} list={props.gaps} />
      <Stack gap={0}>
        <If when={kept()}>
          {(row) => (
            <>
              <SnapshotRow row={row()} id="snapshot-current" label={tr("当日留存快照")} />
              <Hairline />
            </>
          )}
        </If>
        <HistoryDisclosure
          title={tr("每日记录")}
          value={tr("%{n}/%{total} 天", {
            n: props.data.complete_days,
            total: props.data.points.total,
          })}
          id="history-daily"
          expanded={daily()}
          toggle={() => daily.set(!daily())}
        >
          <If when={(props.snapshots.total() ?? 0) > 1}>
            <CompareSnapshots scope={props.scope} snapshots={props.snapshots} />
          </If>
          <DayRecords
            currency={props.data.currency}
            points={props.points}
            snapshots={props.snapshots}
          />
        </HistoryDisclosure>
      </Stack>
    </HistoryPage>
  );
}

export function SnapshotScreen(props: AssetPageProps & { id: string }) {
  const first = { offset: 0, limit: PAGE_SIZE };
  const request = (
    kind: "balances" | "holdings",
    page: NaviExtension.PageRequest,
  ): NaviExtension.Query => ({
    type: "snapshot-detail",
    id: props.id,
    balances: kind === "balances" ? page : first,
    holdings: kind === "holdings" ? page : first,
  });
  const active = () => props.active !== false;
  const snapshot = usePageGroup<NaviExtension.SnapshotDetailResult>(
    EXT,
    () => props.scope,
    () => request("balances", first),
    active,
    PAGE_SIZE,
  );
  const snapshotBalances = snapshot.collection(
    (data) => data.balances,
    (page) => request("balances", page),
  );
  const snapshotHoldings = snapshot.collection(
    (data) => data.holdings,
    (page) => request("holdings", page),
  );
  return (
    <QueryContent
      query={snapshot}
      render={(data) => (
        <SnapshotDetailView data={data()} balances={snapshotBalances} holdings={snapshotHoldings} />
      )}
    />
  );
}

export function NetWorthHistoryScreen(
  props: AssetPageProps & {
    input?: FeatureInput;
    canEstimated: boolean;
    canSnapshots: boolean;
    canPortfolio: boolean;
  },
): JSX.Element {
  const scope = untracked(() => props.scope);
  const params = scope.type === "feature" ? scope.params : {};
  const native = useCommand(EXT, props);
  const modes = [
    ...(props.canEstimated ? [{ value: "trend", label: tr("趋势") }] : []),
    ...(props.canPortfolio ? [{ value: "allocation", label: tr("分布") }] : []),
    ...(props.canEstimated ? [{ value: "performance", label: tr("表现") }] : []),
  ];
  const mode = signal(modes[0]?.value ?? "");
  const state = analysisState(scope, native.error.set);
  const content = createMotion();
  function switchMode(next: string) {
    if (mode() !== next) {
      mode.set(next);
      void content.play("fadeIn", { duration: 160 });
    }
  }
  const editingTargets = signal(false);
  let handled = 0;
  effect(() => {
    const input = props.input;
    if (props.canPortfolio && input?.action === "more" && input.revision !== handled) {
      handled = input.revision;
      switchMode("allocation");
      state.investments.set(false);
      editingTargets.set(true);
    }
  });
  const initial =
    ASSET_PERIODS.find((item) => item.value === params.period)?.value ??
    (params.from && params.to ? "comparison" : "all");
  const period = signal<HistoryPeriod>(initial);
  const custom = signal<NaviExtension.AssetRange | undefined>(undefined);
  const layout = usePortfolioLayout(() => props.scope, native.error.set);
  const currency = () => layout.settings().currency;
  const active = () => props.active !== false;
  const first = { offset: 0, limit: PAGE_SIZE };
  const trend = () => active() && mode() === "trend";
  const allocation = useQuery<NaviExtension.AssetDirectoryResult>(
    EXT,
    () => props.scope,
    () => {
      if (mode() !== "allocation") {
        return null;
      }
      return {
        type: "asset-directory",
        currency: currency(),
        filter: { type: "allocation", investments: state.investments() },
        page: { offset: 0, limit: 1 },
      };
    },
    () => active() && layout.ready(),
  );
  // The first envelope owns the chart, period and main list. Secondary
  // pages follow the displayed period, not the still-pending selector.
  const points = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) =>
      props.canEstimated
        ? {
            type: "asset-history",
            currency: currency(),
            period: period(),
            range: custom(),
            page,
            gaps: first,
          }
        : null,
    () => active() && layout.ready() && mode() !== "allocation",
    PAGE_SIZE,
    (value: NaviExtension.AssetHistoryResult) => value.points,
    () => "history",
  );
  const gaps = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => {
      const shown = points.display();
      return shown && shown.gaps.total > PAGE_SIZE
        ? {
            type: "asset-history",
            currency: shown.currency,
            period: shown.period,
            range: rangeOf(shown),
            page: first,
            gaps: page,
          }
        : null;
    },
    trend,
    PAGE_SIZE,
    (value: NaviExtension.AssetHistoryResult) => value.gaps,
  );
  const snapshots = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => {
      const shown = points.display();
      return props.canSnapshots && shown
        ? {
            type: "snapshot-history",
            period: "all",
            range: { from: shown.from, to: shown.to },
            page,
            gaps: { offset: 0, limit: 1 },
          }
        : null;
    },
    trend,
    PAGE_SIZE,
    (value: NaviExtension.SnapshotHistoryResult) => value.page,
  );
  const inspection = seriesSelection<Inspection | null>(
    () => points.display()?.period,
    null,
    typeof params.day === "string" ? { day: params.day, key: initial } : null,
  );
  const change = (next: HistoryPeriod, range?: NaviExtension.AssetRange) => {
    inspection.set(null);
    custom.set(range);
    period.set(next);
    state.day.set("");
  };
  const reset = () => {
    if (inspection()) {
      inspection.set(null);
    } else {
      change("month");
    }
  };
  const controls = () => (
    <If when={points.display()}>
      {(data) => <AnalysisPeriod shown={data()} requested={period()} change={change} />}
    </If>
  );
  const historical = () => {
    const data = points.display();
    const day = data && selectedDay(data, inspection())?.day;
    return day && day !== data?.day ? day : "";
  };
  return actionOwner(props, native, () => (
    <Stack gap={16}>
      <If when={modes.length > 1}>
        <Choice
          controlKey="analysis"
          label={tr("资产分析")}
          options={modes}
          value={mode()}
          onChange={(value) => {
            editingTargets.set(false);
            switchMode(value);
          }}
        />
      </If>
      <View style={content.style}>
        <If when={mode() === "allocation"}>
          <QueryContent
            query={allocation}
            render={(data) => (
              <If when={data().allocation}>
                {(allocation) => (
                  <AllocationOverview
                    day={data().day}
                    investments={state.investments}
                    choice={state.dimension}
                    selection={state.slice}
                    historical={historical()}
                    scope={props.scope}
                    data={allocation()}
                    currency={data().currency}
                    editing={editingTargets}
                  />
                )}
              </If>
            )}
          />
        </If>
        <If when={mode() === "performance"}>
          <QueryContent
            query={points}
            render={(data) => (
              <ChangeSources
                state={state}
                historical={historical()}
                reset={reset}
                range={controls}
                custom={rangeOf(data())}
                scope={props.scope}
                active={active()}
                currency={data().currency}
                period={data().period}
                start={data().baseline?.day ?? data().from}
                end={selectedDay(data(), inspection())?.day ?? data().to}
              />
            )}
          />
        </If>
        <If when={mode() === "trend" || !modes.length}>
          <If
            when={props.canEstimated}
            else={
              <StatusBanner
                tone="muted"
                title={tr("需要读取完整资产估算历史权限")}
                detail={tr("请在扩展管理中开启「读取完整资产估算历史」后查看重算趋势与变动来源。")}
              />
            }
          >
            <QueryContent
              query={points}
              render={(data) => (
                <EstimatedHistoryView
                  state={state}
                  range={controls}
                  data={data()}
                  points={points}
                  gaps={gaps}
                  snapshots={snapshots}
                  canSnapshots={props.canSnapshots}
                  scope={props.scope}
                  active={active()}
                  inspection={inspection}
                />
              )}
            />
          </If>
        </If>
      </View>
    </Stack>
  ));
}
