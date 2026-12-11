import { formatNativeAmount, minorParts } from "naviwealth-sdk/assets/money";
import type { AssetPageProps } from "naviwealth-sdk/assets/page-tools";
import { actionOwner, object, QueryView, useCommand } from "naviwealth-sdk/assets/page-tools";
import {
  ActionRow,
  ASSET_PERIODS,
  Caption,
  Choice,
  Facts,
  InlineBack,
  InteractiveTrend,
  MoneyMetric,
  Section,
  Stack,
  StatusBanner,
} from "naviwealth-sdk/assets/ui";
import { useInfiniteQuery, useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, DesignText, Hairline, InfiniteContent } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { batch, computed, effect, signal, untracked, View } from "nsh";
import type { ListRef } from "nsh/types";
import type { AssetPages } from "./continuous";
import { tr } from "./i18n";
import {
  SNAPSHOT_PERIODS,
  SnapshotDetailView,
  SnapshotHistoryView,
  type SnapshotPeriod,
} from "./net-worth-snapshots";

const EXT = "asset-overview";
const PAGE_SIZE = 8;

type HistoryPeriod = NaviExtension.AssetHistoryPeriod;
type HistoryMode = "estimated" | "snapshots";

const MODE_OPTIONS: readonly { value: HistoryMode; label: string }[] = [
  { value: "estimated", label: tr("估算历史") },
  { value: "snapshots", label: tr("留存快照") },
];

function money(minor: string | null): string {
  return minor === null ? "—" : formatNativeAmount(minor, "CNY");
}

function change(minor: string): string {
  const { sign, decimal } = minorParts(minor);
  return `CNY ${BigInt(minor) > 0n ? "+" : sign}${decimal}`;
}

function chartValue(minor: string | null): number | null {
  if (minor === null) {
    return null;
  }
  const exact = BigInt(minor);
  const limit = 100_000_000_000_000n;
  if (exact < -limit || exact > limit) {
    return null;
  }
  const value = Number(exact) / 100;
  return BigInt(Math.round(value * 100)) === exact ? value : null;
}

function pointStatus(point: NaviExtension.PortfolioHistoryPoint): string {
  if (point.net_minor !== null) {
    return money(point.net_minor);
  }
  return point.missing_currencies.length > 0
    ? tr("缺少汇率：%{v}", { v: point.missing_currencies.join(tr("、")) })
    : tr("无法估值");
}

function EstimatedTrend(props: {
  data: NaviExtension.AssetHistoryResult;
  comparison: boolean;
  requested: HistoryPeriod;
  pending: boolean;
}): JSX.Element {
  const inspected = signal<{ period: HistoryPeriod; day: string } | null>(null);
  const displayedPeriod = computed(() => props.data.period);
  let priorPeriod = untracked(displayedPeriod);
  effect(() => {
    const period = displayedPeriod();
    if (period !== priorPeriod) {
      priorPeriod = period;
      inspected.set(null);
    }
  });
  const options = props.comparison
    ? [...ASSET_PERIODS, { value: "comparison", label: tr("本次对比"), shortLabel: tr("本期") }]
    : ASSET_PERIODS;
  const complete = computed(() =>
    props.data.trend.map(({ day, net_minor }) => ({
      day,
      value: chartValue(net_minor),
      amount: net_minor === null ? null : money(net_minor),
    })),
  );
  const safe = computed(() => complete().every((point) => point.value !== null));
  const chartPoints = computed(() => (safe() && complete().length >= 2 ? complete() : []));
  const selectedDay = () => {
    const selection = inspected();
    return priorPeriod === displayedPeriod() &&
      selection?.period === displayedPeriod() &&
      complete().some((point) => point.day === selection.day)
      ? selection.day
      : props.data.latest?.day;
  };
  const chartStatus = () =>
    !safe()
      ? tr("金额超出图表的安全精度，原始金额见每日记录。")
      : complete().length < 2
        ? tr("完整估值不足，暂无法绘制趋势。")
        : null;
  return (
    <Stack gap={10}>
      <View style={{ minHeight: 60 }}>
        {() =>
          props.data.latest !== null ? (
            <MoneyMetric
              minor={props.data.latest.net_minor}
              currency="CNY"
              scale="display"
              caption={`${props.data.latest.day} · ${props.data.latest.net_minor === null ? pointStatus(props.data.latest) : tr("期末估算净资产")}`}
            />
          ) : (
            <Caption text={tr("本区间没有账本历史。")} />
          )
        }
      </View>
      <View style={{ minHeight: 20 }}>
        <Caption
          text={
            props.data.latest === null
              ? "—"
              : props.data.change_minor === null || props.data.baseline === null
                ? tr("期初或期末估值不完整，无法计算变化。")
                : tr("较 %{day}：%{v}", {
                    day: props.data.baseline.day,
                    v: change(props.data.change_minor),
                  })
          }
        />
      </View>
      <InteractiveTrend
        label={tr("资产估算趋势")}
        points={chartPoints()}
        status={chartStatus()}
        selectionKey={props.data.period}
        onSelectionChange={(day) => inspected.set({ period: props.data.period, day })}
        compact={true}
        sparse={true}
        connect_observed={true}
      />
      <Choice
        controlKey="history-period"
        label={tr("期间")}
        value={props.requested}
        options={options}
      />
      <View
        style={{
          flexDirection: "row",
          flexWrap: "wrap",
          justifyContent: "space-between",
          alignItems: "baseline",
          gap: 6,
        }}
      >
        <Caption text={`${props.data.from} — ${props.data.to}`} />
        <Caption
          text={tr("%{complete_days}/%{total} 日完整%{v}", {
            complete_days: props.data.complete_days,
            total: props.data.points.total,
            v: props.pending ? tr(" · 上次结果") : "",
          })}
        />
      </View>
      <If when={props.data.complete_days > props.data.trend.length}>
        <Caption
          text={tr("图表取 %{length} 个代表日期（含首末）。", { length: props.data.trend.length })}
        />
      </If>
      <Stack gap={0}>
        <If when={props.data.latest !== null}>
          <Hairline />
          <ActionRow
            label={tr("查看区间变化来源")}
            subtitle={selectedDay()}
            action="history-breakdown"
            payload={{ end: selectedDay() ?? "" }}
            disabled={props.pending}
          />
        </If>
        <If
          when={
            props.data.first_record !== null &&
            props.data.period !== "week" &&
            props.data.period !== "month"
          }
        >
          <Hairline />
          <ActionRow
            label={tr("请求此区间历史行情")}
            action="history-refresh"
            disabled={props.pending}
          />
        </If>
      </Stack>
    </Stack>
  );
}

function EstimatedDaily(props: {
  list: AssetPages<NaviExtension.PortfolioHistoryPoint>;
  listRef: (node: ListRef) => void;
  pending: boolean;
}): JSX.Element {
  return (
    <Section title={tr("每日估值")}>
      {props.pending ? (
        <Caption text={tr("正在读取所选期间…")} />
      ) : (
        <ContinuousList
          items={props.list.items()}
          keyExtractor={(row) => row.day}
          resource={props.list}
          testID="history-points"
          ref={props.listRef}
          empty={<Caption text={tr("本区间没有每日估值。")} />}
        >
          {(row, index) => (
            <Stack gap={0}>
              {index() > 0 && <Hairline />}
              <ActionRow
                label={row().day}
                value={row().net_minor === null ? undefined : pointStatus(row())}
                subtitle={row().net_minor === null ? pointStatus(row()) : undefined}
                action={`history-day-${index()}`}
                accessibilityLabel={tr("查看 %{day} 变化来源 · %{v}", {
                  day: row().day,
                  v: pointStatus(row()),
                })}
                payload={{ end: row().day }}
                disabled={props.pending}
              />
            </Stack>
          )}
        </ContinuousList>
      )}
    </Section>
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
        {props.pending ? (
          <Caption text={tr("正在读取所选期间…")} />
        ) : (
          <ContinuousList
            items={props.list.items()}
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
                      subtitle={`${gap().from}${gap().from === gap().to ? "" : ` — ${gap().to}`}`}
                      action={`history-gap-${index()}`}
                      payload={{ currency: gap().currency, from: gap().from, to: gap().to }}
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
                      <Caption
                        text={`${gap().from}${gap().from === gap().to ? "" : ` — ${gap().to}`}`}
                      />
                    </View>
                  )}
                </>
              );
            }}
          </ContinuousList>
        )}
      </Section>
    </If>
  );
}

function EstimatedHistoryView(props: {
  data: NaviExtension.AssetHistoryResult;
  comparison: boolean;
  requested: HistoryPeriod;
  pending: boolean;
  points: AssetPages<NaviExtension.PortfolioHistoryPoint>;
  listRef: (node: ListRef) => void;
  gaps: AssetPages<NaviExtension.AssetHistoryGap>;
}): JSX.Element {
  return (
    <Stack testID="native-asset-history" gap={20}>
      <EstimatedTrend
        data={props.data}
        comparison={props.comparison}
        requested={props.requested}
        pending={props.pending}
      />
      <EstimatedGaps data={props.data} pending={props.pending} list={props.gaps} />
      <Hairline />
      <EstimatedDaily list={props.points} pending={props.pending} listRef={props.listRef} />
      <Hairline />
      <Section title={tr("估值依据")}>
        <Caption
          text={tr(
            "按历史账本、持仓、价格和汇率逐日重算；无行情时按成本估值。切至「留存快照」可查看当时实际留存记录。",
          )}
        />
      </Section>
    </Stack>
  );
}

function BreakdownView(props: {
  data: NaviExtension.AssetHistoryBreakdownResult;
  pending: boolean;
  details: AssetPages<NaviExtension.AssetHistoryDetail>;
}): JSX.Element {
  const contributions = () => {
    const value = props.data.contributions;
    return value === null
      ? []
      : [
          { title: tr("收入"), value: change(value.income_minor) },
          { title: tr("支出"), value: change(value.spending_minor) },
          { title: tr("投资收益"), value: change(value.investment_minor) },
          { title: tr("期初录入"), value: change(value.openings_minor) },
          { title: tr("余额调整"), value: change(value.adjustments_minor) },
          { title: tr("汇率"), value: change(value.exchange_minor) },
        ];
  };
  return (
    <Stack gap={16}>
      <InlineBack label={tr("返回净资产历史")} action="breakdown-back" />
      <Section title={tr("资产变化来源")}>
        <Caption text={`${props.data.from} — ${props.data.to}`} />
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
        <If when={props.data.status === "opening"}>
          <Caption text={tr("起始估值")} />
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
        <If when={props.data.contributions !== null}>
          <Facts items={contributions()} />
        </If>
      </Section>
      <If when={props.data.details.total > 0}>
        <Hairline />
        <Section title={tr("变化明细")}>
          <ContinuousList
            items={props.details.items()}
            keyExtractor={(row, index) =>
              row.id === null
                ? `${row.kind}:${row.name}:${row.day}:${index}`
                : `${row.kind}:${row.id}`
            }
            resource={props.details}
            testID="breakdown"
          >
            {(row, index) => (
              <>
                <If when={index() > 0}>
                  <Hairline />
                </If>
                {row().id !== null ? (
                  <ActionRow
                    label={row().name}
                    subtitle={row().day ?? undefined}
                    value={change(row().minor)}
                    action={`breakdown-row-${index()}`}
                    payload={{ kind: row().kind, id: row().id, day: row().day }}
                    disabled={props.pending}
                  />
                ) : (
                  <Facts
                    items={[
                      {
                        title: row().name,
                        sub: row().day ?? undefined,
                        value: change(row().minor),
                      },
                    ]}
                  />
                )}
              </>
            )}
          </ContinuousList>
        </Section>
      </If>
    </Stack>
  );
}

export function NetWorthHistoryScreen(
  props: AssetPageProps & {
    initialMode: HistoryMode;
    canEstimated: boolean;
    canSnapshots: boolean;
  },
): JSX.Element {
  const scope = untracked(() => props.scope);
  const comparison =
    scope.type === "feature" &&
    typeof scope.params.from === "string" &&
    typeof scope.params.to === "string" &&
    scope.params.from !== "" &&
    scope.params.to !== "";
  const mode = signal<HistoryMode>(props.initialMode);
  const native = useCommand(EXT, props);

  // Estimated history state
  const period = signal<HistoryPeriod>(comparison ? "comparison" : "all");
  const end = signal<string | null>(null);

  // Recorded snapshots state
  const snapshotPeriod = signal<SnapshotPeriod>("month");
  const selectedSnapshot = signal<string | null>(null);
  const active = () => props.active !== false;
  const first = { offset: 0, limit: PAGE_SIZE };
  const estimatedActive = () => active() && mode() === "estimated" && end() === null;
  const snapshotActive = () => active() && mode() === "snapshots" && selectedSnapshot() === null;
  const estimatedRequest = (
    kind: "points" | "gaps",
    page: NaviExtension.PageRequest,
  ): NaviExtension.Query | null =>
    props.canEstimated && mode() === "estimated"
      ? {
          type: "asset-history",
          period: period(),
          page: kind === "points" ? page : first,
          gaps: kind === "gaps" ? page : first,
        }
      : null;
  const estimatedQuery = useQuery<NaviExtension.AssetHistoryResult>(
    EXT,
    () => props.scope,
    () => estimatedRequest("points", first),
    estimatedActive,
    () => "history",
  );
  const points = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => estimatedRequest("points", page),
    estimatedActive,
    PAGE_SIZE,
    (value: NaviExtension.AssetHistoryResult) => value.points,
  );
  const gaps = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => estimatedRequest("gaps", page),
    estimatedActive,
    PAGE_SIZE,
    (value: NaviExtension.AssetHistoryResult) => value.gaps,
  );
  const breakdownQuery = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => {
      const selectedEnd = end();
      return props.canEstimated && mode() === "estimated" && selectedEnd !== null
        ? { type: "asset-history-breakdown", period: period(), end: selectedEnd, page }
        : null;
    },
    active,
    PAGE_SIZE,
    (value: NaviExtension.AssetHistoryBreakdownResult) => value.details,
  );

  const snapshotRequest = (
    kind: "page" | "gaps",
    page: NaviExtension.PageRequest,
  ): NaviExtension.Query | null =>
    props.canSnapshots && mode() === "snapshots"
      ? {
          type: "snapshot-history",
          period: snapshotPeriod(),
          page: kind === "page" ? page : first,
          gaps: kind === "gaps" ? page : first,
        }
      : null;
  const snapshotQuery = useQuery<NaviExtension.SnapshotHistoryResult>(
    EXT,
    () => props.scope,
    () => snapshotRequest("page", first),
    snapshotActive,
    () => "snapshots",
  );
  const snapshots = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => snapshotRequest("page", page),
    snapshotActive,
    PAGE_SIZE,
    (value: NaviExtension.SnapshotHistoryResult) => value.page,
  );
  const snapshotGaps = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => snapshotRequest("gaps", page),
    snapshotActive,
    PAGE_SIZE,
    (value: NaviExtension.SnapshotHistoryResult) => value.gaps,
  );
  const snapshotDetailRequest = (
    kind: "balances" | "holdings",
    page: NaviExtension.PageRequest,
  ): NaviExtension.Query | null => {
    const snapshot = selectedSnapshot();
    return props.canSnapshots && mode() === "snapshots" && snapshot !== null
      ? {
          type: "snapshot-detail",
          id: snapshot,
          balances: kind === "balances" ? page : first,
          holdings: kind === "holdings" ? page : first,
        }
      : null;
  };
  const snapshotBalances = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => snapshotDetailRequest("balances", page),
    active,
    PAGE_SIZE,
    (value: NaviExtension.SnapshotDetailResult) => value.balances,
  );
  const snapshotHoldings = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => snapshotDetailRequest("holdings", page),
    active,
    PAGE_SIZE,
    (value: NaviExtension.SnapshotDetailResult) => value.holdings,
  );

  // Inline drill-downs unmount their source list. Retain the selected row's
  // stable identity and reveal it when Back mounts that same list again.
  let restorePoint: string | null = null;
  let restoreSnapshot: string | null = null;
  function restorePoints(node: ListRef) {
    const target = restorePoint;
    if (target === null) {
      return;
    }
    const index = points.items().findIndex((row) => row.day === target);
    restorePoint = null;
    if (index >= 0) {
      node.scrollToIndex({ index, animated: false, viewPosition: 0.5 });
    }
  }
  function restoreSnapshots(node: ListRef) {
    const target = restoreSnapshot;
    if (target === null) {
      return;
    }
    const index = snapshots.items().findIndex((row) => row.id === target);
    restoreSnapshot = null;
    if (index >= 0) {
      node.scrollToIndex({ index, animated: false, viewPosition: 0.5 });
    }
  }

  function runHistoryAction(target: NaviExtension.AssetHistoryAction) {
    native.run({ type: "asset-history-action", target });
  }

  function action(name: string, payload?: NaviExtension.Json) {
    if (name === "net-worth-mode") {
      if (payload === "estimated" || payload === "snapshots") {
        batch(() => {
          restorePoint = null;
          restoreSnapshot = null;
          mode.set(payload);
          end.set(null);
          selectedSnapshot.set(null);
        });
      }
      return;
    }
    const data = object(payload);
    if (mode() === "estimated") {
      if (
        name !== "history-period" &&
        name !== "breakdown-back" &&
        !(end() === null ? estimatedQuery.data() : breakdownQuery.first())
      ) {
        return;
      }
      switch (name) {
        case "history-period": {
          const next =
            ASSET_PERIODS.find((item) => item.value === payload)?.value ??
            (comparison && payload === "comparison" ? "comparison" : undefined);
          if (next) {
            batch(() => {
              restorePoint = null;
              period.set(next);
              end.set(null);
            });
          }
          return;
        }
        case "history-refresh":
          runHistoryAction({ type: "refresh", period: period() });
          return;
        case "breakdown-back":
          end.set(null);
          return;
      }
      if (
        (name === "history-breakdown" || /^history-day-\d+$/.test(name)) &&
        typeof data.end === "string"
      ) {
        batch(() => {
          restorePoint = name !== "history-breakdown" ? (data.end as string) : null;
          end.set(data.end as string);
        });
      } else if (
        /^history-gap-\d+$/.test(name) &&
        typeof data.currency === "string" &&
        typeof data.from === "string" &&
        typeof data.to === "string"
      ) {
        runHistoryAction({
          type: "historical-rate",
          period: period(),
          currency: data.currency,
          from: data.from,
          to: data.to,
        });
      } else if (/^breakdown-row-\d+$/.test(name) && typeof data.id === "string") {
        const selectedEnd = end();
        if (selectedEnd === null) {
          return;
        }
        if (data.kind === "holding") {
          runHistoryAction({
            type: "open-holding",
            period: period(),
            end: selectedEnd,
            id: data.id,
          });
        } else if (typeof data.day === "string") {
          runHistoryAction({
            type: "open-transaction",
            period: period(),
            end: selectedEnd,
            id: data.id,
            day: data.day,
          });
        }
      }
      return;
    }

    // Snapshots mode
    if (
      name !== "snapshot-period" &&
      name !== "snapshot-back" &&
      !(selectedSnapshot() === null ? snapshotQuery.data() : snapshotBalances.first())
    ) {
      return;
    }
    switch (name) {
      case "snapshot-period": {
        const next = SNAPSHOT_PERIODS.find((item) => item.value === payload)?.value;
        if (next) {
          batch(() => {
            restoreSnapshot = null;
            snapshotPeriod.set(next);
            selectedSnapshot.set(null);
          });
        }
        return;
      }
      case "snapshot-back":
        selectedSnapshot.set(null);
        return;
    }
    if (/^snapshot-\d+$/.test(name) && typeof data.id === "string") {
      batch(() => {
        restoreSnapshot = data.id as string;
        selectedSnapshot.set(data.id as string);
      });
    }
  }

  const inSubView = () =>
    (mode() === "estimated" && end() !== null) ||
    (mode() === "snapshots" && selectedSnapshot() !== null);

  return actionOwner(props, native.error, action, () => (
    <Stack gap={16}>
      <If when={!inSubView()}>
        <Choice
          controlKey="net-worth-mode"
          label={tr("历史口径")}
          value={mode()}
          options={MODE_OPTIONS}
        />
      </If>
      <If when={mode() === "estimated"}>
        <If when={!props.canEstimated}>
          <StatusBanner
            tone="muted"
            title={tr("需要读取完整资产估算历史权限")}
            detail={tr("请在扩展管理中开启「读取完整资产估算历史」后查看重算趋势与变动来源。")}
          />
        </If>
        <If when={props.canEstimated && end() === null}>
          <QueryView
            query={estimatedQuery}
            render={(data) => (
              <EstimatedHistoryView
                data={data()}
                comparison={comparison}
                requested={period()}
                pending={estimatedQuery.previous()}
                points={points}
                gaps={gaps}
                listRef={restorePoints}
              />
            )}
          />
        </If>
        <If when={props.canEstimated && end() !== null}>
          <InfiniteContent
            query={breakdownQuery}
            render={(data) => (
              <BreakdownView data={data()} pending={false} details={breakdownQuery} />
            )}
          />
        </If>
      </If>
      <If when={mode() === "snapshots"}>
        <If when={!props.canSnapshots}>
          <StatusBanner
            tone="muted"
            title={tr("需要读取净值快照权限")}
            detail={tr("请在扩展管理中开启「读取净值快照」后查看原始留存记录。")}
          />
        </If>
        <If when={props.canSnapshots && selectedSnapshot() === null}>
          <QueryView
            query={snapshotQuery}
            render={(data) => (
              <SnapshotHistoryView
                data={data()}
                requested={snapshotPeriod()}
                pending={snapshotQuery.previous()}
                snapshots={snapshots}
                gaps={snapshotGaps}
                listRef={restoreSnapshots}
              />
            )}
          />
        </If>
        <If when={props.canSnapshots && selectedSnapshot() !== null}>
          <InfiniteContent
            query={snapshotBalances}
            render={(data) => (
              <SnapshotDetailView
                data={data()}
                balances={snapshotBalances}
                holdings={snapshotHoldings}
              />
            )}
          />
        </If>
      </If>
    </Stack>
  ));
}
