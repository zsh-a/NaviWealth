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
  ContinuousList,
  DesignText,
  Hairline,
  QueryContent,
  seriesSelection,
} from "naviwealth-sdk/ui";
import type { JSX, Signal } from "nsh";
import { computed, createMotion, effect, signal, untracked, View } from "nsh";
import { AllocationOverview } from "./allocation";
import type { AssetPages } from "./continuous";
import { HistoryPage, interval, periodStart, selectedDay } from "./history";
import { tr } from "./i18n";
import { type AnalysisState, analysisState, ChangeSources } from "./net-worth-changes";
import { SnapshotDetailView, SnapshotRow } from "./net-worth-snapshots";

const EXT = "asset-overview";
const PAGE_SIZE = 8;

type HistoryPeriod = NaviExtension.AssetHistoryPeriod;
function pointStatus(point: NaviExtension.PortfolioHistoryPoint): string {
  if (point.net_minor !== null) {
    return formatNativeAmount(point.net_minor, "CNY");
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
                  value={point ? pointStatus(point) : undefined}
                  disabled={props.points.previous()}
                />
              ) : (
                <InfoRow label={label} value={point ? pointStatus(point) : undefined} />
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
  requested: HistoryPeriod;
  changePeriod: (value: HistoryPeriod) => void;
  points: AssetPages<NaviExtension.PortfolioHistoryPoint>;
  state: AnalysisState;
  inspection: Signal<Inspection | null>;
  gaps: AssetPages<NaviExtension.AssetHistoryGap>;
  snapshots: AssetPages<NaviExtension.SnapshotSummary>;
  /** Every complete snapshot day in the range, beyond the listed rows. */
  saved: ReadonlySet<string>;
  scope: NaviExtension.Scope;
  active: boolean;
}): JSX.Element {
  const daily = props.state.daily;
  const start = () => props.data.baseline?.day ?? props.data.from;
  const end = () => selectedDay(props.data, props.inspection())?.day;
  const kept = () => props.snapshots.items().find((row) => row.day === end());
  // Load the selected snapshot even when its day is beyond the first page.
  effect(() => {
    const { snapshots, saved } = props;
    if (saved.has(end() ?? "") && !kept() && loadable(snapshots)) {
      snapshots.loadMore();
    }
  });
  return (
    <HistoryPage
      changePeriod={props.changePeriod}
      data={props.data}
      inspection={props.inspection}
      requested={props.requested}
      resource={props.points}
    >
      <ChangeSources
        state={props.state}
        scope={props.scope}
        active={props.active}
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
          <DayRecords points={props.points} snapshots={props.snapshots} />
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

/** A range ending today is one of the named ones when it starts like one. */
function openedRange(from: unknown, to: unknown): HistoryPeriod {
  // Opened without a range, both are present but empty.
  if (typeof from !== "string" || typeof to !== "string" || !from || !to) {
    return "all";
  }
  const now = new Date();
  const today = [now.getFullYear(), now.getMonth() + 1, now.getDate()]
    .map((part) => String(part).padStart(2, "0"))
    .join("-");
  const named = ASSET_PERIODS.find((item) => periodStart(item.value, to) === from);
  return (to === today && named?.value) || "comparison";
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
  const state = analysisState();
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
      editingTargets.set(true);
    }
  });
  const period = signal<HistoryPeriod>(openedRange(params.from, params.to));
  const active = () => props.active !== false;
  const first = { offset: 0, limit: PAGE_SIZE };
  const trend = () => active() && mode() === "trend";
  const allocation = useQuery<NaviExtension.PortfolioSummary>(
    EXT,
    () => props.scope,
    () => {
      if (mode() !== "allocation") {
        return null;
      }
      const one = { offset: 0, limit: 1 };
      return { type: "portfolio", accounts: one, holdings: one, debts: one, order: "value" };
    },
    active,
  );
  // The first envelope owns the chart, period and main list. Secondary
  // pages follow the displayed period, not the still-pending selector.
  const points = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) =>
      props.canEstimated ? { type: "asset-history", period: period(), page, gaps: first } : null,
    () => active() && mode() !== "allocation",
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
        ? { type: "asset-history", period: shown.period, page: first, gaps: page }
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
      const shown = points.display()?.period;
      return props.canSnapshots && shown
        ? {
            type: "snapshot-history",
            // A reviewed range has no preset; its snapshots are among them all.
            period: shown === "comparison" || shown === "day" ? "all" : shown,
            page,
            gaps: { offset: 0, limit: 1 },
          }
        : null;
    },
    trend,
    PAGE_SIZE,
    (value: NaviExtension.SnapshotHistoryResult) => value.page,
    () => "snapshots",
  );
  const saved = computed(() => new Set(snapshots.display()?.trend.map((point) => point.day)));
  const inspection = seriesSelection<Inspection | null>(
    () => points.display()?.period,
    null,
    typeof params.day === "string" ? { day: params.day, key: "all" } : null,
  );
  const historical = () => {
    const data = points.display();
    const day = data && selectedDay(data, inspection())?.day;
    return day && day !== data?.latest?.day ? day : "";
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
              <AllocationOverview
                choice={state.dimension}
                selection={state.slice}
                historical={historical()}
                scope={props.scope}
                data={data()}
                editing={editingTargets}
              />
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
                reset={() => inspection.set(null)}
                range={() => (
                  <ChartRange
                    controlKey="history-period"
                    label={tr("期间")}
                    value={period()}
                    options={ASSET_PERIODS}
                    onChange={period.set}
                  />
                )}
                scope={props.scope}
                active={active()}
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
                  changePeriod={period.set}
                  data={data()}
                  requested={period()}
                  points={points}
                  gaps={gaps}
                  snapshots={snapshots}
                  saved={saved()}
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
