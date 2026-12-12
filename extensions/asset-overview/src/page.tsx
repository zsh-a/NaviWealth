import type { AssetPageProps } from "naviwealth-sdk/assets/page-tools";
import { actionOwner, object, QueryView, useCommand } from "naviwealth-sdk/assets/page-tools";
import { Page as AssetScreen, Caption } from "naviwealth-sdk/assets/ui";
import { Contribution } from "naviwealth-sdk/contributions";
import { shiftDay } from "naviwealth-sdk/dates";
import { type NativePageProps, useInfiniteQuery, useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { InfiniteContent, Screen } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { batch, computed, effect, signal, untracked } from "nsh";
import { ACCOUNT_PAGE_SIZE, AccountPage } from "./account";
import { ALLOCATION_PAGE_SIZE, AllocationPage, slices } from "./allocation";
import { ArchivePage } from "./archive";
import { type HistoryPeriod, historyAction, historyWindow } from "./history";
import {
  PERIODS as HOLDING_PERIODS,
  HoldingPage,
  PRICE_PAGE_SIZE,
  refreshSupported,
  TRADE_PAGE_SIZE,
} from "./holding";
import { tr } from "./i18n";
import { ChangesScreen, NetWorthHistoryScreen, SnapshotScreen } from "./net-worth-history";
import { emptyPortfolio, entryTools, PortfolioPage } from "./portfolio";

type Feature = Extract<NaviExtension.Scope, { type: "feature" }>;
const EXT = "asset-overview";
const PAGE_SIZE = 8;
const ASSET_TOOLS: readonly NaviExtension.AssetTool[] = [
  "new-entry",
  "create-account",
  "statement-import",
  "archived-accounts",
  "closed-holdings",
  "prices-and-rates",
  "asset-history",
  "asset-snapshots",
];

function scopeId(scope: NaviExtension.Scope): string {
  if (scope.type !== "feature" || typeof scope.params.id !== "string") {
    throw new Error("Invalid asset identifier");
  }
  return scope.params.id;
}
function Overview(props: AssetPageProps & { canHistory: boolean }) {
  const period = signal<HistoryPeriod>("month");
  const dimension = signal<NaviExtension.PortfolioAllocationDimension | null>(null);
  const native = useCommand(EXT, props);
  const active = () => props.active !== false;
  const first = { offset: 0, limit: PAGE_SIZE };
  const request = (
    kind: "accounts" | "holdings" | "debts",
    page: NaviExtension.PageRequest,
  ): NaviExtension.Query => ({
    type: "portfolio",
    accounts: kind === "accounts" ? page : first,
    holdings: kind === "holdings" ? page : first,
    debts: kind === "debts" ? page : first,
  });
  const accounts = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => request("accounts", page),
    active,
    PAGE_SIZE,
    (data: NaviExtension.PortfolioSummary) => data.accounts,
  );
  const holdings = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => request("holdings", page),
    active,
    PAGE_SIZE,
    (data: NaviExtension.PortfolioSummary) => data.holdings,
  );
  const debts = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => request("debts", page),
    active,
    PAGE_SIZE,
    (data: NaviExtension.PortfolioSummary) => data.debts,
  );
  // The native worker walks the authorized dated series once. Periods are
  // presentation slices, not resource keys. Retaining the summary while its
  // account pages change also keeps this independent resource subscribed.
  const history = useQuery<NaviExtension.PortfolioHistory>(
    EXT,
    () => props.scope,
    () => {
      const day = accounts.first()?.day;
      return day && props.canHistory
        ? { type: "portfolio-history", from: shiftDay(day, -365), to: day }
        : null;
    },
    () => props.active !== false,
  );
  const historyPoints = computed(() => historyWindow(history.data(), period()));
  // Change since yesterday, attributed by the same rules as Review.
  const todayChange = useQuery<NaviExtension.AssetHistoryBreakdownResult>(
    EXT,
    () => props.scope,
    () => {
      const day = accounts.first()?.day;
      return day && props.canHistory
        ? {
            type: "asset-history-breakdown",
            period: "day",
            end: day,
            page: { offset: 0, limit: 1 },
          }
        : null;
    },
    () => props.active !== false,
  );
  const allocationDimension = computed(() => {
    const summary = accounts.first()?.allocation;
    return (
      dimension() ??
      (summary && summary.by_type.length < 2 && summary.by_currency.length > 1
        ? "currency"
        : "type")
    );
  });
  const toolbarTools = computed(() => {
    const data = accounts.first();
    return data && emptyPortfolio(data) ? [] : entryTools;
  });
  function action(id: string, payload?: NaviExtension.Json) {
    if (id === "settings") {
      native.run({ type: "open-settings" });
      return;
    }
    const data = object(payload);
    const selected = historyAction(id);
    if (selected !== undefined) {
      period.set(selected);
      return;
    }
    if (id === "hero-full-history") {
      native.run(
        typeof data.day === "string"
          ? { type: "open-page", route: "history-at", params: { day: data.day } }
          : { type: "open-asset-tool", tool: "asset-history-all" },
      );
      return;
    }
    if (id === "overview-allocation-type" || id === "overview-allocation-currency") {
      dimension.set(id === "overview-allocation-type" ? "type" : "currency");
      return;
    }
    const tool = ASSET_TOOLS.find((item) => item === data.tool && id === `tool-${item}`);
    if (tool) {
      native.run({ type: "open-asset-tool", tool });
      return;
    }
    if (!accounts.first()) {
      return;
    }
    if (id === "open-allocation" || id.startsWith("overview-slice-")) {
      native.run({
        type: "open-page",
        route: "allocation",
        params: {
          dimension: allocationDimension(),
          group: typeof data.key === "string" ? data.key : "",
        },
      });
      return;
    }
    if (id === "retry-portfolio-quotes") {
      native.run({ type: "retry-portfolio-quotes" });
      return;
    }
    if ((data.currency === "USD" || data.currency === "HKD") && id.startsWith("missing-rate-")) {
      native.run({ type: "open-missing-portfolio-rate", currency: data.currency });
      return;
    }
    if (typeof data.id === "string") {
      if (/^(account|debt)-\d+$/.test(id)) {
        native.run({ type: "open-account", id: data.id });
        return;
      }
      if (/^holding-\d+$/.test(id)) {
        native.run({ type: "open-holding", id: data.id });
        return;
      }
    }
  }
  return actionOwner(props, native.error, action, () => (
    <AssetScreen
      title={tr("资产")}
      toolbar={[
        ...toolbarTools(),
        ...(props.scope.type === "tab"
          ? [
              {
                label: tr("设置"),
                action: "settings",
                icon: "settings" as const,
              },
            ]
          : []),
      ]}
    >
      <InfiniteContent
        query={accounts}
        render={(data) => (
          <PortfolioPage
            data={data()}
            history={historyPoints}
            period={period}
            historyLoading={history.loading()}
            historyError={history.error()}
            historyRetry={history.retry}
            todayChange={todayChange.data() ?? null}
            hasTrend={
              (history.data()?.points.filter((p) => p.status === "complete" && p.net_minor !== null)
                .length ?? 0) >= 2
            }
            accounts={accounts}
            holdings={holdings}
            debts={debts}
            canHistory={props.canHistory}
            dimension={allocationDimension}
          />
        )}
      />
    </AssetScreen>
  ));
}
function Account(props: AssetPageProps) {
  const checksOpen = signal(false);
  const native = useCommand(EXT, props);
  const id = () => scopeId(props.scope);
  const active = () => props.active !== false;
  const first = { offset: 0, limit: ACCOUNT_PAGE_SIZE };
  const request = (
    kind: "transactions" | "checks",
    page: NaviExtension.PageRequest,
  ): NaviExtension.Query => ({
    type: "account-detail",
    id: id(),
    transactions: kind === "transactions" ? page : first,
    checks: kind === "checks" ? page : first,
  });
  const transactions = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => request("transactions", page),
    active,
    ACCOUNT_PAGE_SIZE,
    (data: NaviExtension.AccountDetailResult) => data.transactions,
  );
  const checks = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => request("checks", page),
    () => active() && checksOpen(),
    ACCOUNT_PAGE_SIZE,
    (data: NaviExtension.AccountDetailResult) => data.checks,
  );
  function action(name: string, payload?: NaviExtension.Json) {
    const data = object(payload);
    const target = (["check-balance", "backfill-opening", "record"] as const).find(
      (kind) => name === `account-${kind}`,
    );
    if (target) {
      native.run({ type: "account-action", id: id(), target: { type: target } });
      return;
    }
    if (!transactions.first()) {
      return;
    }
    if (
      (/^account-transaction-\d+$/.test(name) || /^account-check-correction-\d+$/.test(name)) &&
      typeof data.id === "string" &&
      typeof data.day === "string"
    ) {
      native.run({
        type: "account-action",
        id: id(),
        target: { type: "open-transaction", id: data.id, day: data.day },
      });
      return;
    }
  }
  return actionOwner(props, native.error, action, () => (
    <InfiniteContent
      query={transactions}
      render={(data) => (
        <AccountPage
          data={data()}
          checksOpen={checksOpen}
          transactions={transactions}
          checks={checks}
        />
      )}
    />
  ));
}
function Holding(props: AssetPageProps) {
  const pricesOpen = signal(false),
    period = signal<NaviExtension.HoldingPeriod>("month");
  const native = useCommand(EXT, props);
  const id = () => scopeId(props.scope);
  const active = () => props.active !== false;
  const tradeFirst = { offset: 0, limit: TRADE_PAGE_SIZE };
  const priceFirst = { offset: 0, limit: PRICE_PAGE_SIZE };
  const request = (
    window: NaviExtension.HoldingPeriod,
    trades: NaviExtension.PageRequest,
    prices: NaviExtension.PageRequest,
  ): NaviExtension.Query => ({
    type: "holding-detail",
    id: id(),
    period: window,
    trades,
    prices,
  });
  const query = useQuery<NaviExtension.HoldingDetailResult>(
    EXT,
    () => props.scope,
    () => request(period(), tradeFirst, priceFirst),
    active,
    id,
  );
  // Trades are independent of the selected price window.
  const trades = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => request("month", page, priceFirst),
    active,
    TRADE_PAGE_SIZE,
    (data: NaviExtension.HoldingDetailResult) => data.trades,
  );
  const prices = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => request(period(), tradeFirst, page),
    () => active() && pricesOpen(),
    PRICE_PAGE_SIZE,
    (data: NaviExtension.HoldingDetailResult) => data.prices,
  );
  function action(name: string, payload?: NaviExtension.Json) {
    const data = object(payload);
    if (name === "holding-period") {
      const next = HOLDING_PERIODS.find((item) => item.value === payload)?.value;
      if (next) {
        period.set(next);
      }
      return;
    }
    const target = (["record", "update-price", "bind-listing", "price-history"] as const).find(
      (kind) => name === `holding-${kind}`,
    );
    if (target) {
      native.run({ type: "holding-action", id: id(), target: { type: target } });
      return;
    }
    if (!query.data()) {
      return;
    }
    if (name === "holding-refresh-prices" && refreshSupported(period())) {
      native.run({
        type: "holding-action",
        id: id(),
        target: { type: "refresh-prices", period: period() },
      });
      return;
    }
    if (
      /^holding-trade-\d+$/.test(name) &&
      typeof data.id === "string" &&
      typeof data.day === "string"
    ) {
      native.run({
        type: "holding-action",
        id: id(),
        target: { type: "open-trade", id: data.id, day: data.day },
      });
      return;
    }
  }
  return actionOwner(props, native.error, action, () => (
    <QueryView
      query={query}
      render={(data) => (
        <HoldingPage
          data={data()}
          pricesOpen={pricesOpen}
          prices={prices}
          trades={trades}
          period={period()}
          loading={query.loading()}
          previous={query.previous()}
        />
      )}
    />
  ));
}
function Allocation(props: AssetPageProps & { scope: Feature }) {
  const params = props.scope.params;
  const dimension = signal<NaviExtension.PortfolioAllocationDimension>(
    params.dimension === "currency" ? "currency" : "type",
  );
  const key = signal<string | null>(
    typeof params.group === "string" && params.group ? params.group : null,
  );
  const native = useCommand(EXT, props);
  const active = () => props.active !== false;
  const request = (page: NaviExtension.PageRequest): NaviExtension.Query => ({
    type: "portfolio-allocation",
    dimension: dimension(),
    key: key(),
    page,
  });
  const query = useQuery<NaviExtension.PortfolioAllocationResult>(
    EXT,
    () => props.scope,
    () => request({ offset: 0, limit: ALLOCATION_PAGE_SIZE }),
    active,
    () => "allocation",
  );
  const members = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => (key() === null ? null : request(page)),
    active,
    ALLOCATION_PAGE_SIZE,
    (data: NaviExtension.PortfolioAllocationResult) => data.members,
  );
  effect(() => {
    const data = query.data();
    if (!data || data.dimension !== dimension()) {
      return;
    }
    const rows = slices(data.allocation, dimension());
    // A lone group has no competing choice. Open its members directly.
    if (rows.length === 1) {
      key.set(rows[0].key);
    } else if (key() !== null && !rows.some((slice) => slice.key === key())) {
      key.set(null);
    }
  });
  function action(name: string, payload?: NaviExtension.Json) {
    const data = object(payload);
    if (name === "allocation-type" || name === "allocation-currency") {
      batch(() => {
        dimension.set(name === "allocation-type" ? "type" : "currency");
        key.set(null);
      });
    } else if (!query.data()) {
      return;
    } else if (name === "allocation-all") {
      key.set(null);
    } else if (/^allocation-slice-\d+$/.test(name) && typeof data.key === "string") {
      key.set(data.key);
    } else if (/^allocation-account-\d+$/.test(name) && typeof data.id === "string") {
      native.run({ type: "open-account", id: data.id });
    } else if (/^allocation-holding-\d+$/.test(name) && typeof data.id === "string") {
      native.run({ type: "open-holding", id: data.id });
    }
  }
  return actionOwner(props, native.error, action, () => (
    <QueryView
      query={query}
      render={(data) => (
        <AllocationPage
          data={data()}
          dimension={dimension()}
          members={members}
          previous={query.previous()}
          loading={query.loading()}
        />
      )}
    />
  ));
}
function Archive(props: AssetPageProps & { kind: NaviExtension.AssetArchiveKind }) {
  const native = useCommand(EXT, props);
  const query = useInfiniteQuery(
    EXT,
    () => props.scope,
    (page) => ({ type: "asset-archive", kind: props.kind, page }),
    () => props.active !== false,
    PAGE_SIZE,
    (data: NaviExtension.AssetArchiveResult) => data.page,
  );
  function action(name: string, payload?: NaviExtension.Json) {
    if (!query.first()) {
      return;
    }
    const data = object(payload);
    if (/^account-\d+$/.test(name) && typeof data.id === "string") {
      native.run({ type: "open-account", id: data.id });
    } else if (/^holding-\d+$/.test(name) && typeof data.id === "string") {
      native.run({ type: "open-holding", id: data.id });
    }
  }
  return actionOwner(props, native.error, action, () => (
    <InfiniteContent query={query} render={(data) => <ArchivePage data={data()} list={query} />} />
  ));
}
export function Page(props: NativePageProps): JSX.Element {
  // The shell keys instances by immutable scope; only active can change here.
  const scope = untracked(() => props.scope);
  if (scope.type === "feature" && scope.route === "changes") {
    return <ChangesScreen scope={scope} active={props.active} end={String(scope.params.to)} />;
  }
  if (scope.type === "feature" && scope.route === "snapshot") {
    return <SnapshotScreen scope={scope} active={props.active} id={scopeId(scope)} />;
  }
  if (scope.type === "feature" && ["history", "history-at", "snapshots"].includes(scope.route)) {
    return (
      <NetWorthHistoryScreen
        scope={props.scope}
        active={props.active}
        initialMode={scope.route === "snapshots" ? "snapshots" : "estimated"}
        canEstimated={props.granted.includes("read-asset-history")}
        canSnapshots={props.granted.includes("read-valuation-snapshots")}
      />
    );
  }
  if (!props.granted.includes("read-portfolio")) {
    return props.scope.type === "tab" ? (
      <Screen title={tr("资产")}>
        <Caption text={tr("允许读取资产概览后，才能查看账户和持仓。")} />
      </Screen>
    ) : (
      <Caption text={tr("允许读取资产概览后，才能查看账户和持仓。")} />
    );
  }
  if (scope.type !== "feature") {
    return (
      <Overview
        scope={props.scope}
        active={props.active}
        canHistory={props.granted.includes("read-portfolio-history")}
      />
    );
  }
  const feature: Feature = scope;
  switch (feature.route) {
    case "account":
      return (
        <Account
          scope={props.scope}
          active={props.active}
          contributions={<Contribution kind="account" extension={EXT} scope={props.scope} />}
        />
      );
    case "holding":
      return (
        <Holding
          scope={props.scope}
          active={props.active}
          contributions={<Contribution kind="holding" extension={EXT} scope={props.scope} />}
        />
      );
    case "allocation":
      return <Allocation scope={feature} active={props.active} />;
    case "archived-accounts":
      return <Archive scope={props.scope} active={props.active} kind="archived-accounts" />;
    case "closed-holdings":
      return <Archive scope={props.scope} active={props.active} kind="closed-holdings" />;
    default:
      return <Caption text={tr("此资产页面不可用。")} />;
  }
}
