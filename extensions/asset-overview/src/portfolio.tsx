import {
  ActionButton,
  type ActionProps,
  ActionRow,
  Caption,
  Choice,
  Stack,
  type ToolbarItem,
} from "naviwealth-sdk/assets/ui";
import { displayAmount, formatNativeAmount } from "naviwealth-sdk/money";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  ContinuousList,
  DesignText,
  DisclosureChevron,
  FocusBand,
  glassStyle,
  Hairline,
  palette,
  pressed,
  Reveal,
  reflowOnChange,
} from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, signal, View } from "nsh";
import { Button } from "nsh/base";
import { AllocationOverview, shareLabel } from "./allocation";
import { Attribution } from "./analysis";
import { ArchiveTail } from "./archive";
import type { AssetPages } from "./continuous";
import { type HeroProps, PortfolioTotals } from "./hero";
import { tr } from "./i18n";
import { useMovement } from "./movement";
import { HoldingRow, Watchlist } from "./watchlist";

type Account = NaviExtension.PortfolioAccount;
type Holding = NaviExtension.PortfolioHolding;
type Portfolio = NaviExtension.PortfolioSummary;

export function emptyPortfolio(data: Portfolio): boolean {
  return !data.has_values && !data.accounts.total && !data.holdings.total && !data.debts.total;
}

const entryTools = [
  {
    label: tr("新建账户"),
    id: "tool-create-account",
    run: { type: "open-asset-tool", tool: "create-account" },
    icon: "plus",
  },
  {
    label: tr("导入账单"),
    id: "tool-statement-import",
    run: { type: "open-asset-tool", tool: "statement-import" },
    icon: "import",
  },
] as const;

/** Occasional tools: the page itself lists only what the owner has. */
export function assetTools(data: Portfolio | undefined, convention?: ActionProps): ToolbarItem {
  return {
    label: tr("更多资产工具"),
    id: "asset-tools",
    menu: [
      // The empty page already offers its two starting points.
      ...(data && !emptyPortfolio(data)
        ? [
            {
              label: tr("转账"),
              id: "tool-transfer",
              icon: "send" as const,
              run: { type: "open-asset-tool" as const, tool: "transfer" as const },
            },
            entryTools[1],
          ]
        : []),
      ...(convention ? [convention] : []),
      {
        label: tr("汇率"),
        icon: "chart",
        id: "tool-exchange-rates",
        run: { type: "open-asset-tool", tool: "exchange-rates" },
      },
      ...(data && !emptyPortfolio(data)
        ? []
        : [
            {
              label: tr("自选证券"),
              icon: "search" as const,
              id: "tool-watchlist",
              run: { type: "open-asset-tool" as const, tool: "watchlist" as const },
            },
          ]),
    ],
  };
}

export const createAccount = entryTools[0];

function GettingStarted() {
  return (
    <FocusBand testID="asset-net-worth" gap={14}>
      <DesignText variant="title">{tr("从账户余额开始")}</DesignText>
      <Caption text={tr("添加账户并确认余额，或导入账单。净资产会随记录更新。")} />
      <ActionButton {...entryTools[0]} variant="primary" />
      <ActionButton {...entryTools[1]} variant="inline" />
    </FocusBand>
  );
}

/** A group's share of all assets and its subtotal; a tap folds its rows. */
function Group(props: {
  id: string;
  title: string;
  share?: string;
  value: NaviExtension.PortfolioSubtotal | null;
  children: JSX.Element;
}) {
  const open = signal(true);
  const amount = () =>
    props.value && props.value.minor !== null ? displayAmount(props.value.minor, "CNY") : "";
  return (
    <Reveal open={open()} gap={0} content={props.children}>
      <Stack gap={2}>
        <Button
          testID={`extension-action-group-${props.id}`}
          accessibilityLabel={[props.title, props.share, amount()].filter(Boolean).join(" ")}
          accessibilityState={{ expanded: open() }}
          onPress={() => open.set(!open())}
          activeStyle={pressed("row")}
          style={{
            minHeight: 48,
            flexDirection: "row",
            alignItems: "center",
            flexWrap: "wrap",
            gap: 8,
            backgroundColor: "transparent",
          }}
        >
          <View style={{ flexGrow: 1, flexDirection: "row", alignItems: "baseline", gap: 8 }}>
            <DesignText variant="headline">{props.title}</DesignText>
            <If when={props.share}>
              <DesignText variant="caption" numeric tone="muted">
                {props.share}
              </DesignText>
            </If>
          </View>
          <View style={{ flexDirection: "row", alignItems: "center", gap: 6 }}>
            <DesignText variant="body" numeric>
              {amount()}
            </DesignText>
            <DisclosureChevron expanded={open()} size={15} />
          </View>
        </Button>
        <If when={amount() !== "" && (props.value?.missing_currencies.length ?? 0) > 0}>
          <Caption text={tr("合计仅含可折算部分")} />
        </If>
      </Stack>
    </Reveal>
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
          <Caption text={unavailable > 0 ? tr("已知未实现盈亏") : tr("浮动盈亏")} />
          <DesignText variant="callout" tone={movement(minor)}>
            {minor === null ? "—" : displayAmount(minor, "CNY", true)}
          </DesignText>
        </View>
        {unavailable > 0 && (
          <Caption
            text={tr("%{unavailable} 个持仓缺少可用报价或汇率，未计入盈亏。", { unavailable })}
          />
        )}
      </Stack>
    );
  };
}

function AccountRow(props: { row: Account; index: number; hidden: boolean }): JSX.Element {
  return () => {
    const { row, index } = props;
    const purposes: Record<NaviExtension.AccountPurpose, string> = {
      cash: tr("现金"),
      wallet: tr("电子钱包"),
      bank: tr("银行账户"),
      brokerage: tr("证券资金"),
      credit: tr("消费信用"),
      loan: tr("借款"),
    };
    const details = [
      row.purpose ? purposes[row.purpose] : "",
      row.archived ? tr("已归档") : "",
      row.balance_minor === null || row.checked_day ? "" : tr("账面变动 · 未核对"),
      row.currency !== "CNY" && !row.fx_day && row.balance_minor !== null
        ? tr("缺少汇率")
        : row.currency === "CNY"
          ? ""
          : row.currency,
    ]
      .filter(Boolean)
      .join(" · ");
    return (
      <ActionRow
        label={row.name}
        sharedTitle={`asset:account:${row.id}`}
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

function RowRule() {
  return (
    <View style={{ marginLeft: 42 }}>
      <Hairline />
    </View>
  );
}

export type Order = NonNullable<Extract<NaviExtension.Query, { type: "portfolio" }>["order"]>;

function HoldingOrder(props: { order: Order; changeOrder: (order: Order) => void }) {
  const p = palette();
  const metrics = [
    { key: "value", label: tr("市值") },
    { key: "gain", label: tr("浮盈") },
    { key: "return", label: tr("盈亏率") },
  ] as const;
  return (
    <View
      testID="extension-control-holding-order"
      style={{ flexDirection: "row", justifyContent: "space-between", flexWrap: "wrap" }}
    >
      {metrics.map(({ key, label }) => {
        const ascending = `${key}-asc` as const;
        const selected = () => props.order === key || props.order === ascending;
        const direction = () => (props.order === ascending ? tr("升序") : tr("降序"));
        return (
          <Button
            testID={`extension-control-holding-order-${key}`}
            accessibilityLabel={`${tr("持仓排序")}: ${label}${selected() ? ` · ${direction()}` : ""}`}
            accessibilityState={{ selected: selected() }}
            onPress={() => props.changeOrder(props.order === key ? ascending : key)}
            activeStyle={pressed("row")}
            style={{
              minHeight: p().touch,
              flex: 1,
              alignItems: "center",
              justifyContent: "center",
              backgroundColor: "transparent",
            }}
          >
            <DesignText variant="label" tone={selected() ? "accent" : "muted"}>
              {label}
              {selected() ? (props.order === ascending ? " ↑" : " ↓") : ""}
            </DesignText>
          </Button>
        );
      })}
    </View>
  );
}

export function PortfolioPage(
  props: HeroProps & {
    headerHeight: number;
    breakdown?: NaviExtension.AssetHistoryBreakdownResult;
    breakdownError: string | null;
    retryBreakdown: () => void;
    analysis: boolean;
    toggleAnalysis: () => void;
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
  const archived = () => data().archived_account_count ?? 0;
  const closed = () => data().closed_holding_count ?? 0;
  const focus = signal("all");
  const sections = computed(() => [
    { value: "all", label: tr("全部") },
    ...(data().accounts.total + archived() ? [{ value: "accounts", label: tr("账户") }] : []),
    ...(data().holdings.total + closed() ? [{ value: "holdings", label: tr("持仓") }] : []),
    ...(data().watchlist?.length ? [{ value: "watch", label: tr("自选") }] : []),
    ...(data().debts.total ? [{ value: "debts", label: tr("负债") }] : []),
  ]);
  const current = () =>
    sections().length > 2 && sections().some((s) => s.value === focus()) ? focus() : "all";
  const show = (key: string) => current() === "all" || current() === key;
  /** Each side of the assets, once there are two to compare. */
  const share = (held: boolean) => {
    const slices = data().allocation.by_type;
    const tenths = slices
      .filter((slice) => (slice.key === "holdings") === held)
      .reduce((total, slice) => total + slice.share_tenths, 0);
    return hidden() || tenths === 0 || tenths === 1000 ? undefined : shareLabel(tenths);
  };
  const settle = reflowOnChange(() => `${hidden()}:${data().quote_refresh}`);
  return (
    <View ref={settle} testID="native-assets-overview" style={{ gap: 16 }}>
      <If when={emptyPortfolio(data())}>
        <GettingStarted />
      </If>
      <If when={!emptyPortfolio(data())}>
        <If
          when={!hidden()}
          else={
            <FocusBand gap={4}>
              <DesignText variant="headline" tone="body">
                {tr("净资产")}
              </DesignText>
              <DesignText variant="title">••••••</DesignText>
            </FocusBand>
          }
        >
          <PortfolioTotals
            data={data()}
            events={
              props.analysis && props.history?.period === props.period
                ? props.breakdown?.events
                : undefined
            }
            history={props.history}
            period={props.period}
            changePeriod={props.changePeriod}
            canHistory={props.canHistory}
            canComplete={props.canComplete}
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
                  ? tr("刷新失败，已有价格仍按原观测日期显示。")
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
      <If when={!hidden() && data().has_values}>
        <Stack gap={4}>
          <View
            style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}
          >
            <DesignText variant="headline">{tr("资产分布")}</DesignText>
            <Button
              testID="extension-action-asset-analysis"
              accessibilityLabel={tr("分析")}
              accessibilityState={{ expanded: props.analysis }}
              onPress={props.toggleAnalysis}
              activeStyle={pressed("row")}
              style={{
                minHeight: p().touch,
                minWidth: p().touch,
                flexDirection: "row",
                alignItems: "center",
                justifyContent: "flex-end",
                gap: 4,
                backgroundColor: "transparent",
              }}
            >
              <DesignText variant="subhead" tone="accent">
                {tr("分析")}
              </DesignText>
              <DisclosureChevron expanded={props.analysis} size={15} />
            </Button>
          </View>
          <AllocationOverview data={data()} expanded={props.analysis} />
        </Stack>
        <If when={props.analysis && props.canComplete && props.canHistory}>
          <If
            when={props.breakdown}
            else={
              props.breakdownError ? (
                <ActionButton
                  label={tr("重新分析")}
                  variant="inline"
                  id="retry-analysis"
                  run={props.retryBreakdown}
                />
              ) : (
                <Caption text={tr("正在读取变动…")} />
              )
            }
          >
            {(result) => <Attribution result={result()} />}
          </If>
        </If>
      </If>
      <View style={{ gap: 12 }}>
        <If when={sections().length > 2}>
          <View
            style={{
              position: "sticky",
              top: props.headerHeight,
              zIndex: 3,
              paddingVertical: 5,
              marginHorizontal: -p().gutter,
              paddingHorizontal: p().gutter,
              ...glassStyle(p(), "pinned"),
            }}
          >
            <Choice
              label={tr("资产列表")}
              controlKey="asset-section"
              options={sections()}
              value={current()}
              onChange={focus.set}
            />
          </View>
        </If>
        <If when={show("accounts") && data().accounts.total + archived() > 0}>
          <Group
            id="accounts"
            title={tr("账户")}
            share={share(false)}
            value={hidden() ? null : data().cash_subtotal}
          >
            <ContinuousList
              items={props.accounts.items()}
              keyExtractor={(item) => item.id}
              resource={props.accounts}
              autoLoad={false}
              testID="accounts"
            >
              {(item, index) => (
                <Stack gap={0}>
                  {index() > 0 && <RowRule />}
                  <AccountRow row={item()} index={index()} hidden={hidden()} />
                </Stack>
              )}
            </ContinuousList>
            <ArchiveTail
              scope={props.scope}
              active={props.active}
              kind="archived-accounts"
              count={archived()}
              hidden={hidden()}
            />
          </Group>
        </If>
        <If when={show("holdings") && data().holdings.total + closed() > 0}>
          <Group
            id="holdings"
            title={tr("投资")}
            share={share(true)}
            value={hidden() ? null : data().holdings_subtotal}
          >
            {!hidden() &&
              (data().holdings.total > 1 || data().unrealized.unavailable_count > 0) && (
                <Unrealized data={data()} />
              )}
            <If when={!hidden() && data().holdings.total > 1}>
              <HoldingOrder order={props.order} changeOrder={props.changeOrder} />
            </If>
            <ContinuousList
              items={props.holdings.items()}
              keyExtractor={(item) => item.id}
              resource={props.holdings}
              autoLoad={false}
              testID="holdings"
            >
              {(item, index) => (
                <Stack gap={0}>
                  {index() > 0 && <Hairline />}
                  <HoldingRow row={item()} index={index()} today={data().day} hidden={hidden()} />
                </Stack>
              )}
            </ContinuousList>
            <ArchiveTail
              scope={props.scope}
              active={props.active}
              kind="closed-holdings"
              count={closed()}
              hidden={hidden()}
            />
          </Group>
        </If>
        <If
          when={show("watch") && (!emptyPortfolio(data()) || (data().watchlist?.length ?? 0) > 0)}
        >
          <Watchlist data={data()} />
        </If>
        <If when={show("debts") && data().debts.total > 0}>
          <Group id="debts" title={tr("负债")} value={hidden() ? null : data().debt_subtotal}>
            <ContinuousList
              items={props.debts.items()}
              keyExtractor={(item) => item.id}
              resource={props.debts}
              autoLoad={false}
              testID="debts"
            >
              {(item, index) => (
                <Stack gap={0}>
                  {index() > 0 && <RowRule />}
                  <AccountRow row={item()} index={index()} hidden={hidden()} />
                </Stack>
              )}
            </ContinuousList>
          </Group>
        </If>
      </View>
    </View>
  );
}
