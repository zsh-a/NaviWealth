import { percentTenths } from "naviwealth-sdk/assets/format";
import { displayAmount, formatNativeAmount } from "naviwealth-sdk/assets/money";
import type { AssetPageProps } from "naviwealth-sdk/assets/page-tools";
import { actionOwner, useCommand } from "naviwealth-sdk/assets/page-tools";
import type { Inspection } from "naviwealth-sdk/assets/trend";
import {
  ActionRow,
  Caption,
  HistoryDisclosure,
  InfoRow,
  InteractiveTrend,
  MoneyMetric,
  Section,
  Stack,
  StatusBanner,
} from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import { useInfiniteQuery, usePageGroup } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ContinuousList,
  DesignText,
  FocusBand,
  Hairline,
  QueryContent,
  seriesSelection,
} from "naviwealth-sdk/ui";
import type { JSX, Signal } from "nsh";
import { computed, signal, untracked, View } from "nsh";
import type { AssetPages } from "./continuous";
import { HistoryPage, interval, selectedDay } from "./history";
import { tr } from "./i18n";
import { SnapshotDetailView, SnapshotList, SnapshotRow } from "./net-worth-snapshots";

const EXT = "asset-overview";
const PAGE_SIZE = 8;

type HistoryPeriod = NaviExtension.AssetHistoryPeriod;
function money(minor: string | null): string {
  return minor === null ? "—" : displayAmount(minor, "CNY");
}

function change(minor: string): string {
  return formatNativeAmount(minor, "CNY", true);
}

function pointStatus(point: NaviExtension.PortfolioHistoryPoint): string {
  if (point.net_minor !== null) {
    return formatNativeAmount(point.net_minor, "CNY");
  }
  return point.missing_currencies.length > 0
    ? tr("缺少汇率：%{v}", { v: point.missing_currencies.join(tr("、")) })
    : tr("无法估值");
}

function EstimatedDaily(props: {
  list: AssetPages<NaviExtension.PortfolioHistoryPoint>;
  baseline: string;
  pending: boolean;
}): JSX.Element {
  return (
    <ContinuousList
      items={props.list.items()}
      keyExtractor={(row) => row.day}
      resource={props.list}
      testID="history-points"
      empty={<Caption text={tr("本区间没有每日估值。")} />}
    >
      {(row, index) => (
        <Stack gap={0}>
          {index() > 0 && <Hairline />}
          {row().day <= props.baseline ? (
            <InfoRow
              label={civilDate(row().day, undefined, false, true)}
              subtitle={row().day === props.baseline ? tr("区间起点") : undefined}
              value={pointStatus(row())}
            />
          ) : (
            <ActionRow
              label={civilDate(row().day, undefined, false, true)}
              value={row().net_minor === null ? undefined : pointStatus(row())}
              subtitle={row().net_minor === null ? pointStatus(row()) : undefined}
              id={`history-day-${index()}`}
              accessibilityLabel={tr("查看 %{day} 变化来源 · %{v}", {
                day: row().day,
                v: pointStatus(row()),
              })}
              run={{
                type: "open-page",
                route: "changes",
                params: { from: props.baseline, to: row().day },
              }}
              disabled={props.pending}
            />
          )}
        </Stack>
      )}
    </ContinuousList>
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
  inspection: Signal<Inspection | null>;
  gaps: AssetPages<NaviExtension.AssetHistoryGap>;
  snapshots: AssetPages<NaviExtension.SnapshotSummary>;
  /** Every complete snapshot day in the range, beyond the listed rows. */
  saved: ReadonlySet<string>;
}): JSX.Element {
  type Section = "daily" | "snapshots";
  const open = signal<Section | null>(null);
  const toggle = (section: Section) => open.set(open() === section ? null : section);
  const refreshable = () =>
    props.data.first_record !== null &&
    props.data.period !== "week" &&
    props.data.period !== "month";
  const start = () => props.data.baseline?.day ?? props.data.from;
  const end = () => selectedDay(props.data, props.inspection())?.day;
  const kept = () => props.snapshots.items().find((row) => row.day === end());
  return (
    <HistoryPage
      changePeriod={props.changePeriod}
      data={props.data}
      inspection={props.inspection}
      requested={props.requested}
      resource={props.points}
      saved={props.saved}
    >
      <Stack gap={0}>
        <If when={(end() ?? "") > start()}>
          <ActionRow
            label={tr("变化来源")}
            subtitle={interval(start(), end() ?? start())}
            id="history-breakdown"
            run={{
              type: "open-page",
              route: "changes",
              params: { from: start(), to: end() ?? start() },
            }}
            disabled={props.points.previous()}
          />
        </If>
        <If when={kept()}>
          {(row) => (
            <>
              <Hairline />
              <SnapshotRow row={row()} id="snapshot-current" label={tr("当日留存快照")} />
            </>
          )}
        </If>
      </Stack>
      <EstimatedGaps data={props.data} pending={props.points.previous()} list={props.gaps} />
      <Stack gap={0}>
        <If when={(props.snapshots.total() ?? 0) > 0}>
          <HistoryDisclosure
            title={tr("留存快照")}
            value={String(props.snapshots.total() ?? 0)}
            id="history-snapshots"
            expanded={open() === "snapshots"}
            toggle={() => toggle("snapshots")}
          >
            <SnapshotList list={props.snapshots} />
          </HistoryDisclosure>
          <Hairline />
        </If>
        <HistoryDisclosure
          title={tr("每日估值")}
          value={tr("%{n}/%{total} 天", {
            n: props.data.complete_days,
            total: props.data.points.total,
          })}
          id="history-daily"
          expanded={open() === "daily"}
          toggle={() => toggle("daily")}
        >
          <EstimatedDaily
            list={props.points}
            pending={props.points.previous()}
            baseline={start()}
          />
        </HistoryDisclosure>
        <If when={refreshable()}>
          <Hairline />
          <ActionRow
            label={tr("补全历史行情")}
            subtitle={tr("按当时的持仓、价格和汇率逐日估算；无行情时按成本。")}
            id="history-refresh"
            run={{
              type: "asset-history-action",
              target: { type: "refresh", period: props.data.period },
            }}
            disabled={props.points.previous()}
          />
        </If>
      </Stack>
    </HistoryPage>
  );
}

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

function BreakdownView(props: {
  data: NaviExtension.AssetHistoryBreakdownResult;
  details: AssetPages<NaviExtension.AssetHistoryDetail>;
}): JSX.Element {
  type Kind = NaviExtension.AssetHistoryDetail["kind"];
  const open = signal<Kind | null>(null);
  const performance = signal(false);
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
                  <InfoRow label={row.name} subtitle={subtitle} value={change(row.minor)} />
                ) : (
                  <ActionRow
                    label={row.name}
                    subtitle={subtitle}
                    value={change(row.minor)}
                    id={`breakdown-row-${index}`}
                    run={{
                      type: "asset-history-action",
                      target:
                        row.kind === "holding"
                          ? {
                              type: "open-holding",
                              period: "comparison",
                              end: props.data.to,
                              id: row.id,
                            }
                          : {
                              type: "open-transaction",
                              period: "comparison",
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
    <Stack gap={16}>
      <FocusBand>
        <Caption text={interval(props.data.from, props.data.to)} />
        <If when={props.data.change_minor !== null}>
          <MoneyMetric
            minor={props.data.change_minor}
            currency="CNY"
            scale="display"
            signed={true}
            label={tr("净资产变化")}
            caption={`${money(props.data.start_minor)} → ${money(props.data.end_minor)}`}
          />
        </If>
        <If when={props.data.change_minor === null}>
          <Caption text={`${money(props.data.start_minor)} → ${money(props.data.end_minor)}`} />
        </If>
        <If when={props.data.status === "missing-fx"}>
          <StatusBanner
            tone="caution"
            title={tr("缺少汇率：%{v}", { v: props.data.missing_currencies.join(tr("、")) })}
          />
        </If>
        <If when={props.data.status === "unavailable"}>
          <StatusBanner tone="muted" title={tr("区间估值不完整")} />
        </If>
      </FocusBand>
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
    </Stack>
  );
}

export function ChangesScreen(props: AssetPageProps & { end: string }) {
  const native = useCommand(EXT, props);
  const end = props.end;
  const details = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => ({ type: "asset-history-breakdown", period: "comparison", end, page }),
    () => props.active !== false,
    PAGE_SIZE,
    (value: NaviExtension.AssetHistoryBreakdownResult) => value.details,
  );
  return actionOwner(props, native, () => (
    <QueryContent
      query={details}
      render={(data) => <BreakdownView data={data()} details={details} />}
    />
  ));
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
  props: AssetPageProps & { canEstimated: boolean; canSnapshots: boolean },
): JSX.Element {
  const scope = untracked(() => props.scope);
  const params = scope.type === "feature" ? scope.params : {};
  const native = useCommand(EXT, props);
  const period = signal<HistoryPeriod>(params.from && params.to ? "comparison" : "all");
  const active = () => props.active !== false;
  const first = { offset: 0, limit: PAGE_SIZE };
  // The first envelope owns the chart, period and main list. Secondary
  // pages follow the displayed period, not the still-pending selector.
  const points = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) =>
      props.canEstimated ? { type: "asset-history", period: period(), page, gaps: first } : null,
    active,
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
    active,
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
    active,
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
  return actionOwner(props, native, () => (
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
            changePeriod={period.set}
            data={data()}
            requested={period()}
            points={points}
            gaps={gaps}
            snapshots={snapshots}
            saved={saved()}
            inspection={inspection}
          />
        )}
      />
    </If>
  ));
}
