import type { AssetPageProps } from "naviwealth-sdk/assets/page-tools";
import { actionOwner, useCommand } from "naviwealth-sdk/assets/page-tools";
import { Page as AssetScreen, Caption, type ToolbarItem } from "naviwealth-sdk/assets/ui";
import type { Inspection } from "naviwealth-sdk/charts/trend";
import { Contribution } from "naviwealth-sdk/contributions";
import { usePageGroup, useQuery } from "naviwealth-sdk/queries";
import type { NativePageProps } from "naviwealth-sdk/runtime";
import { setPreference, usePreference } from "naviwealth-sdk/storage";
import type { NaviExtension } from "naviwealth-sdk/types";
import { QueryContent, Screen, seriesSelection, TabQueryContent } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, signal, untracked } from "nsh";
import { ACCOUNT_PAGE_SIZE, AccountPage } from "./account";
import { CashFlowScreen } from "./cash-flow";
import { categories, emptyPortfolio } from "./categories";
import { type DirectoryPanel, DirectorySheet } from "./directory";
import { type HeroPeriod, heroHistory, heroQuery, observedHistory } from "./history";
import { HoldingScreen } from "./holding";
import { tr } from "./i18n";
import { usePortfolioLayout } from "./layout";
import { type Convention, ConventionContext } from "./movement";
import { NetWorthHistoryScreen, SnapshotScreen } from "./net-worth-history";
import { PortfolioPage } from "./portfolio";
import { addTools, assetTools } from "./toolbar";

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
    canReadFullHistory: boolean;
    preference: ReturnType<typeof usePreference>;
  },
) {
  const native = useCommand(EXT, props);
  const active = () => props.active !== false;
  const first = { offset: 0, limit: PAGE_SIZE };
  const { settings, update, ready } = usePortfolioLayout(() => props.scope, native.error.set);
  const order = computed(() => settings().order);
  const request = (
    kind: "accounts" | "holdings" | "debts",
    page: NaviExtension.PageRequest,
  ): NaviExtension.Query => ({
    type: "portfolio",
    currency: settings().currency,
    order: order(),
    accounts: kind === "accounts" ? page : first,
    holdings: kind === "holdings" ? page : first,
    debts: kind === "debts" ? page : first,
  });
  const portfolio = usePageGroup<NaviExtension.PortfolioSummary>(
    EXT,
    () => props.scope,
    () => request("accounts", first),
    () => active() && ready(),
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
  const sections = computed(() => categories(portfolio.display()));
  const section = computed(
    () =>
      sections().find((item) => item.value === settings().section)?.value ??
      sections()[0]?.value ??
      "",
  );
  const headerHeight = signal(48);
  const period = signal<HeroPeriod>("month");
  const hidden = signal(false);
  const panel = signal<DirectoryPanel>(null);
  const history = useQuery<NaviExtension.PortfolioHistory | NaviExtension.AssetHistoryResult>(
    EXT,
    () => props.scope,
    () => {
      const data = portfolio.display();
      return data && props.canHistory ? heroQuery(period(), data.day, data.currency) : null;
    },
    () => active() && !hidden() && !!portfolio.display()?.has_values,
    () => portfolio.display()?.currency ?? "",
  );
  const heroTrend = computed(() => heroHistory(history.display(), period()));
  const inspection = seriesSelection<Inspection | null>(
    () => (hidden() ? undefined : heroTrend()?.period),
    null,
  );
  const points = computed(() => observedHistory(heroTrend()));
  // Change since yesterday, attributed by the same rules as Review.
  const todayChange = useQuery<NaviExtension.AssetHistoryBreakdownResult>(
    EXT,
    () => props.scope,
    () => {
      const data = portfolio.display();
      return data && props.canReadFullHistory
        ? {
            type: "asset-history-breakdown",
            period: "day",
            end: data.day,
            currency: data.currency,
            page: { offset: 0, limit: 1 },
          }
        : null;
    },
    () => active() && !hidden() && !!portfolio.display()?.has_values,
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
    const from = points()[0]?.day;
    const to = inspection()?.day ?? data?.day;
    if (!data || emptyPortfolio(data)) {
      return data?.watchlist.length ? [addTools("all"), assetTools(data)] : [assetTools(data)];
    }
    return [
      {
        label: hidden() ? tr("显示金额") : tr("隐藏金额"),
        id: hidden() ? "show-amounts" : "hide-amounts",
        icon: hidden() ? ("eye" as const) : ("eye-off" as const),
        run: () => hidden.set(!hidden()),
      },
      addTools(section()),
      assetTools(
        data,
        {
          label:
            convention() === "red"
              ? tr("切换为绿涨红跌")
              : convention() === "green"
                ? tr("切换为单色涨跌")
                : tr("切换为红涨绿跌"),
          id: "change-convention",
          icon: "settings",
          disabled: changing() || props.preference.data() === undefined,
          run: () => void cycleConvention(),
        },
        from &&
          to &&
          from < to &&
          props.canReadFullHistory &&
          !hidden() &&
          !history.previous() &&
          !portfolio.previous()
          ? {
              label: tr("解读变动"),
              id: "ask-asset-change",
              icon: "sparkle",
              run: {
                type: "ask-asset",
                question: { type: "change" },
                from,
                to,
                currency: data.currency,
              },
            }
          : undefined,
        () => panel.set("search"),
      ),
    ];
  });
  return actionOwner(props, native, () => (
    <AssetScreen onHeaderHeight={headerHeight.set} title={tr("资产")} toolbar={toolbarTools()}>
      <TabQueryContent
        query={portfolio}
        render={(data) => (
          <PortfolioPage
            headerHeight={headerHeight()}
            checkValuation={() => panel.set("checks")}
            order={order()}
            changeOrder={(order) => void update({ order })}
            sections={sections()}
            section={section()}
            select={(section) => void update({ section })}
            position={settings().position}
            move={(position) => void update({ position })}
            hidden={hidden()}
            data={data()}
            history={heroTrend()}
            points={points()}
            inspection={inspection}
            changeCurrency={(currency) => void update({ currency })}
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
            canReadFullHistory={props.canReadFullHistory}
            scope={props.scope}
            active={active()}
          />
        )}
      />
      <DirectorySheet
        scope={props.scope}
        active={active()}
        hidden={hidden()}
        panel={panel}
        currency={settings().currency}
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
    period: period(),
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
        input={props.input}
        scope={props.scope}
        active={props.active}
        canPortfolio={props.granted.includes("read-portfolio")}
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
        canReadFullHistory={props.granted.includes("read-asset-history")}
      />
    );
  }
  const feature: Feature = scope;
  switch (feature.route) {
    case "cash-flow":
      return (
        <CashFlowScreen
          scope={props.scope}
          active={props.active}
          id={scopeId(feature)}
          day={String(feature.params.day)}
        />
      );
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
