import {
  ActionButton,
  ActionRow,
  AssetActions,
  assetDate,
  Caption,
  Choice,
  HistoryDisclosure,
  InfoRow,
  Stack,
} from "naviwealth-sdk/assets/ui";
import { displayAmount, formatNativeAmount } from "naviwealth-sdk/money";
import { useQuery } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  ContinuousList,
  DesignIcon,
  DesignText,
  FocusBand,
  Hairline,
  palette,
  pressed,
  reflowOnChange,
  TaskSheet,
} from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, signal, View } from "nsh";
import { Button } from "nsh/base";
import { ArchiveTail } from "./archive";
import { type categories, emptyPortfolio } from "./categories";
import type { AssetPages } from "./continuous";
import { DirectoryRows } from "./directory";
import { type HeroProps, PortfolioTotals } from "./hero";
import { Holdings, type Order } from "./holdings";
import { tr } from "./i18n";
import { useForecastPeriod } from "./layout";
import { useMovement } from "./movement";
import { entryTools } from "./toolbar";
import { Watchlist } from "./watchlist";

type Account = NaviExtension.PortfolioAccount;
type Holding = NaviExtension.PortfolioHolding;
type Portfolio = NaviExtension.PortfolioSummary;

function GettingStarted() {
  return (
    <FocusBand testID="asset-net-worth" gap={14}>
      <DesignText variant="title">{tr("从账户余额开始")}</DesignText>
      <ActionButton {...entryTools[0]} variant="primary" />
      <ActionButton {...entryTools[1]} variant="inline" />
    </FocusBand>
  );
}

/** Summary headings lead to the complete category, including its archive. */
function Group(props: {
  id: string;
  title: string;
  select?: () => void;
  currency: string;
  value: NaviExtension.PortfolioSubtotal | null;
  children: JSX.Element;
}) {
  const amount = () =>
    props.value?.minor != null ? displayAmount(props.value.minor, props.currency) : "";
  return (
    <Stack gap={2}>
      <Button
        testID={`extension-action-group-${props.id}`}
        disabled={!props.select}
        onPress={() => props.select?.()}
        activeStyle={pressed("row")}
        style={{
          minHeight: 44,
          flexDirection: "row",
          alignItems: "center",
          gap: 6,
          backgroundColor: "transparent",
        }}
      >
        <View style={{ flex: 1 }}>
          <DesignText variant="headline">{props.title}</DesignText>
        </View>
        <DesignText variant="callout" numeric>
          {amount()}
        </DesignText>
        <If when={!!props.select}>
          <DesignIcon icon="chevron" size={15} tone="muted" />
        </If>
      </Button>
      <If when={amount() !== "" && (props.value?.missing_currencies.length ?? 0) > 0}>
        <Caption text={tr("合计仅含可折算部分")} />
      </If>
      {props.children}
    </Stack>
  );
}

function Unrealized(props: { data: Portfolio }): JSX.Element {
  const movement = useMovement();
  return () => {
    const { data } = props;
    const { minor, unavailable_count: unavailable } = data.unrealized;
    return (
      <Stack gap={4}>
        <View
          style={{
            flexDirection: "row",
            justifyContent: "space-between",
            alignItems: "baseline",
            flexWrap: "wrap",
            gap: 4,
          }}
        >
          <DesignText variant="subhead" tone="muted">
            {unavailable > 0 ? tr("已知未实现盈亏") : tr("浮盈")}
          </DesignText>
          <DesignText variant="callout" numeric tone={movement(minor)}>
            {minor === null ? "—" : displayAmount(minor, data.currency, true)}
          </DesignText>
        </View>
        {unavailable > 0 && (
          <Caption text={tr("%{unavailable} 项缺报价或汇率，未计入盈亏", { unavailable })} />
        )}
      </Stack>
    );
  };
}

function AccountRow(props: {
  row: Account;
  index: number;
  hidden: boolean;
  portfolio: Portfolio;
}): JSX.Element {
  return () => {
    const { row, index } = props;
    const unchecked = row.balance_minor !== null && !row.checked_day;
    const { currency, missing_currencies } = props.portfolio;
    const missingRate =
      row.balance_minor !== null &&
      row.balance_minor !== "0" &&
      row.currency !== currency &&
      (missing_currencies.includes(row.currency) || missing_currencies.includes(currency));
    const details = [
      row.archived ? tr("已归档") : "",
      unchecked ? tr("账面变动") : "",
      missingRate ? tr("缺少汇率") : "",
      row.currency !== "CNY" && (row.balance_minor === null || props.hidden) ? row.currency : "",
    ]
      .filter(Boolean)
      .join(" · ");
    return (
      <ActionRow
        label={row.name}
        sharedTitle={`asset:account:${row.id}`}
        accessibilityLabel={unchecked ? [row.name, tr("账面变动 · 未核对")].join(" · ") : row.name}
        subtitle={details || undefined}
        value={
          row.balance_minor === null
            ? tr("未设置余额")
            : props.hidden
              ? "••••"
              : formatNativeAmount(row.balance_minor, row.currency)
        }
        icon={
          row.kind === "liability"
            ? "card"
            : row.purpose === "bank"
              ? "bank"
              : row.purpose === "brokerage"
                ? "chart"
                : "wallet"
        }
        id={`${row.kind === "liability" ? "debt" : "account"}-${index}`}
        run={{ type: "open-account", id: row.id }}
      />
    );
  };
}

function CashAvailable(props: {
  active: boolean;
  day: string;
  scope: NaviExtension.Scope;
  data: Portfolio["liquidity"];
  currency: NaviExtension.CurrencyCode;
  accounts: AssetPages<Account>;
  debts: AssetPages<Account>;
}) {
  const open = signal(false);
  const pick = signal<"accounts" | "debts" | null>(null);
  const run = AssetActions();
  const period = useForecastPeriod(() => props.scope);
  const risk = useQuery<NaviExtension.CashRiskResult>(
    "asset-overview",
    () => props.scope,
    () => ({ type: "cash-risk", days: Number(period.value()) }),
    () => props.active && open() && period.ready(),
  );
  const warning = computed(() => {
    const account = risk.data()?.account;
    if (!account?.gap || !open()) {
      return null;
    }
    return {
      id: account.id,
      label: `${account.name} · ${assetDate(account.gap.day)}`,
      value: displayAmount(String(-BigInt(account.gap.minor)), account.currency),
    };
  });
  const amount = (minor?: string | null) =>
    minor == null ? "—" : formatNativeAmount(minor, props.currency);
  const available = () => props.data?.available_minor;
  const hasCommitments = () =>
    !!props.data && (props.data.reserved_minor !== "0" || props.data.upcoming_minor !== "0");
  const list = () => (pick() === "debts" ? props.debts : props.accounts);
  const rows = () =>
    list()
      .items()
      .filter((item) => !item.archived);
  const pickerValue = ({ checked_day, balance_minor, currency }: Account) =>
    checked_day && balance_minor !== null ? formatNativeAmount(balance_minor, currency) : currency;
  const manage = (item: Account) => {
    pick.set(null);
    run({ type: "account-action", id: item.id, target: { type: "manage-plan" } });
  };
  const configure = (kind: "accounts" | "debts") => {
    const resource = props[kind];
    const items = resource.items().filter((item) => !item.archived);
    if (!resource.hasMore() && items.length === 1) {
      manage(items[0]);
    } else if (!resource.hasMore() && items.length === 0) {
      run({
        type: "open-asset-tool",
        tool: kind === "accounts" ? "create-account" : "create-debt",
      });
    } else {
      pick.set(kind);
    }
  };
  return (
    <>
      <HistoryDisclosure
        id="liquid-cash"
        title={tr("预计可用")}
        value={
          props.data?.available_minor == null
            ? "—"
            : displayAmount(props.data.available_minor, props.currency)
        }
        subtitle={available() == null ? tr("待核对余额或汇率") : undefined}
        expanded={open()}
        toggle={() => open.set(!open())}
      >
        <ActionRow
          label={tr("现金流预测")}
          id="open-forecast"
          icon="chart"
          subtitle={warning()?.label}
          valueDetail={warning() ? tr("预计缺口") : undefined}
          value={warning()?.value}
          valueTone="caution"
          run={{
            type: "open-page",
            route: "cash-flow",
            params: { id: warning()?.id ?? "", day: "" },
          }}
        />
        <Hairline />
        <If when={hasCommitments()}>
          <InfoRow label={tr("已核对资金")} value={amount(props.data?.cash_minor)} />
        </If>
        <ActionRow
          id="manage-reserves"
          subtitle={props.data?.single_reserve ?? undefined}
          label={tr("资金预留")}
          value={
            props.data && props.data.reserved_minor !== "0"
              ? amount(props.data.reserved_minor)
              : undefined
          }
          run={() => configure("accounts")}
        />
        <ActionRow
          id="manage-repayments"
          label={tr("还款计划")}
          value={
            props.data && props.data.upcoming_minor !== "0"
              ? amount(props.data.upcoming_minor)
              : undefined
          }
          subtitle={
            props.data?.single_repayment
              ? `${props.data.single_repayment.name} · ${assetDate(props.data.single_repayment.day)}`
              : undefined
          }
          valueDetail={
            props.data && !props.data.single_repayment && props.data.upcoming_minor !== "0"
              ? tr("30 天内待还")
              : undefined
          }
          run={() => configure("debts")}
        />
        <If when={props.data?.has_breakdown}>
          <DirectoryRows
            scope={props.scope}
            filter={{ type: "commitments" }}
            include={(row) =>
              row.issue === "reserve" ? !props.data?.single_reserve : !props.data?.single_repayment
            }
            currency={props.currency}
          />
        </If>
        <If when={!!props.data}>
          <Hairline />
          <ActionRow
            label={tr("解读可用资金")}
            id="ask-liquidity"
            icon="sparkle"
            run={{
              type: "ask-asset",
              question: { type: "liquidity" },
              from: props.day,
              to: props.day,
              currency: props.currency,
            }}
          />
        </If>
      </HistoryDisclosure>
      <TaskSheet
        id="cash-plan-picker"
        mode="compact"
        title={pick() === "debts" ? tr("选择负债") : tr("选择资金账户")}
        open={pick() !== null}
        close={() => pick.set(null)}
        closeLabel={tr("关闭")}
      >
        <ContinuousList
          items={rows()}
          resource={list()}
          autoLoad={false}
          testID="plan-accounts"
          keyExtractor={(a) => a.id}
        >
          {(a, i) => (
            <ActionRow
              id={`plan-account-${i()}`}
              label={a().name}
              value={pickerValue(a())}
              run={() => manage(a())}
            />
          )}
        </ContinuousList>
      </TaskSheet>
    </>
  );
}
function RowRule() {
  return (
    <View style={{ marginLeft: 42 }}>
      <Hairline />
    </View>
  );
}

export function PortfolioPage(
  props: HeroProps & {
    headerHeight: number;
    sections: ReturnType<typeof categories>;
    section: string;
    select: (key: string) => void;
    position: number;
    move: (position: number) => void;
    order: Order;
    changeOrder: (order: Order) => void;
    scope: NaviExtension.Scope;
    active: boolean;
    hidden: boolean;
    accounts: AssetPages<Account>;
    holdings: AssetPages<Holding>;
    debts: AssetPages<Account>;
  },
): JSX.Element {
  const data = () => props.data;
  const p = palette();
  const hidden = () => props.hidden;
  const inspection = props.inspection;
  const historical = () =>
    inspection()?.key === props.history?.period &&
    !!inspection() &&
    inspection()?.day !== data().day;
  const archived = () => data().archived_account_count ?? 0;
  const closed = () => data().closed_holding_count ?? 0;
  const summary = () => props.section === "all";
  const show = (key: string) => props.section === key || (summary() && key !== "watch");
  // A single category in the base currency would repeat the headline figure.
  const onlyGroup = computed(
    () =>
      [data().accounts, data().holdings, data().debts].filter((group) => group.total > 0).length ===
      1,
  );
  const subtotal = (value: NaviExtension.PortfolioSubtotal) => {
    const repeatsTotal =
      onlyGroup() &&
      !historical() &&
      !value.missing_currencies.length &&
      value.minor === data().net_minor;
    return hidden() || repeatsTotal ? null : value;
  };
  const categoryHeight = signal(48);
  const settle = reflowOnChange(() => `${hidden()}:${data().quote_refresh}`);
  return (
    <View ref={settle} testID="native-assets-overview" style={{ gap: 12 }}>
      <If when={emptyPortfolio(data()) && !data().watchlist.length}>
        <GettingStarted />
      </If>
      <If when={!emptyPortfolio(data())}>
        <If
          when={!hidden()}
          else={
            <Stack gap={4}>
              <DesignText variant="headline" tone="body">
                {tr("净资产")}
              </DesignText>
              <DesignText variant="title">••••••</DesignText>
            </Stack>
          }
        >
          <PortfolioTotals
            scope={props.scope}
            active={props.active}
            points={props.points}
            changeCurrency={props.changeCurrency}
            checkValuation={props.checkValuation}
            inspection={inspection}
            data={data()}
            history={props.history}
            period={props.period}
            changePeriod={props.changePeriod}
            canHistory={props.canHistory}
            canReadFullHistory={props.canReadFullHistory}
            historyLoading={props.historyLoading}
            historyError={props.historyError}
            historyRetry={props.historyRetry}
            todayChange={props.todayChange}
          />
        </If>
      </If>
      <If when={data().quote_refresh === "loading" || data().quote_refresh === "failed"}>
        <View style={{ flexDirection: "row", alignItems: "center", gap: 8, minHeight: 40 }}>
          <View style={{ flex: 1 }}>
            <Caption
              text={
                data().quote_refresh === "failed"
                  ? tr("刷新失败，显示上次报价")
                  : tr("正在刷新价格…")
              }
            />
          </View>
          <If when={data().quote_refresh === "failed"}>
            <ActionButton
              variant="inline"
              size="compact"
              label={tr("重试刷新价格")}
              id="retry-portfolio-quotes"
              run={{ type: "retry-portfolio-quotes" }}
            />
          </If>
        </View>
      </If>
      <View testID="asset-list" style={{ gap: 12 }}>
        <If when={props.sections.length > 1}>
          <View
            onLayout={(e) => categoryHeight.set(e.bounds.size.height)}
            style={{
              position: "sticky",
              top: props.headerHeight,
              zIndex: 3,
              paddingVertical: 5,
              marginHorizontal: -p().gutter,
              paddingHorizontal: p().gutter,
              ...p().glass.pinned,
            }}
          >
            <Choice
              label={tr("资产列表")}
              controlKey="asset-section"
              options={props.sections}
              value={props.section}
              onChange={props.select}
            />
          </View>
        </If>
        <If when={show("holdings") && data().holdings.total + (summary() ? 0 : closed()) > 0}>
          <Group
            currency={data().currency}
            id="holdings"
            title={historical() ? tr("当前持仓") : tr("持仓")}
            select={summary() ? () => props.select("holdings") : undefined}
            value={subtotal(data().holdings_subtotal)}
          >
            {!hidden() &&
              ((!summary() && data().holdings.total > 1) ||
                data().unrealized.unavailable_count > 0) && <Unrealized data={data()} />}
            <Holdings
              stickyTop={props.headerHeight + (props.sections.length > 1 ? categoryHeight() : 0)}
              summary={summary()}
              position={props.position}
              move={props.move}
              holdings={props.holdings}
              count={data().holdings.total}
              today={data().day}
              hidden={hidden()}
              order={props.order}
              changeOrder={props.changeOrder}
            />
            <If when={!summary()}>
              <ArchiveTail
                scope={props.scope}
                active={props.active}
                kind="closed-holdings"
                count={closed()}
                hidden={hidden()}
              />
            </If>
          </Group>
        </If>
        <If when={show("accounts") && data().accounts.total + (summary() ? 0 : archived()) > 0}>
          <Group
            currency={data().currency}
            id="accounts"
            title={historical() ? tr("当前账户") : tr("账户")}
            select={summary() ? () => props.select("accounts") : undefined}
            value={subtotal(data().cash_subtotal)}
          >
            <If when={!hidden()}>
              <CashAvailable
                active={props.active}
                day={data().day}
                scope={props.scope}
                data={data().liquidity}
                currency={data().currency}
                accounts={props.accounts}
                debts={props.debts}
              />
            </If>
            <ContinuousList
              items={summary() ? props.accounts.items().slice(0, 3) : props.accounts.items()}
              keyExtractor={(item) => item.id}
              resource={summary() ? undefined : props.accounts}
              autoLoad={false}
              testID="accounts"
            >
              {(item, index) => (
                <Stack gap={0}>
                  {index() > 0 && <RowRule />}
                  <AccountRow row={item()} index={index()} hidden={hidden()} portfolio={data()} />
                </Stack>
              )}
            </ContinuousList>
            <If when={!summary()}>
              <ArchiveTail
                scope={props.scope}
                active={props.active}
                kind="archived-accounts"
                count={archived()}
                hidden={hidden()}
              />
            </If>
          </Group>
        </If>
        <If when={show("watch") && (!emptyPortfolio(data()) || data().watchlist.length > 0)}>
          <Watchlist data={data()} />
        </If>
        <If when={show("debts") && data().debts.total > 0}>
          <Group
            currency={data().currency}
            select={summary() ? () => props.select("debts") : undefined}
            id="debts"
            title={historical() ? tr("当前负债") : tr("负债")}
            value={subtotal(data().debt_subtotal)}
          >
            <ContinuousList
              items={summary() ? props.debts.items().slice(0, 3) : props.debts.items()}
              keyExtractor={(item) => item.id}
              resource={summary() ? undefined : props.debts}
              autoLoad={false}
              testID="debts"
            >
              {(item, index) => (
                <Stack gap={0}>
                  {index() > 0 && <RowRule />}
                  <AccountRow row={item()} index={index()} hidden={hidden()} portfolio={data()} />
                </Stack>
              )}
            </ContinuousList>
          </Group>
        </If>
      </View>
    </View>
  );
}
