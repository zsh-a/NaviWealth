import {
  displayAmount,
  displayPrice,
  formatNativeAmount,
  priceChange,
} from "naviwealth-sdk/assets/money";
import {
  ActionButton,
  ActionRow,
  Caption,
  Choice,
  Stack,
  type ToolbarItem,
} from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  ContinuousList,
  DesignText,
  FocusBand,
  Hairline,
  type IconName,
  reflowOnChange,
} from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { signal, View } from "nsh";
import type { AssetPages } from "./continuous";
import { type HeroProps, PortfolioTotals } from "./hero";
import { tr } from "./i18n";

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
export function assetTools(data: Portfolio | undefined): ToolbarItem {
  const open = (
    tool: NaviExtension.AssetTool,
    label: string,
    icon: IconName,
  ): Exclude<ToolbarItem, { menu: unknown }> => ({
    label,
    icon,
    id: `tool-${tool}`,
    run: { type: "open-asset-tool", tool },
  });
  const archived = data?.archived_account_count ?? 0;
  const closed = data?.closed_holding_count ?? 0;
  return {
    label: tr("更多资产工具"),
    id: "asset-tools",
    menu: [
      // The empty page already offers its two starting points.
      ...(data && !emptyPortfolio(data)
        ? [open("statement-import", tr("导入账单"), "import")]
        : []),
      open("prices-and-rates", tr("价格与汇率"), "chart"),
      ...(!data || emptyPortfolio(data) ? [open("watchlist", tr("自选证券"), "eye")] : []),
      ...(archived > 0
        ? [
            open(
              "archived-accounts",
              tr("已归档账户（%{archived_account_count}）", { archived_account_count: archived }),
              "wallet",
            ),
          ]
        : []),
      ...(closed > 0
        ? [
            open(
              "closed-holdings",
              tr("已清仓持仓（%{closed_holding_count}）", { closed_holding_count: closed }),
              "clock",
            ),
          ]
        : []),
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
      <ActionButton {...entryTools[1]} variant="quiet" />
    </FocusBand>
  );
}

function GroupHeader(props: {
  title: string;
  count: number;
  value: NaviExtension.PortfolioSubtotal | null;
}) {
  return () => {
    const { title, count, value } = props;
    return (
      <Stack gap={6}>
        <View
          style={{
            flexDirection: "row",
            justifyContent: "space-between",
            alignItems: "baseline",
            flexWrap: "wrap",
            gap: 8,
          }}
        >
          <View style={{ flexDirection: "row", alignItems: "baseline", gap: 8 }}>
            <DesignText variant="headline">{title}</DesignText>
            {count > 1 && <Caption text={String(count)} />}
          </View>
          {count > 1 && value && value.minor !== null && (
            <DesignText variant="body" numeric>
              {displayAmount(value.minor, "CNY")}
            </DesignText>
          )}
        </View>
        {count > 1 && value && value.minor !== null && value.missing_currencies.length > 0 && (
          <Caption text={tr("合计仅含可折算部分")} />
        )}
      </Stack>
    );
  };
}

function Unrealized(props: { data: Portfolio }): JSX.Element {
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
          <Caption text={unavailable > 0 ? tr("已知未实现盈亏") : tr("未实现盈亏")} />
          <DesignText
            variant="callout"
            tone={
              minor && BigInt(minor) > 0n ? "gain" : minor && BigInt(minor) < 0n ? "loss" : "muted"
            }
          >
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
      row.purpose
        ? purposes[row.purpose]
        : row.kind === "liability"
          ? tr("负债账户")
          : tr("资金账户"),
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
        subtitle={details}
        value={
          row.balance_minor === null
            ? tr("未设置余额")
            : props.hidden
              ? "••••"
              : formatNativeAmount(row.balance_minor, row.currency)
        }
        icon={row.kind === "liability" ? "card" : row.purpose === "bank" ? "bank" : "wallet"}
        id={`${row.kind === "liability" ? "debt" : "account"}-${index}`}
        run={{ type: "open-account", id: row.id }}
      />
    );
  };
}

function venue(row: Holding): string | undefined {
  switch (row.binding?.market) {
    case "hk_stock":
      return tr("港");
    case "us_stock":
      return tr("美");
    case "cn_a":
      return /^[56]/.test(row.binding.symbol)
        ? tr("沪")
        : /^[013]/.test(row.binding.symbol)
          ? tr("深")
          : tr("北");
    default:
      return undefined;
  }
}

/** The current session's move, or the dated evidence when there is none. */
export function dayMove(row: Holding, today: string) {
  if (row.price_scaled === null || row.quote_day === null) {
    return { text: tr("暂无报价"), tone: "muted" as const };
  }
  if (!row.previous_close) {
    const manual = row.quote_source === "manual" ? tr("手动 · ") : "";
    return { text: manual + civilDate(row.quote_day), tone: "muted" as const };
  }
  const move = priceChange(row.previous_close.price_scaled, row.price_scaled);
  const day = row.quote_day === today ? tr("今日") : civilDate(row.quote_day);
  return { text: `${day} ${move.percent}`, tone: move.tone };
}

function SecurityRow(props: {
  row: Holding;
  today: string;
  id: string;
  hidden?: boolean;
  /** Without a position the trailing figure is the price itself. */
  watched?: boolean;
}): JSX.Element {
  return () => {
    const { row } = props;
    const move = dayMove(row, props.today);
    const price = row.price_scaled === null ? null : displayPrice(row.price_scaled, row.currency);
    return (
      <ActionRow
        label={row.name}
        subtitle={
          [
            row.binding?.symbol,
            !props.watched && (price ? tr("现价 %{price}", { price }) : tr("成本估值")),
            !props.watched && row.currency !== "CNY" && !row.fx_day && tr("缺少汇率"),
          ]
            .filter(Boolean)
            .join(" · ") || undefined
        }
        value={
          props.watched
            ? (price ?? "—")
            : props.hidden
              ? "••••"
              : formatNativeAmount(row.value_minor, row.currency)
        }
        valueDetail={move.text}
        valueDetailTone={move.tone}
        badge={venue(row)}
        icon="chart"
        sharedTitle={`asset:holding:${row.id}`}
        id={props.id}
        run={{ type: "open-holding", id: row.id }}
      />
    );
  };
}

type Group = "all" | "accounts" | "investments" | "debts";

function Watchlist(props: { data: Portfolio }) {
  const rows = () => props.data.watchlist ?? [];
  return (
    <Stack gap={6}>
      <If when={rows().length > 0}>
        <GroupHeader title={tr("自选")} count={rows().length} value={null} />
      </If>
      <Stack gap={0} testID="watched-securities">
        <Each of={rows()} key={(row) => row.id}>
          {(row, index) => (
            <Stack gap={0}>
              <SecurityRow row={row()} today={props.data.day} id={`watched-${index()}`} watched />
              <RowRule />
            </Stack>
          )}
        </Each>
        <ActionRow
          id="watchlist"
          label={rows().length > 0 ? tr("管理自选") : tr("自选证券")}
          run={{ type: "open-asset-tool", tool: "watchlist" }}
        />
      </Stack>
    </Stack>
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
    hidden: boolean;
    accounts: AssetPages<Account>;
    holdings: AssetPages<Holding>;
    debts: AssetPages<Account>;
  },
): JSX.Element {
  const data = () => props.data;
  const hidden = () => props.hidden;
  const chosen = signal<Group>("all");
  const groups = () => [
    { value: "all" as const, label: tr("全部") },
    ...(data().accounts.total > 0 ? [{ value: "accounts" as const, label: tr("账户") }] : []),
    { value: "investments" as const, label: tr("投资") },
    ...(data().debts.total > 0 ? [{ value: "debts" as const, label: tr("负债") }] : []),
  ];
  // Archiving the last row of a group returns to the whole list.
  const group = () => (groups().some((item) => item.value === chosen()) ? chosen() : "all");
  const shows = (value: Group) => group() === "all" || group() === value;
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
            dimension={props.dimension}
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
              variant="quiet"
              size="compact"
              label={tr("重试刷新价格")}
              id="retry-portfolio-quotes"
              run={{ type: "retry-portfolio-quotes" }}
            />
          </If>
        </View>
      </If>
      <If when={!emptyPortfolio(data())}>
        <Choice
          controlKey="asset-group"
          label={tr("资产分类")}
          value={group()}
          options={groups()}
          onChange={chosen.set}
        />
      </If>
      <View style={{ gap: 28 }}>
        <If when={shows("accounts") && data().accounts.total > 0}>
          <Stack gap={6}>
            <GroupHeader
              title={tr("账户")}
              count={data().accounts.total}
              value={hidden() ? null : data().cash_subtotal}
            />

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
          </Stack>
        </If>
        <If when={shows("investments") && data().holdings.total > 0}>
          <Stack gap={6}>
            <GroupHeader
              title={tr("持仓")}
              count={data().holdings.total}
              value={hidden() ? null : data().holdings_subtotal}
            />

            {!hidden() &&
              (data().holdings.total > 1 || data().unrealized.unavailable_count > 0) && (
                <Unrealized data={data()} />
              )}
            <ContinuousList
              items={props.holdings.items()}
              keyExtractor={(item) => item.id}
              resource={props.holdings}
              autoLoad={false}
              testID="holdings"
            >
              {(item, index) => (
                <Stack gap={0}>
                  {index() > 0 && <RowRule />}
                  <SecurityRow
                    row={item()}
                    today={data().day}
                    id={`holding-${index()}`}
                    hidden={hidden()}
                  />
                </Stack>
              )}
            </ContinuousList>
          </Stack>
        </If>
        <If when={group() === "investments"}>
          <Watchlist data={data()} />
        </If>
        <If when={shows("debts") && data().debts.total > 0}>
          <Stack gap={6}>
            <GroupHeader
              title={tr("负债")}
              count={data().debts.total}
              value={hidden() ? null : data().debt_subtotal}
            />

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
          </Stack>
        </If>
      </View>
    </View>
  );
}
