import type { AssetPageProps } from "naviwealth-sdk/assets/page-tools";
import { actionOwner, useCommand } from "naviwealth-sdk/assets/page-tools";
import { Page as AssetScreen, Caption, type ToolbarItem } from "naviwealth-sdk/assets/ui";
import { Contribution } from "naviwealth-sdk/contributions";
import { usePageGroup, useQuery } from "naviwealth-sdk/queries";
import type { NativePageProps } from "naviwealth-sdk/runtime";
import { setPreference, usePreference } from "naviwealth-sdk/storage";
import type { NaviExtension } from "naviwealth-sdk/types";
import { QueryContent, Screen, TabQueryContent } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, signal, untracked } from "nsh";
import { ACCOUNT_PAGE_SIZE, AccountPage } from "./account";
import { type HeroPeriod, heroHistory, heroQuery } from "./history";
import { HoldingScreen } from "./holding";
import type { Order } from "./holdings";
import { tr } from "./i18n";
import { type Convention, ConventionContext } from "./movement";
import { NetWorthHistoryScreen, SnapshotScreen } from "./net-worth-history";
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
function Overview(
  props: AssetPageProps & {
    canHistory: boolean;
    canComplete: boolean;
    preference: ReturnType<typeof usePreference>;
  },
) {
  const native = useCommand(EXT, props);
  const active = () => props.active !== false;
  const first = { offset: 0, limit: PAGE_SIZE };
  const order = signal<Order>("value");
  const request = (
    kind: "accounts" | "holdings" | "debts",
    page: NaviExtension.PageRequest,
  ): NaviExtension.Query => ({
    type: "portfolio",
    order: order(),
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
    () => "overview",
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
  const headerHeight = signal(48);
  const analysis = signal(false);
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
  const breakdown = useQuery<NaviExtension.AssetHistoryBreakdownResult>(
    EXT,
    () => props.scope,
    () => {
      const data = portfolio.display();
      return data &&
        props.canComplete &&
        props.canHistory &&
        analysis() &&
        !hidden() &&
        data.has_values
        ? {
            type: "asset-history-breakdown",
            period: period(),
            end: data.day,
            page: { offset: 0, limit: 1 },
          }
        : null;
    },
    active,
  );
  const convention = ConventionContext();
  const changing = signal(false);
  async function cycleConvention() {
    const expected = props.preference.data();
    if (expected === undefined || changing()) {
      return;
    }
    const next = convention() === "red" ? "green" : convention() === "green" ? "mono" : "red";
    changing.set(true);
    native.error.set(null);
    try {
      await setPreference(EXT, props.scope, "movement", next, expected);
    } catch (error) {
      native.error.set(String(error));
    } finally {
      changing.set(false);
    }
  }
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
      assetTools(data, {
        label:
          convention() === "red"
            ? tr("切换为绿涨红跌")
            : convention() === "green"
              ? tr("切换为单色涨跌")
              : tr("切换为红涨绿跌"),
        id: "change-convention",
        icon: "chart",
        disabled: changing() || props.preference.data() === undefined,
        run: () => void cycleConvention(),
      }),
    ];
  });
  return actionOwner(props, native, () => (
    <AssetScreen onHeaderHeight={headerHeight.set} title={tr("资产")} toolbar={toolbarTools()}>
      <TabQueryContent
        query={portfolio}
        render={(data) => (
          <PortfolioPage
            headerHeight={headerHeight()}
            breakdown={breakdown.data()}
            breakdownError={breakdown.error()}
            retryBreakdown={breakdown.retry}
            analysis={analysis()}
            toggleAnalysis={() => analysis.set(!analysis())}
            order={order()}
            changeOrder={order.set}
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
  const preference = usePreference(EXT, () => props.scope, "movement");
  const convention = computed<Convention>(() => {
    const mode = preference.data();
    return mode === "green" || mode === "mono" ? mode : "red";
  });
  return (
    <ConventionContext.Provider value={convention}>
      <Content page={props} preference={preference} />
    </ConventionContext.Provider>
  );
}

function Content(input: {
  page: NativePageProps;
  preference: ReturnType<typeof usePreference>;
}): JSX.Element {
  const props = input.page;
  // Toolbar inputs do not change the mounted scope.
  const scope = untracked(() => props.scope);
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
        preference={input.preference}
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
          input={props.input}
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
