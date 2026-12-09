import type { AssetPageProps } from "naviwealth-sdk/assets/page-tools";
import {
  actionOwner,
  clamp,
  object,
  offset,
  pageOffset,
  QueryView,
  useCommand,
} from "naviwealth-sdk/assets/page-tools";
import { Page as AssetScreen, Caption } from "naviwealth-sdk/assets/ui";
import { Contribution } from "naviwealth-sdk/contributions";
import { shiftDay } from "naviwealth-sdk/dates";
import { type NativePageProps, useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Screen } from "naviwealth-sdk/ui";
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
import { NetWorthHistoryScreen } from "./net-worth-history";
import { PortfolioPage } from "./portfolio";

type Feature = Extract<NaviExtension.Scope, { type: "feature" }>;
const EXT = "asset-overview";
const PAGE_SIZE = 8;
const ASSET_TOOLS: readonly NaviExtension.AssetTool[] = [
  "new-entry",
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
  const accounts = signal(0);
  const holdings = signal(0);
  const debts = signal(0);
  const period = signal<HistoryPeriod>("month");
  const dimension = signal<NaviExtension.PortfolioAllocationDimension | null>(null);
  const native = useCommand(EXT, props);
  const portfolio = useQuery<NaviExtension.PortfolioSummary>(
    EXT,
    () => props.scope,
    () => ({
      type: "portfolio",
      accounts: { offset: accounts(), limit: PAGE_SIZE },
      holdings: { offset: holdings(), limit: PAGE_SIZE },
      debts: { offset: debts(), limit: PAGE_SIZE },
    }),
    () => props.active !== false,
    () => "portfolio",
  );
  // The native worker walks the authorized dated series once. Periods are
  // presentation slices, not resource keys. Retaining the summary while its
  // account pages change also keeps this independent resource subscribed.
  const history = useQuery<NaviExtension.PortfolioHistory>(
    EXT,
    () => props.scope,
    () => {
      const day = portfolio.display()?.day;
      return day && props.canHistory
        ? { type: "portfolio-history", from: shiftDay(day, -365), to: day }
        : null;
    },
    () => props.active !== false,
  );
  const historyPoints = computed(() => historyWindow(history.data(), period()));
  clamp(portfolio.data, (data) => data.accounts, accounts);
  clamp(portfolio.data, (data) => data.holdings, holdings);
  clamp(portfolio.data, (data) => data.debts, debts);
  function action(id: string, payload?: NaviExtension.Json) {
    const data = object(payload);
    const selected = historyAction(id);
    if (selected !== undefined) {
      period.set(selected);
      return;
    }
    if (id === "hero-full-history") {
      native.run({ type: "open-asset-tool", tool: "asset-history-all" });
      return;
    }
    if (id === "overview-allocation-type" || id === "overview-allocation-currency") {
      dimension.set(id === "overview-allocation-type" ? "type" : "currency");
      return;
    }
    if (id === "tool-add-account") {
      native.run({ type: "open-asset-tool", tool: "new-entry" });
      return;
    }
    const tool = ASSET_TOOLS.find((item) => item === data.tool && id === `tool-${item}`);
    if (tool) {
      native.run({ type: "open-asset-tool", tool });
      return;
    }
    // Actions referring to a particular list row/page require the exact
    // requested result, not a retained presentation.
    if (!portfolio.data()) {
      return;
    }
    if (/^accounts-(prev|next)$/.test(id)) {
      accounts.set(offset(data.offset));
      return;
    }
    if (/^holdings-(prev|next)$/.test(id)) {
      holdings.set(offset(data.offset));
      return;
    }
    if (/^debts-(prev|next)$/.test(id)) {
      debts.set(offset(data.offset));
      return;
    }
    if (id === "open-allocation" || id.startsWith("overview-slice-")) {
      native.run({ type: "open-page", route: "allocation", params: {} });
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
      title="资产"
      toolbar={[
        {
          label: "新增记录",
          action: "tool-new-entry",
          payload: { tool: "new-entry" },
          icon: "plus",
        },
        {
          label: "导入账单",
          action: "tool-statement-import",
          payload: { tool: "statement-import" },
          icon: "import",
        },
      ]}
    >
      <QueryView
        query={portfolio}
        render={(data) => (
          <PortfolioPage
            data={data()}
            history={historyPoints}
            period={period}
            historyLoading={history.loading()}
            historyError={history.error()}
            historyRetry={history.retry}
            previous={portfolio.previous()}
            loading={portfolio.loading()}
            canHistory={props.canHistory}
            dimension={dimension}
          />
        )}
      />
    </AssetScreen>
  ));
}
function Account(props: AssetPageProps) {
  const tx = signal(0),
    checks = signal(0),
    checksOpen = signal(false);
  const native = useCommand(EXT, props);
  const id = () => scopeId(props.scope);
  const query = useQuery<NaviExtension.AccountDetailResult>(
    EXT,
    () => props.scope,
    () => ({
      type: "account-detail",
      id: id(),
      transactions: { offset: tx(), limit: ACCOUNT_PAGE_SIZE },
      checks: { offset: checks(), limit: ACCOUNT_PAGE_SIZE },
    }),
    () => props.active !== false,
    id,
  );
  clamp(query.data, (data) => data.transactions, tx);
  clamp(query.data, (data) => data.checks, checks);
  function action(name: string, payload?: NaviExtension.Json) {
    const data = object(payload);
    const target = (["check-balance", "backfill-opening", "record"] as const).find(
      (kind) => name === `account-${kind}`,
    );
    if (target) {
      native.run({ type: "account-action", id: id(), target: { type: target } });
      return;
    }
    if (!query.data()) {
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
    if (/^account-transactions-(prev|next)$/.test(name)) {
      tx.set(offset(data.offset));
    }
    if (/^account-checks-(prev|next)$/.test(name)) {
      checks.set(offset(data.offset));
    }
  }
  return actionOwner(props, native.error, action, () => (
    <QueryView
      query={query}
      render={(data) => (
        <AccountPage
          data={data()}
          checksOpen={checksOpen}
          previous={query.previous()}
          loading={query.loading()}
        />
      )}
    />
  ));
}
function Holding(props: AssetPageProps) {
  const trades = signal(0),
    prices = signal(0),
    pricesOpen = signal(false),
    period = signal<NaviExtension.HoldingPeriod>("month");
  const native = useCommand(EXT, props);
  const id = () => scopeId(props.scope);
  const query = useQuery<NaviExtension.HoldingDetailResult>(
    EXT,
    () => props.scope,
    () => ({
      type: "holding-detail",
      id: id(),
      period: period(),
      trades: { offset: trades(), limit: TRADE_PAGE_SIZE },
      prices: { offset: prices(), limit: PRICE_PAGE_SIZE },
    }),
    () => props.active !== false,
    id,
  );
  clamp(query.data, (data) => data.trades, trades);
  clamp(query.data, (data) => data.prices, prices);
  function action(name: string, payload?: NaviExtension.Json) {
    const data = object(payload);
    if (name === "holding-period") {
      const next = HOLDING_PERIODS.find((item) => item.value === payload)?.value;
      if (next) {
        batch(() => {
          period.set(next);
          prices.set(0);
        });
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
    if (/^holding-trades-(prev|next)$/.test(name)) {
      trades.set(offset(data.offset));
    }
    if (/^holding-prices-(prev|next)$/.test(name)) {
      prices.set(offset(data.offset));
    }
  }
  return actionOwner(props, native.error, action, () => (
    <QueryView
      query={query}
      render={(data) => (
        <HoldingPage
          data={data()}
          pricesOpen={pricesOpen}
          period={period()}
          loading={query.loading()}
          previous={query.previous()}
        />
      )}
    />
  ));
}
function Allocation(props: AssetPageProps) {
  const dimension = signal<NaviExtension.PortfolioAllocationDimension>("type"),
    key = signal<string | null>(null),
    at = signal(0);
  const native = useCommand(EXT, props);
  const query = useQuery<NaviExtension.PortfolioAllocationResult>(
    EXT,
    () => props.scope,
    () => ({
      type: "portfolio-allocation",
      dimension: dimension(),
      key: key(),
      page: { offset: at(), limit: ALLOCATION_PAGE_SIZE },
    }),
    () => props.active !== false,
    () => "allocation",
  );
  effect(() => {
    const data = query.data();
    if (!data) {
      return;
    }
    if (
      key() !== null &&
      !slices(data.allocation, dimension()).some((slice) => slice.key === key())
    ) {
      batch(() => {
        key.set(null);
        at.set(0);
      });
    } else if (data.members !== null && data.members.offset === at()) {
      const next = pageOffset(data.members);
      if (next !== at()) {
        at.set(next);
      }
    }
  });
  function action(name: string, payload?: NaviExtension.Json) {
    const data = object(payload);
    if (name === "allocation-type" || name === "allocation-currency") {
      batch(() => {
        dimension.set(name === "allocation-type" ? "type" : "currency");
        key.set(null);
        at.set(0);
      });
    } else if (!query.data()) {
      return;
    } else if (name === "allocation-all") {
      batch(() => {
        key.set(null);
        at.set(0);
      });
    } else if (/^allocation-slice-\d+$/.test(name) && typeof data.key === "string") {
      batch(() => {
        key.set(data.key as string);
        at.set(0);
      });
    } else if (/^allocation-(prev|next)$/.test(name)) {
      at.set(offset(data.offset));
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
          previous={query.previous()}
          loading={query.loading()}
        />
      )}
    />
  ));
}
function Archive(props: AssetPageProps & { kind: NaviExtension.AssetArchiveKind }) {
  const at = signal(0);
  const native = useCommand(EXT, props);
  const query = useQuery<NaviExtension.AssetArchiveResult>(
    EXT,
    () => props.scope,
    () => ({ type: "asset-archive", kind: props.kind, page: { offset: at(), limit: PAGE_SIZE } }),
    () => props.active !== false,
    () => props.kind,
  );
  clamp(query.data, (data) => data.page, at);
  function action(name: string, payload?: NaviExtension.Json) {
    if (!query.data()) {
      return;
    }
    const data = object(payload);
    if (/^archive-(prev|next)$/.test(name)) {
      at.set(offset(data.offset));
    } else if (/^account-\d+$/.test(name) && typeof data.id === "string") {
      native.run({ type: "open-account", id: data.id });
    } else if (/^holding-\d+$/.test(name) && typeof data.id === "string") {
      native.run({ type: "open-holding", id: data.id });
    }
  }
  return actionOwner(props, native.error, action, () => (
    <QueryView query={query} render={(data) => <ArchivePage data={data()} />} />
  ));
}
export function Page(props: NativePageProps): JSX.Element {
  // The shell keys instances by immutable scope; only active can change here.
  const scope = untracked(() => props.scope);
  if (scope.type === "feature" && (scope.route === "history" || scope.route === "snapshots")) {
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
      <Screen title="资产">
        <Caption text="允许读取资产概览后，才能查看账户和持仓。" />
      </Screen>
    ) : (
      <Caption text="允许读取资产概览后，才能查看账户和持仓。" />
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
      return <Allocation scope={props.scope} active={props.active} />;
    case "archived-accounts":
      return <Archive scope={props.scope} active={props.active} kind="archived-accounts" />;
    case "closed-holdings":
      return <Archive scope={props.scope} active={props.active} kind="closed-holdings" />;
    default:
      return <Caption text="此资产页面不可用。" />;
  }
}
