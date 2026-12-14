import { displayAmount, formatNativeAmount } from "naviwealth-sdk/assets/money";
import type { AssetPageProps } from "naviwealth-sdk/assets/page-tools";
import { actionOwner, object, QueryView, useCommand } from "naviwealth-sdk/assets/page-tools";
import type { Inspection } from "naviwealth-sdk/assets/trend";
import {
  ActionRow,
  ASSET_PERIODS,
  Caption,
  Choice,
  HistoryDisclosure,
  InfoRow,
  MoneyMetric,
  Section,
  Stack,
  StatusBanner,
} from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import { useInfiniteQuery, useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ContinuousList,
  DesignText,
  FocusBand,
  Hairline,
  InfiniteContent,
} from "naviwealth-sdk/ui";
import type { JSX, Signal } from "nsh";
import { signal, untracked, View } from "nsh";
import type { AssetPages } from "./continuous";
import { HistoryPlot, interval, selectedDay } from "./history";
import { tr } from "./i18n";
import {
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
    <Section title={tr("每日估值")}>
      {props.pending ? (
        <Caption text={tr("正在读取所选期间…")} />
      ) : (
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
                  action={`history-day-${index()}`}
                  accessibilityLabel={tr("查看 %{day} 变化来源 · %{v}", {
                    day: row().day,
                    v: pointStatus(row()),
                  })}
                  payload={{ end: row().day }}
                  disabled={props.pending}
                />
              )}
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
                      subtitle={interval(gap().from, gap().to)}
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
                      <Caption text={interval(gap().from, gap().to)} />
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
  inspection: Signal<Inspection | null>;
  gaps: AssetPages<NaviExtension.AssetHistoryGap>;
}): JSX.Element {
  const basis = signal(false);
  const refreshable = () =>
    props.data.first_record !== null &&
    props.data.period !== "week" &&
    props.data.period !== "month";
  const start = () => props.data.baseline?.day ?? props.data.from;
  const end = () => selectedDay(props.data, props.inspection())?.day;
  return (
    <Stack testID="native-asset-history" gap={16}>
      <HistoryPlot
        data={props.data}
        inspection={props.inspection}
        comparison={props.comparison}
        requested={props.requested}
        pending={props.pending}
      />
      <Stack gap={0}>
        {(end() ?? "") > start() && (
          <>
            <Hairline />
            <ActionRow
              label={tr("查看区间变化来源")}
              subtitle={
                end() !== props.data.latest?.day ? interval(start(), end() ?? start()) : undefined
              }
              action="history-breakdown"
              payload={{ end: end() ?? "" }}
              disabled={props.pending}
            />
          </>
        )}
        {refreshable() && props.data.gaps.total > 0 && (
          <ActionRow label={tr("补全历史行情")} action="history-refresh" disabled={props.pending} />
        )}
      </Stack>
      <EstimatedGaps data={props.data} pending={props.pending} list={props.gaps} />
      <Hairline />
      <EstimatedDaily list={props.points} pending={props.pending} baseline={start()} />
      <Hairline />
      <Stack gap={0}>
        <HistoryDisclosure
          title={tr("估值依据")}
          id="history-basis"
          expanded={basis()}
          toggle={() => basis.set(!basis())}
        />
        <If when={basis()}>
          <Caption text={tr("按历史账本、持仓、价格和汇率逐日重算；无行情时按成本估值。")} />
          {refreshable() && props.data.gaps.total === 0 && (
            <ActionRow
              label={tr("请求此区间历史行情")}
              action="history-refresh"
              disabled={props.pending}
            />
          )}
        </If>
      </Stack>
    </Stack>
  );
}

function BreakdownView(props: {
  data: NaviExtension.AssetHistoryBreakdownResult;
  details: AssetPages<NaviExtension.AssetHistoryDetail>;
}): JSX.Element {
  type Kind = NaviExtension.AssetHistoryDetail["kind"];
  const open = signal<Kind | null>(null);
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
          />
          <If when={open() === kind}>
            <View style={{ paddingLeft: 16 }}>
              {rows.map(({ row, index }) => {
                const subtitle = row.day ? civilDate(row.day, undefined, false, true) : undefined;
                return row.id === null ? (
                  <InfoRow label={row.name} subtitle={subtitle} value={change(row.minor)} />
                ) : (
                  <ActionRow
                    label={row.name}
                    subtitle={subtitle}
                    value={change(row.minor)}
                    action={`breakdown-row-${index}`}
                    payload={{ kind: row.kind, id: row.id, day: row.day }}
                  />
                );
              })}
            </View>
          </If>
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
        <If when={props.details.hasMore() || !!props.details.error()}>
          <Action
            id="breakdown-more"
            label={props.details.error() ? tr("重试") : tr("加载更多明细")}
            disabled={props.details.loading()}
            run={() => (props.details.error() ? props.details.retry() : props.details.loadMore())}
          />
        </If>
      </Stack>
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
  function action(name: string, payload?: NaviExtension.Json) {
    const data = object(payload);
    if (!details.first() || !/^breakdown-row-\d+$/.test(name) || typeof data.id !== "string") {
      return;
    }
    const id = data.id;
    if (data.kind === "holding") {
      native.run({
        type: "asset-history-action",
        target: { type: "open-holding", period: "comparison", end, id },
      });
    } else if (typeof data.day === "string") {
      native.run({
        type: "asset-history-action",
        target: { type: "open-transaction", period: "comparison", end, id, day: data.day },
      });
    }
  }
  return actionOwner(props, native.error, action, () => (
    <InfiniteContent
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
  const snapshotBalances = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => request("balances", page),
    active,
    PAGE_SIZE,
    (value: NaviExtension.SnapshotDetailResult) => value.balances,
  );
  const snapshotHoldings = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => request("holdings", page),
    active,
    PAGE_SIZE,
    (value: NaviExtension.SnapshotDetailResult) => value.holdings,
  );

  return (
    <InfiniteContent
      query={snapshotBalances}
      render={(data) => (
        <SnapshotDetailView data={data()} balances={snapshotBalances} holdings={snapshotHoldings} />
      )}
    />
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

  const period = signal<HistoryPeriod>(comparison ? "comparison" : "all");
  const snapshotPeriod = signal<SnapshotPeriod>("all");
  const inspection = signal<Inspection | null>(
    scope.type === "feature" && typeof scope.params.day === "string"
      ? { day: scope.params.day, key: "all" }
      : null,
  );
  const savedInspection = signal<Inspection | null>(null);
  const active = () => props.active !== false;
  const first = { offset: 0, limit: PAGE_SIZE };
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
    active,
    () => "history",
  );
  const points = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => estimatedRequest("points", page),
    active,
    PAGE_SIZE,
    (value: NaviExtension.AssetHistoryResult) => value.points,
  );
  const gaps = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => estimatedRequest("gaps", page),
    active,
    PAGE_SIZE,
    (value: NaviExtension.AssetHistoryResult) => value.gaps,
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
    active,
    () => "snapshots",
  );
  const snapshots = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => snapshotRequest("page", page),
    active,
    PAGE_SIZE,
    (value: NaviExtension.SnapshotHistoryResult) => value.page,
  );
  const snapshotGaps = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => snapshotRequest("gaps", page),
    active,
    PAGE_SIZE,
    (value: NaviExtension.SnapshotHistoryResult) => value.gaps,
  );

  function action(name: string, payload?: NaviExtension.Json) {
    if (name === "net-worth-mode" && (payload === "estimated" || payload === "snapshots")) {
      mode.set(payload);
      return;
    }
    if (name === "history-period" || name === "snapshot-period") {
      const next = ASSET_PERIODS.find((item) => item.value === payload)?.value;
      if (name === "snapshot-period" && next) {
        snapshotPeriod.set(next);
      } else if (next || (payload === "comparison" && comparison)) {
        period.set(next ?? "comparison");
      }
      return;
    }
    const data = object(payload);
    if (mode() === "snapshots") {
      if (snapshotQuery.data() && /^snapshot-\d+$/.test(name) && typeof data.id === "string") {
        native.run({ type: "open-page", route: "snapshot", params: { id: data.id } });
      }
      return;
    }

    const result = estimatedQuery.data();
    if (!result) {
      return;
    }
    const from = result.baseline?.day ?? result.from;
    if (name === "history-refresh") {
      native.run({ type: "asset-history-action", target: { type: "refresh", period: period() } });
    } else if (
      (name === "history-breakdown" || /^history-day-\d+$/.test(name)) &&
      typeof data.end === "string" &&
      data.end > from &&
      data.end <= result.to
    ) {
      native.run({ type: "open-page", route: "changes", params: { from, to: data.end } });
    } else if (
      /^history-gap-\d+$/.test(name) &&
      typeof data.currency === "string" &&
      typeof data.from === "string" &&
      typeof data.to === "string"
    ) {
      native.run({
        type: "asset-history-action",
        target: {
          type: "historical-rate",
          period: period(),
          currency: data.currency,
          from: data.from,
          to: data.to,
        },
      });
    }
  }

  return actionOwner(props, native.error, action, () => (
    <Stack gap={16}>
      <Choice
        controlKey="net-worth-mode"
        label={tr("历史口径")}
        value={mode()}
        options={MODE_OPTIONS}
      />
      <If when={mode() === "estimated"}>
        <If when={!props.canEstimated}>
          <StatusBanner
            tone="muted"
            title={tr("需要读取完整资产估算历史权限")}
            detail={tr("请在扩展管理中开启「读取完整资产估算历史」后查看重算趋势与变动来源。")}
          />
        </If>
        <If when={props.canEstimated}>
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
                inspection={inspection}
              />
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
        <If when={props.canSnapshots}>
          <QueryView
            query={snapshotQuery}
            render={(data) => (
              <SnapshotHistoryView
                data={data()}
                requested={snapshotPeriod()}
                pending={snapshotQuery.previous()}
                snapshots={snapshots}
                gaps={snapshotGaps}
                inspection={savedInspection}
              />
            )}
          />
        </If>
      </If>
    </Stack>
  ));
}
