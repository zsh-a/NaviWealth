import { percentTenths } from "naviwealth-sdk/assets/format";
import { displayAmount, formatNativeAmount } from "naviwealth-sdk/assets/money";
import type { Inspection } from "naviwealth-sdk/assets/trend";
import {
  ActionButton,
  ActionRow,
  AssetActions,
  Caption,
  MoneyMetric,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import { civilDate } from "naviwealth-sdk/format";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  ContinuousList,
  DesignIcon,
  DesignText,
  DisclosureChevron,
  FocusBand,
  Hairline,
  pressed,
  Reveal,
  reflowOnChange,
} from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, fontScale, signal, View } from "nsh";
import { Button } from "nsh/base";
import { AllocationOverview } from "./allocation";
import type { AssetPages } from "./continuous";
import { Comparison, HistoryOverview, type HistoryPoint, type PeriodComparison } from "./history";
import { tr } from "./i18n";

type Account = NaviExtension.PortfolioAccount;
type Holding = NaviExtension.PortfolioHolding;
type Portfolio = NaviExtension.PortfolioSummary;

export function emptyPortfolio(data: Portfolio): boolean {
  return !data.has_values && !data.accounts.total && !data.holdings.total && !data.debts.total;
}

export const entryTools = [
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

function knownBalance(data: Portfolio): boolean {
  return (
    data.has_values &&
    [data.cash_subtotal, data.holdings_subtotal, data.debt_subtotal].some(
      (subtotal) => subtotal.minor !== null,
    )
  );
}

type HeroProps = {
  data: Portfolio;
  history: () => HistoryPoint[];
  canHistory: boolean;
  historyLoading: boolean;
  historyError: string | null;
  historyRetry: () => void;
  todayChange: NaviExtension.AssetHistoryBreakdownResult | null;
  hasTrend: boolean;
};

/** Today's change since yesterday: market moves vs. money in and out. */
function TodayChange(props: { result: NaviExtension.AssetHistoryBreakdownResult | null }) {
  const expanded = signal(false);
  return () => {
    const result = props.result;
    const c = result?.contributions;
    if (result?.status !== "complete" || result.change_minor === null || !c) {
      return null;
    }
    const sum = (...values: string[]) => values.reduce((total, v) => total + BigInt(v), 0n);
    const change = BigInt(result.change_minor);
    const parts = [
      [tr("行情"), sum(c.investment_minor, c.exchange_minor)],
      [tr("收支"), sum(c.income_minor, c.spending_minor)],
      [tr("其他"), sum(c.openings_minor, c.adjustments_minor)],
    ].filter(([, value]) => value !== 0n) as [string, bigint][];
    if (change === 0n && !parts.length) {
      return null;
    }
    const tone = (value: bigint) => (value > 0n ? "gain" : value < 0n ? "loss" : "muted");
    return (
      <View testID="asset-today-change" style={{ gap: 4 }}>
        <Reveal
          open={parts.length > 1 && expanded()}
          gap={4}
          content={
            <Stack gap={4}>
              {parts.map(([label, value]) => (
                <View
                  style={{
                    flexDirection: "row",
                    justifyContent: "space-between",
                    flexWrap: "wrap",
                    gap: 6,
                  }}
                >
                  <Caption text={label} />
                  <DesignText numeric variant="subhead" tone={tone(value)}>
                    {displayAmount(value.toString(), "CNY", true)}
                  </DesignText>
                </View>
              ))}
            </Stack>
          }
        >
          <Button
            accessibilityState={{ expanded: parts.length > 1 && expanded() }}
            disabled={parts.length < 2}
            onPress={() => expanded.set(!expanded())}
            activeStyle={pressed("row")}
            style={{
              flexDirection: "row",
              alignItems: "center",
              gap: 6,
              flexWrap: "wrap",
              minHeight: parts.length > 1 ? 48 : 0,
              backgroundColor: "transparent",
            }}
          >
            <DesignText variant="caption" tone="muted">
              {parts.length === 1 ? tr("今日 · %{source}", { source: parts[0][0] }) : tr("今日")}
            </DesignText>
            <DesignText numeric variant="callout" tone={tone(change)}>
              {displayAmount(change.toString(), "CNY", true)}
            </DesignText>
            {parts.length > 1 && <DisclosureChevron expanded={expanded()} size={13} />}
          </Button>
        </Reveal>
      </View>
    );
  };
}

function PortfolioTotals(props: HeroProps): JSX.Element {
  const data = () => props.data;
  const partial = computed(() => data().missing_currencies.length > 0);
  const known = computed(() => knownBalance(data()));
  const unverified = computed(() =>
    [data().accounts, data().debts].some((page) =>
      page.items.some(
        (row) =>
          row.balance_minor !== null && !row.checked_day && (row.currency === "CNY" || row.fx_day),
      ),
    ),
  );
  const comparison = computed<PeriodComparison | null>(() => {
    const row = data().comparison;
    return row
      ? {
          value: row.change_minor,
          from: row.from,
          baseline: row.start_minor,
          day: data().day,
          currency: data().currency,
        }
      : null;
  });
  // Keep the gesture surface under the finger when a multi-line breakdown
  // gives way to a single date. Never measure the replacement as the baseline.
  const changeHeight = signal(0);
  const settle = reflowOnChange(() => String(props.hasTrend || props.historyLoading));
  const inspection = signal<Inspection | null>(null);
  const historyByDay = computed(() => new Map(props.history().map((row) => [row.day, row])));
  const past = computed(() => {
    const point = inspection();
    return point && point.key === "month" && point.day !== data().day && props.hasTrend
      ? historyByDay().get(point.day)
      : undefined;
  });
  const action = AssetActions();
  return (
    <Section>
      <View ref={settle}>
        <FocusBand gap={8}>
          {known() ? (
            <Stack gap={2}>
              <View
                style={{
                  flexDirection: "row",
                  justifyContent: "space-between",
                  alignItems: "center",
                  flexWrap: "wrap",
                  gap: 4,
                  // The link keeps its 48 pt target inside the card's inset.
                  marginTop: -12,
                }}
              >
                <DesignText variant="label" tone="muted">
                  {past() ? tr("历史估算净资产") : partial() ? tr("可折算净资产") : tr("净资产")}
                </DesignText>
                <Button
                  testID="extension-action-hero-full-history"
                  accessibilityLabel={tr("查看净资产历史")}
                  onPress={() =>
                    action(
                      past()
                        ? {
                            type: "open-page",
                            route: "history-at",
                            params: { day: past()?.day ?? "" },
                          }
                        : { type: "open-asset-tool", tool: "asset-history" },
                    )
                  }
                  activeStyle={pressed("row")}
                  style={{
                    minHeight: 48,
                    flexDirection: "row",
                    alignItems: "center",
                    gap: 3,
                    backgroundColor: "transparent",
                  }}
                >
                  <View sharedBounds="asset:history">
                    <DesignText variant="subhead" tone="accent">
                      {tr("净资产历史")}
                    </DesignText>
                  </View>
                  <DesignIcon icon="chevron" size={15} tone="muted" />
                </Button>
              </View>
              <MoneyMetric
                minor={past() ? (past()?.minor ?? null) : data().net_minor}
                currency={data().currency}
                scale="display"
                testID="asset-net-worth"
              />
              <View
                style={{
                  minHeight:
                    props.hasTrend || props.historyLoading
                      ? Math.max(20 * fontScale(), past() ? changeHeight() : 0)
                      : 0,
                  justifyContent: "center",
                }}
              >
                {past() ? (
                  <DesignText
                    testID="trend-date"
                    accessibilityLabel={past()?.day}
                    tone="accent"
                    variant="subhead"
                  >
                    {civilDate(past()?.day ?? data().day, undefined, true, true)}
                    {past()?.minor === null ? tr(" · 当日缺少估值") : ""}
                  </DesignText>
                ) : (
                  <View onLayout={(event) => changeHeight.set(event.bounds.size.height)}>
                    <TodayChange result={props.todayChange} />
                  </View>
                )}
              </View>
            </Stack>
          ) : (
            <View testID="asset-net-worth">
              <DesignText variant="headline">
                {data().has_values ? tr("暂无可折算的资产或负债金额。") : tr("未设置起始余额")}
              </DesignText>
            </View>
          )}
          <If when={props.canHistory && known()}>
            <HistoryOverview
              points={props.history()}
              comparison={comparison()}
              loading={props.historyLoading}
              error={props.historyError}
              retry={props.historyRetry}
              available={props.hasTrend}
              inspection={inspection}
              past={past()}
            />
          </If>
          {data().has_values && !known() && (
            <ActionRow
              sharedTitle="asset:history"
              label={tr("查看净资产历史")}
              id="hero-full-history"
              run={{ type: "open-asset-tool", tool: "asset-history" }}
            />
          )}
          {() => {
            const value = comparison();
            return value && !props.canHistory ? <Comparison {...value} /> : null;
          }}
          {past() && (
            <Stack gap={8} testID="asset-current">
              <Hairline />
              <View
                style={{
                  flexDirection: "row",
                  flexWrap: "wrap",
                  alignItems: "baseline",
                  justifyContent: "space-between",
                  gap: 6,
                }}
              >
                <DesignText variant="headline">{tr("当前资产")}</DesignText>
                <Caption text={civilDate(data().day, undefined, true)} />
              </View>
            </Stack>
          )}
          {!past() && unverified() && (
            <Caption text={tr("合计含未核对账户的账面变动。核对余额后估算更准确。")} />
          )}
          {partial() && (
            <Caption
              text={tr("缺少 %{v} 汇率，相关金额按原币展示，暂不计入合计。", {
                v: data().missing_currencies.join(tr("、")),
              })}
            />
          )}
          {data().missing_currencies.length > 0 && (
            <Stack gap={0}>
              {data()
                .missing_currencies.filter((c) => c === "USD" || c === "HKD")
                .map((currency, i) => (
                  <Stack gap={0}>
                    {i > 0 && <Hairline />}
                    <ActionRow
                      label={tr("查看 %{currency} 汇率", { currency })}
                      id={`missing-rate-${currency.toLowerCase()}`}
                      run={{ type: "open-missing-portfolio-rate", currency }}
                    />
                  </Stack>
                ))}
            </Stack>
          )}
          {known() && data().debts.total > 0 && <PortfolioBalance data={data()} />}
        </FocusBand>
      </View>
    </Section>
  );
}

function PortfolioBalance(props: { data: Portfolio }): JSX.Element {
  return () => {
    const { data } = props;
    const partial = data.missing_currencies.length > 0;
    const assetsKnown =
      data.cash_subtotal.minor !== null ||
      data.holdings_subtotal.minor !== null ||
      (data.cash_subtotal.missing_currencies.length === 0 &&
        data.holdings_subtotal.missing_currencies.length === 0);
    const debtKnown =
      data.debt_subtotal.minor !== null || data.debt_subtotal.missing_currencies.length === 0;
    const balances = [
      {
        label: partial ? tr("可折算资产合计") : tr("资产合计"),
        amount: assetsKnown ? displayAmount(data.assets_minor, data.currency) : "—",
      },
      {
        label: partial ? tr("可折算负债合计") : tr("负债合计"),
        amount: debtKnown ? displayAmount(data.debt_minor, data.currency) : "—",
      },
    ];
    return (
      <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 12, paddingTop: 6 }}>
        {balances.map((row) => (
          <View style={{ flexGrow: 1, minWidth: "46%", maxWidth: "100%", gap: 3 }}>
            <DesignText variant="caption" tone="muted">
              {row.label}
            </DesignText>
            <DesignText numeric variant="headline">
              {row.amount}
            </DesignText>
          </View>
        ))}
      </View>
    );
  };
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

function HoldingRow(props: { row: Holding; index: number; hidden: boolean }): JSX.Element {
  return () => {
    const { row, index } = props;
    const basis =
      row.basis === "quote"
        ? `${row.quote_source === "manual" ? tr("手动 · ") : ""}${row.quote_day ? civilDate(row.quote_day) : ""}`
        : tr("成本估值");
    const gain = row.unrealized_minor;
    const badge =
      row.binding?.market === "hk_stock"
        ? tr("港")
        : row.binding?.market === "us_stock"
          ? tr("美")
          : row.binding?.market === "cn_a"
            ? /^[56]/.test(row.binding.symbol)
              ? tr("沪")
              : /^[013]/.test(row.binding.symbol)
                ? tr("深")
                : tr("北")
            : undefined;
    const detail =
      gain === null
        ? tr("盈亏 —")
        : [
            displayAmount(gain, row.currency, true),
            row.unrealized_tenths === null ? null : percentTenths(row.unrealized_tenths),
          ]
            .filter(Boolean)
            .join(" · ");
    return (
      <ActionRow
        label={row.name}
        subtitle={`${basis}${row.currency !== "CNY" && !row.fx_day ? tr(" · 缺少汇率") : ""}`}
        value={props.hidden ? "••••" : formatNativeAmount(row.value_minor, row.currency)}
        valueDetail={props.hidden ? undefined : detail}
        valueDetailTone={
          gain === null
            ? "muted"
            : BigInt(gain) > 0n
              ? "gain"
              : BigInt(gain) < 0n
                ? "loss"
                : "muted"
        }
        badge={badge}
        icon="chart"
        sharedTitle={`asset:holding:${row.id}`}
        id={`holding-${index}`}
        run={{ type: "open-holding", id: row.id }}
      />
    );
  };
}

export function PortfolioPage(
  props: HeroProps & {
    hidden: boolean;
    dimension: () => NaviExtension.PortfolioAllocationDimension;
    accounts: AssetPages<Account>;
    holdings: AssetPages<Holding>;
    debts: AssetPages<Account>;
  },
): JSX.Element {
  const data = () => props.data;
  const hidden = () => props.hidden;
  const settle = reflowOnChange(() => `${hidden()}:${data().quote_refresh}`);
  return (
    <View ref={settle} testID="native-assets-overview" style={{ gap: 12 }}>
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
            history={props.history}
            canHistory={props.canHistory}
            historyLoading={props.historyLoading}
            historyError={props.historyError}
            historyRetry={props.historyRetry}
            todayChange={props.todayChange}
            hasTrend={props.hasTrend}
          />
          <AllocationOverview allocation={data().allocation} dimension={props.dimension()} />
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
      <ActionRow
        id="watchlist"
        label={tr("自选证券")}
        run={{ type: "open-asset-tool", tool: "watchlist" }}
      />
      <View style={{ gap: 28, paddingTop: 12 }}>
        <If when={data().accounts.total > 0}>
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
                  {index() > 0 && (
                    <View style={{ marginLeft: 42 }}>
                      <Hairline />
                    </View>
                  )}
                  <AccountRow row={item()} index={index()} hidden={hidden()} />
                </Stack>
              )}
            </ContinuousList>
          </Stack>
        </If>
        <If when={data().holdings.total > 0}>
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
                  {index() > 0 && (
                    <View style={{ marginLeft: 42 }}>
                      <Hairline />
                    </View>
                  )}
                  <HoldingRow row={item()} index={index()} hidden={hidden()} />
                </Stack>
              )}
            </ContinuousList>
          </Stack>
        </If>
        <If when={data().debts.total > 0}>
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
                  {index() > 0 && (
                    <View style={{ marginLeft: 42 }}>
                      <Hairline />
                    </View>
                  )}
                  <AccountRow row={item()} index={index()} hidden={hidden()} />
                </Stack>
              )}
            </ContinuousList>
          </Stack>
        </If>
      </View>
      <Stack gap={0}>
        {data().archived_account_count > 0 && (
          <ActionRow
            id="tool-archived-accounts"
            run={{ type: "open-asset-tool", tool: "archived-accounts" }}
            label={tr("已归档账户（%{archived_account_count}）", {
              archived_account_count: data().archived_account_count,
            })}
          />
        )}
        {data().closed_holding_count > 0 && (
          <ActionRow
            id="tool-closed-holdings"
            run={{ type: "open-asset-tool", tool: "closed-holdings" }}
            label={tr("已清仓持仓（%{closed_holding_count}）", {
              closed_holding_count: data().closed_holding_count,
            })}
          />
        )}
        <Hairline />
        <View style={{ flexDirection: "row", flexWrap: "wrap", paddingTop: 4, gap: 6 }}>
          {!emptyPortfolio(data()) && (
            <View style={{ flexBasis: 140, flexGrow: 1 }}>
              <ActionButton {...entryTools[1]} variant="quiet" />
            </View>
          )}
          <View style={{ flexBasis: 126, flexGrow: 1 }}>
            <ActionButton
              icon="chart"
              variant="quiet"
              label={tr("价格与汇率")}
              id="tool-prices-and-rates"
              run={{ type: "open-asset-tool", tool: "prices-and-rates" }}
            />
          </View>
        </View>
      </Stack>
    </View>
  );
}
