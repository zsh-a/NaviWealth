import { formatNativeAmount, minorParts } from "naviwealth-sdk/assets/money";
import type { AssetPageProps } from "naviwealth-sdk/assets/page-tools";
import {
  actionOwner,
  clamp,
  object,
  offset,
  QueryView,
  useCommand,
} from "naviwealth-sdk/assets/page-tools";
import {
  ActionRow,
  ASSET_PERIODS,
  Caption,
  Choice,
  Facts,
  InlineBack,
  InteractiveTrend,
  MoneyMetric,
  Pager,
  Section,
  Stack,
  StatusBanner,
} from "naviwealth-sdk/assets/ui";
import { useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, Hairline } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { batch, computed, effect, signal, untracked, View } from "nsh";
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
  { value: "estimated", label: "估算历史" },
  { value: "snapshots", label: "留存快照" },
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
    ? `缺少汇率：${point.missing_currencies.join("、")}`
    : "无法估值";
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
    ? [...ASSET_PERIODS, { value: "comparison", label: "本次对比", shortLabel: "本期" }]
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
      ? "金额超出图表的安全精度，原始金额见每日记录。"
      : complete().length < 2
        ? "完整估值不足，暂无法绘制趋势。"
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
              caption={`${props.data.latest.day} · ${props.data.latest.net_minor === null ? pointStatus(props.data.latest) : "期末估算净资产"}`}
            />
          ) : (
            <Caption text="本区间没有账本历史。" />
          )
        }
      </View>
      <View style={{ minHeight: 20 }}>
        <Caption
          text={
            props.data.latest === null
              ? "—"
              : props.data.change_minor === null || props.data.baseline === null
                ? "期初或期末估值不完整，无法计算变化。"
                : `较 ${props.data.baseline.day}：${change(props.data.change_minor)}`
          }
        />
      </View>
      <InteractiveTrend
        label="资产估算趋势"
        points={chartPoints()}
        status={chartStatus()}
        selectionKey={props.data.period}
        onSelectionChange={(day) => inspected.set({ period: props.data.period, day })}
        compact={true}
        sparse={true}
        connect_observed={true}
      />
      <Choice controlKey="history-period" label="期间" value={props.requested} options={options} />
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
          text={`${props.data.complete_days}/${props.data.points.total} 日完整${props.pending ? " · 上次结果" : ""}`}
        />
      </View>
      <If when={props.data.complete_days > props.data.trend.length}>
        <Caption text={`图表取 ${props.data.trend.length} 个代表日期（含首末）。`} />
      </If>
      <Stack gap={0}>
        <If when={props.data.latest !== null}>
          <Hairline />
          <ActionRow
            label="查看区间变化来源"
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
          <ActionRow label="请求此区间历史行情" action="history-refresh" disabled={props.pending} />
        </If>
      </Stack>
    </Stack>
  );
}

function EstimatedDaily(props: {
  data: NaviExtension.AssetHistoryResult;
  pending: boolean;
}): JSX.Element {
  return (
    <Section title="每日估值">
      <Stack gap={0}>
        {props.data.points.items.map((row, index) => (
          <>
            <If when={index > 0}>
              <Hairline />
            </If>
            <ActionRow
              label={row.day}
              value={row.net_minor === null ? undefined : pointStatus(row)}
              subtitle={row.net_minor === null ? pointStatus(row) : undefined}
              action={`history-day-${index}`}
              accessibilityLabel={`查看 ${row.day} 变化来源 · ${pointStatus(row)}`}
              payload={{ end: row.day }}
              disabled={props.pending}
            />
          </>
        ))}
      </Stack>
      <Pager
        page={props.data.points}
        prefix="history-points"
        noun="日估值"
        disabled={props.pending}
      />
    </Section>
  );
}

function EstimatedGaps(props: {
  data: NaviExtension.AssetHistoryResult;
  pending: boolean;
}): JSX.Element {
  return (
    <If when={props.data.gaps.total > 0}>
      <Section title="估值缺失区间">
        <Stack gap={0}>
          {props.data.gaps.items.map((gap, index) => (
            <>
              <If when={index > 0}>
                <Hairline />
              </If>
              {gap.currency !== null ? (
                <ActionRow
                  label={`缺少 ${gap.currency} 汇率`}
                  subtitle={`${gap.from}${gap.from === gap.to ? "" : ` — ${gap.to}`}`}
                  action={`history-gap-${index}`}
                  payload={{ currency: gap.currency, from: gap.from, to: gap.to }}
                  disabled={props.pending}
                />
              ) : (
                <View
                  style={{ minHeight: 48, paddingVertical: 8, justifyContent: "center", gap: 4 }}
                >
                  <DesignText variant="body" tone="caution">
                    无法估值
                  </DesignText>
                  <Caption text={`${gap.from}${gap.from === gap.to ? "" : ` — ${gap.to}`}`} />
                </View>
              )}
            </>
          ))}
        </Stack>
        <Pager
          page={props.data.gaps}
          prefix="history-gaps"
          noun="缺失区间"
          disabled={props.pending}
        />
      </Section>
    </If>
  );
}

function EstimatedHistoryView(props: {
  data: NaviExtension.AssetHistoryResult;
  comparison: boolean;
  requested: HistoryPeriod;
  pending: boolean;
}): JSX.Element {
  return (
    <Stack testID="native-asset-history" gap={20}>
      <EstimatedTrend
        data={props.data}
        comparison={props.comparison}
        requested={props.requested}
        pending={props.pending}
      />
      <EstimatedGaps data={props.data} pending={props.pending} />
      <Hairline />
      <EstimatedDaily data={props.data} pending={props.pending} />
      <Hairline />
      <Section title="估值依据">
        <Caption text="按历史账本、持仓、价格和汇率逐日重算；无行情时按成本估值。切至「留存快照」可查看当时实际留存记录。" />
      </Section>
    </Stack>
  );
}

function BreakdownView(props: {
  data: NaviExtension.AssetHistoryBreakdownResult;
  pending: boolean;
}): JSX.Element {
  const contributions = () => {
    const value = props.data.contributions;
    return value === null
      ? []
      : [
          { title: "收入", value: change(value.income_minor) },
          { title: "支出", value: change(value.spending_minor) },
          { title: "投资收益", value: change(value.investment_minor) },
          { title: "期初录入", value: change(value.openings_minor) },
          { title: "余额调整", value: change(value.adjustments_minor) },
          { title: "汇率", value: change(value.exchange_minor) },
        ];
  };
  return (
    <Stack gap={16}>
      <InlineBack label="返回净资产历史" action="breakdown-back" />
      <Section title="资产变化来源">
        <Caption text={`${props.data.from} — ${props.data.to}`} />
        <If when={props.data.change_minor !== null}>
          <MoneyMetric
            minor={props.data.change_minor}
            currency="CNY"
            scale="display"
            signed={true}
            label="净资产变化"
            caption={`${money(props.data.start_minor)} → ${money(props.data.end_minor)}`}
          />
        </If>
        <If when={props.data.change_minor === null}>
          <Caption text={`${money(props.data.start_minor)} → ${money(props.data.end_minor)}`} />
        </If>
        <If when={props.data.status === "opening"}>
          <Caption text="起始估值" />
        </If>
        <If when={props.data.status === "missing-fx"}>
          <StatusBanner
            tone="caution"
            title={`缺少汇率：${props.data.missing_currencies.join("、")}`}
          />
        </If>
        <If when={props.data.status === "unavailable"}>
          <StatusBanner tone="muted" title="区间估值不完整" />
        </If>
        <If when={props.data.contributions !== null}>
          <Facts items={contributions()} />
        </If>
      </Section>
      <If when={props.data.details.total > 0}>
        <Hairline />
        <Section title="变化明细">
          <Stack gap={0}>
            {props.data.details.items.map((row, index) => (
              <>
                <If when={index > 0}>
                  <Hairline />
                </If>
                {row.id !== null ? (
                  <ActionRow
                    label={row.name}
                    subtitle={row.day ?? undefined}
                    value={change(row.minor)}
                    action={`breakdown-row-${index}`}
                    payload={{ kind: row.kind, id: row.id, day: row.day }}
                    disabled={props.pending}
                  />
                ) : (
                  <Facts
                    items={[
                      { title: row.name, sub: row.day ?? undefined, value: change(row.minor) },
                    ]}
                  />
                )}
              </>
            ))}
          </Stack>
          <Pager
            page={props.data.details}
            prefix="breakdown"
            noun="项明细"
            disabled={props.pending}
          />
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
  const points = signal(0);
  const gaps = signal(0);
  const at = signal(0);
  const end = signal<string | null>(null);

  // Recorded snapshots state
  const snapshotPeriod = signal<SnapshotPeriod>("month");
  const snapshotOffset = signal(0);
  const snapshotGaps = signal(0);
  const selectedSnapshot = signal<string | null>(null);
  const snapshotBalances = signal(0);
  const snapshotHoldings = signal(0);

  const estimatedQuery = useQuery<NaviExtension.AssetHistoryResult>(
    EXT,
    () => props.scope,
    () =>
      props.canEstimated && mode() === "estimated"
        ? {
            type: "asset-history",
            period: period(),
            page: { offset: points(), limit: PAGE_SIZE },
            gaps: { offset: gaps(), limit: PAGE_SIZE },
          }
        : null,
    () => props.active !== false && mode() === "estimated" && end() === null,
    () => "history",
  );
  const breakdownQuery = useQuery<NaviExtension.AssetHistoryBreakdownResult>(
    EXT,
    () => props.scope,
    () => {
      const selectedEnd = end();
      return !props.canEstimated || mode() !== "estimated" || selectedEnd === null
        ? null
        : {
            type: "asset-history-breakdown",
            period: period(),
            end: selectedEnd,
            page: { offset: at(), limit: PAGE_SIZE },
          };
    },
    () => props.active !== false && mode() === "estimated",
    () => JSON.stringify([period(), end()]),
  );

  const snapshotQuery = useQuery<NaviExtension.SnapshotHistoryResult>(
    EXT,
    () => props.scope,
    () =>
      props.canSnapshots && mode() === "snapshots"
        ? {
            type: "snapshot-history",
            period: snapshotPeriod(),
            page: { offset: snapshotOffset(), limit: PAGE_SIZE },
            gaps: { offset: snapshotGaps(), limit: PAGE_SIZE },
          }
        : null,
    () => props.active !== false && mode() === "snapshots" && selectedSnapshot() === null,
    () => "snapshots",
  );
  const snapshotDetailQuery = useQuery<NaviExtension.SnapshotDetailResult>(
    EXT,
    () => props.scope,
    () => {
      const snapshot = selectedSnapshot();
      return !props.canSnapshots || mode() !== "snapshots" || snapshot === null
        ? null
        : {
            type: "snapshot-detail",
            id: snapshot,
            balances: { offset: snapshotBalances(), limit: PAGE_SIZE },
            holdings: { offset: snapshotHoldings(), limit: PAGE_SIZE },
          };
    },
    () => props.active !== false && mode() === "snapshots",
    () => selectedSnapshot() ?? "",
  );

  clamp(estimatedQuery.data, (data) => data.points, points);
  clamp(estimatedQuery.data, (data) => data.gaps, gaps);
  clamp(breakdownQuery.data, (data) => data.details, at);
  clamp(snapshotQuery.data, (data) => data.page, snapshotOffset);
  clamp(snapshotQuery.data, (data) => data.gaps, snapshotGaps);
  clamp(snapshotDetailQuery.data, (data) => data.balances, snapshotBalances);
  clamp(snapshotDetailQuery.data, (data) => data.holdings, snapshotHoldings);

  function runHistoryAction(target: NaviExtension.AssetHistoryAction) {
    native.run({ type: "asset-history-action", target });
  }

  function action(name: string, payload?: NaviExtension.Json) {
    if (name === "net-worth-mode") {
      if (payload === "estimated" || payload === "snapshots") {
        batch(() => {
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
        !(end() === null ? estimatedQuery.data() : breakdownQuery.data())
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
              period.set(next);
              points.set(0);
              gaps.set(0);
              end.set(null);
              at.set(0);
            });
          }
          return;
        }
        case "history-refresh":
          runHistoryAction({ type: "refresh", period: period() });
          return;
        case "history-points-prev":
        case "history-points-next":
          points.set(offset(data.offset));
          return;
        case "history-gaps-prev":
        case "history-gaps-next":
          gaps.set(offset(data.offset));
          return;
        case "breakdown-back":
          end.set(null);
          return;
        case "breakdown-prev":
        case "breakdown-next":
          at.set(offset(data.offset));
          return;
      }
      if (
        (name === "history-breakdown" || /^history-day-\d+$/.test(name)) &&
        typeof data.end === "string"
      ) {
        batch(() => {
          end.set(data.end as string);
          at.set(0);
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
      !(selectedSnapshot() === null ? snapshotQuery.data() : snapshotDetailQuery.data())
    ) {
      return;
    }
    switch (name) {
      case "snapshot-period": {
        const next = SNAPSHOT_PERIODS.find((item) => item.value === payload)?.value;
        if (next) {
          batch(() => {
            snapshotPeriod.set(next);
            snapshotOffset.set(0);
            snapshotGaps.set(0);
            selectedSnapshot.set(null);
          });
        }
        return;
      }
      case "snapshots-prev":
      case "snapshots-next":
        snapshotOffset.set(offset(data.offset));
        return;
      case "gaps-prev":
      case "gaps-next":
        snapshotGaps.set(offset(data.offset));
        return;
      case "snapshot-back":
        selectedSnapshot.set(null);
        return;
      case "balances-prev":
      case "balances-next":
        snapshotBalances.set(offset(data.offset));
        return;
      case "holdings-prev":
      case "holdings-next":
        snapshotHoldings.set(offset(data.offset));
        return;
    }
    if (/^snapshot-\d+$/.test(name) && typeof data.id === "string") {
      batch(() => {
        selectedSnapshot.set(data.id as string);
        snapshotBalances.set(0);
        snapshotHoldings.set(0);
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
          label="历史口径"
          value={mode()}
          options={MODE_OPTIONS}
        />
      </If>
      <If when={mode() === "estimated"}>
        <If when={!props.canEstimated}>
          <StatusBanner
            tone="muted"
            title="需要读取完整资产估算历史权限"
            detail="请在扩展管理中开启「读取完整资产估算历史」后查看重算趋势与变动来源。"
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
              />
            )}
          />
        </If>
        <If when={props.canEstimated && end() !== null}>
          <QueryView
            query={breakdownQuery}
            render={(data) => <BreakdownView data={data()} pending={breakdownQuery.previous()} />}
          />
        </If>
      </If>
      <If when={mode() === "snapshots"}>
        <If when={!props.canSnapshots}>
          <StatusBanner
            tone="muted"
            title="需要读取净值快照权限"
            detail="请在扩展管理中开启「读取净值快照」后查看原始留存记录。"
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
              />
            )}
          />
        </If>
        <If when={props.canSnapshots && selectedSnapshot() !== null}>
          <QueryView
            query={snapshotDetailQuery}
            render={(data) => (
              <SnapshotDetailView data={data()} pending={snapshotDetailQuery.previous()} />
            )}
          />
        </If>
      </If>
    </Stack>
  ));
}
