import type { AssetPageProps } from "naviwealth-sdk/assets/page-tools";
import { actionOwner, useCommand } from "naviwealth-sdk/assets/page-tools";
import { Page as AssetScreen, Caption, type ToolbarItem } from "naviwealth-sdk/assets/ui";
import { Contribution } from "naviwealth-sdk/contributions";
import { usePageGroup, useQuery } from "naviwealth-sdk/queries";
import type { NativePageProps } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { QueryContent, Screen, TabQueryContent } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, signal, untracked } from "nsh";
import { ACCOUNT_PAGE_SIZE, AccountPage } from "./account";
import { type HeroPeriod, heroHistory, heroQuery } from "./history";
import { HoldingScreen } from "./holding";
import { tr } from "./i18n";
import { ChangesScreen, NetWorthHistoryScreen, SnapshotScreen } from "./net-worth-history";
import { assetTools, createAccount, emptyPortfolio, PortfolioPage } from "./portfolio";

type Feature = Extract<NaviExtension.Scope, { type: "feature" }>;
const EXT = "asset-overview";
const PAGE_SIZE = 8;
function scopeId(scope: NaviExtension.Scope): string {
  if (scope.type !== "feature" || typeof scope.params.id !== "string") {
    throw new Error("Invalid asset identifier");
  }
  return scope.params.id;
}
function Overview(props: AssetPageProps & { canHistory: boolean; canComplete: boolean }) {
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
  const portfolio = usePageGroup<NaviExtension.PortfolioSummary>(
    EXT,
    () => props.scope,
    () => request("accounts", first),
    active,
    PAGE_SIZE,
  );
  const accounts = portfolio.collection(
    (data) => data.accounts,
    (page) => request("accounts", page),
  );
  const holdings = portfolio.collection(
    (data) => data.holdings,
    (page) => request("holdings", page),
  );
  const debts = portfolio.collection(
    (data) => data.debts,
    (page) => request("debts", page),
  );
  const period = signal<HeroPeriod>("month");
  const history = useQuery<NaviExtension.PortfolioHistory | NaviExtension.AssetHistoryResult>(
    EXT,
    () => props.scope,
    () => {
      const day = portfolio.display()?.day;
      return day && props.canHistory ? heroQuery(period(), day) : null;
    },
    active,
    () => "hero-history",
  );
  const heroTrend = computed(() => heroHistory(history.display(), period()));
  // Change since yesterday, attributed by the same rules as Review.
  const todayChange = useQuery<NaviExtension.AssetHistoryBreakdownResult>(
    EXT,
    () => props.scope,
    () => {
      const day = portfolio.display()?.day;
      return day && props.canComplete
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
  // A display choice for this overview, not a change to detail pages.
  const hidden = signal(false);
  const toolbarTools = computed<ToolbarItem[]>(() => {
    const data = portfolio.display();
    if (!data || emptyPortfolio(data)) {
      return [assetTools(data)];
    }
    return [
      {
        label: hidden() ? tr("显示金额") : tr("隐藏金额"),
        id: hidden() ? "show-amounts" : "hide-amounts",
        icon: hidden() ? ("eye" as const) : ("eye-off" as const),
        run: () => hidden.set(!hidden()),
      },
      createAccount,
      assetTools(data),
    ];
  });
  return actionOwner(props, native, () => (
    <AssetScreen title={tr("资产")} toolbar={toolbarTools()}>
      <TabQueryContent
        query={portfolio}
        render={(data) => (
          <PortfolioPage
            hidden={hidden()}
            data={data()}
            history={heroTrend()}
            period={period()}
            changePeriod={period.set}
            historyLoading={history.loading()}
            historyError={history.error()}
            historyRetry={history.retry}
            todayChange={todayChange.data() ?? null}
            accounts={accounts}
            holdings={holdings}
            debts={debts}
            canHistory={props.canHistory}
            canComplete={props.canComplete}
            scope={props.scope}
            active={active()}
          />
        )}
      />
    </AssetScreen>
  ));
}
function Account(props: AssetPageProps) {
  const checksOpen = signal(false);
  const period = signal<NaviExtension.HoldingPeriod>("month");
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
    // Earlier hosts know only the default month and reject the field.
    ...(period() === "month" ? {} : { period: period() }),
    transactions: kind === "transactions" ? page : first,
    checks: kind === "checks" ? page : first,
  });
  const detail = usePageGroup<NaviExtension.AccountDetailResult>(
    EXT,
    () => props.scope,
    () => request("transactions", first),
    active,
    ACCOUNT_PAGE_SIZE,
    () => "account",
  );
  const transactions = detail.collection(
    (data) => data.transactions,
    (page) => request("transactions", page),
  );
  const checks = detail.collection(
    (data) => data.checks,
    (page) => request("checks", page),
    () => active() && checksOpen(),
  );
  return actionOwner(props, native, () => (
    <QueryContent
      query={detail}
      render={(data) => (
        <AccountPage
          data={data()}
          checksOpen={checksOpen}
          transactions={transactions}
          checks={checks}
          period={period()}
          changePeriod={period.set}
        />
      )}
    />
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
  if (scope.type === "feature" && ["history", "history-at"].includes(scope.route)) {
    return (
      <NetWorthHistoryScreen
        scope={props.scope}
        active={props.active}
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
        canComplete={props.granted.includes("read-asset-history")}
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
        <HoldingScreen
          id={scopeId(feature)}
          scope={props.scope}
          active={props.active}
          contributions={<Contribution kind="holding" extension={EXT} scope={props.scope} />}
        />
      );
    default:
      return <Caption text={tr("此资产页面不可用。")} />;
  }
}
