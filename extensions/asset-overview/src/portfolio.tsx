import { percentTenths } from "naviwealth-sdk/assets/format";
import { displayAmount, formatNativeAmount } from "naviwealth-sdk/assets/money";
import {
  ActionButton,
  ActionRow,
  Caption,
  Glass,
  MoneyMetric,
  Row,
  Section,
  Stack,
} from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText, Hairline } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { computed, fontScale, View } from "nsh";
import { AllocationOverview } from "./allocation";
import {
  Comparison,
  HistoryOverview,
  type HistoryPeriod,
  type HistoryPoint,
  type PeriodComparison,
} from "./history";

type Account = NaviExtension.PortfolioAccount;
type Holding = NaviExtension.PortfolioHolding;
type Portfolio = NaviExtension.PortfolioSummary;

export function ToolButton(props: { tool: NaviExtension.AssetTool; label: string }): JSX.Element {
  return () => {
    const { tool, label } = props;
    return <ActionRow label={label} action={`tool-${tool}`} payload={{ tool }} />;
  };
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
  period: () => HistoryPeriod;
  canHistory: boolean;
  historyLoading: boolean;
  historyError: string | null;
  historyRetry: () => void;
};

function PortfolioTotals(props: HeroProps): JSX.Element {
  const data = () => props.data;
  const partial = computed(() => data().missing_currencies.length > 0);
  const known = computed(() => knownBalance(data()));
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
  return (
    <Section>
      <MoneyMetric
        label={partial() ? "可折算净资产" : "净资产"}
        minor={known() ? data().net_minor : null}
        currency={data().currency}
        scale="display"
        testID="asset-net-worth"
      />
      {!known() && (
        <Caption
          text={data().has_values ? "暂无可折算的资产或负债金额。" : "尚无已确认资产余额或估值。"}
        />
      )}
      {partial() && (
        <Caption
          text={`缺少 ${data().missing_currencies.join("、")} 汇率，以上仅为可折算部分。明细保留原币金额。`}
        />
      )}
      {data().missing_currencies.length > 0 && (
        <Stack gap={0}>
          {data().missing_currencies.map((currency, i) => (
            <Stack gap={0}>
              {i > 0 && <Hairline />}
              <ActionRow
                label={`查看 ${currency} 汇率`}
                action={`missing-rate-${currency.toLowerCase()}`}
                payload={{ currency }}
              />
            </Stack>
          ))}
        </Stack>
      )}
      <If when={props.canHistory && known()}>
        <HistoryOverview
          period={props.period()}
          points={props.history()}
          comparison={comparison()}
          loading={props.historyLoading}
          error={props.historyError}
          retry={props.historyRetry}
        />
      </If>
      <If when={data().has_values && (!props.canHistory || !known())}>
        <ActionRow label="查看净资产历史" action="hero-full-history" />
      </If>
      {() => {
        const value = comparison();
        return value && !props.canHistory ? <Comparison {...value} /> : null;
      }}
      {!data().comparison && !known() && <Caption text={data().day} />}
    </Section>
  );
}

function PortfolioBalance(props: { data: Portfolio }): JSX.Element {
  return () => {
    const { data } = props;
    const partial = data.missing_currencies.length > 0;
    const known = knownBalance(data);
    const assetsKnown =
      data.cash_subtotal.minor !== null ||
      data.holdings_subtotal.minor !== null ||
      (data.cash_subtotal.missing_currencies.length === 0 &&
        data.holdings_subtotal.missing_currencies.length === 0);
    const debtKnown =
      data.debt_subtotal.minor !== null || data.debt_subtotal.missing_currencies.length === 0;
    return (
      <Stack>
        <View
          style={{
            flexDirection: fontScale() > 1.2 ? "column" : "row",
            justifyContent: "space-between",
            alignItems: "baseline",
            gap: 12,
          }}
        >
          <View
            style={{
              flex: 1,
              flexDirection: "row",
              flexWrap: "wrap",
              gap: 6,
              alignItems: "baseline",
            }}
          >
            <DesignText variant="caption" tone="muted">
              {partial ? "可折算资产合计" : "资产合计"}
            </DesignText>
            <DesignText variant="caption">
              {known && assetsKnown ? displayAmount(data.assets_minor, data.currency) : "—"}
            </DesignText>
          </View>
          <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 6, alignItems: "baseline" }}>
            <DesignText variant="caption" tone="muted">
              {partial ? "可折算负债合计" : "负债合计"}
            </DesignText>
            <DesignText variant="caption">
              {known && debtKnown ? displayAmount(data.debt_minor, data.currency) : "—"}
            </DesignText>
          </View>
        </View>
      </Stack>
    );
  };
}

function GroupHeader(props: {
  title: string;
  count: number;
  value: NaviExtension.PortfolioSubtotal;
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
            <DesignText tone="muted" variant="caption">
              {String(count)}
            </DesignText>
          </View>
          <DesignText variant="body">
            {value.minor === null ? "—" : displayAmount(value.minor, "CNY")}
          </DesignText>
        </View>
        {value.missing_currencies.length > 0 && (
          <Caption
            text={`合计仅为可折算部分：缺少 ${value.missing_currencies.join("、")} 汇率；原币明细仍保留。`}
          />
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
          <Caption text={unavailable > 0 ? "已知未实现盈亏" : "未实现盈亏"} />
          <DesignText
            variant="callout"
            tone={
              minor && BigInt(minor) > 0n
                ? "positive"
                : minor && BigInt(minor) < 0n
                  ? "danger"
                  : "muted"
            }
          >
            {minor === null ? "—" : displayAmount(minor, "CNY", true)}
          </DesignText>
        </View>
        {unavailable > 0 && (
          <Caption text={`${unavailable} 个持仓缺少可用报价或汇率，未计入盈亏。`} />
        )}
      </Stack>
    );
  };
}

function Pager(props: {
  page: NaviExtension.Page<Account | Holding>;
  kind: "accounts" | "holdings" | "debts";
  previous: boolean;
  loading: boolean;
}): JSX.Element {
  return () => {
    const { page, kind } = props;
    const label = kind === "accounts" ? "账户" : kind === "holdings" ? "持仓" : "负债";
    if (page.offset === 0 && page.items.length === page.total) {
      return null;
    }
    return (
      <Stack gap={6}>
        <Caption
          text={`第 ${page.offset + 1}–${page.offset + page.items.length} 个 / 共 ${page.total} 个${label}${props.previous ? (props.loading ? " · 读取中" : " · 上次结果") : ""}`}
        />
        {(page.offset > 0 || page.offset + page.items.length < page.total) && (
          <Row>
            {page.offset > 0 && (
              <ActionButton
                variant="ghost"
                label={`上一页${label}`}
                action={`${kind}-prev`}
                disabled={props.previous}
                payload={{ offset: Math.max(0, page.offset - page.limit) }}
              />
            )}
            {page.offset + page.items.length < page.total && (
              <ActionButton
                variant="ghost"
                label={`下一页${label}`}
                action={`${kind}-next`}
                disabled={props.previous}
                payload={{ offset: page.offset + page.limit }}
              />
            )}
          </Row>
        )}
      </Stack>
    );
  };
}

function AccountRow(props: { row: Account; index: number }): JSX.Element {
  return () => {
    const { row, index } = props;
    const purposes: Record<NaviExtension.AccountPurpose, string> = {
      cash: "现金",
      wallet: "电子钱包",
      bank: "银行账户",
      brokerage: "证券资金",
      credit: "消费信用",
      loan: "借款",
    };
    const details = [
      row.purpose ? purposes[row.purpose] : row.kind === "liability" ? "负债账户" : "资金账户",
      row.archived ? "已归档" : "",
      row.checked_day ? "" : "未核对",
      row.currency !== "CNY" && !row.fx_day ? "缺少汇率" : row.currency,
    ]
      .filter(Boolean)
      .join(" · ");
    return (
      <ActionRow
        label={row.name}
        subtitle={details}
        value={
          row.balance_minor === null
            ? "尚无确认余额"
            : formatNativeAmount(row.balance_minor, row.currency)
        }
        icon={row.kind === "liability" ? "card" : row.purpose === "bank" ? "bank" : "wallet"}
        action={`${row.kind === "liability" ? "debt" : "account"}-${index}`}
        payload={{ id: row.id }}
      />
    );
  };
}

function HoldingRow(props: { row: Holding; index: number }): JSX.Element {
  return () => {
    const { row, index } = props;
    const basis =
      row.basis === "quote"
        ? `${row.quote_source === "manual" ? "手动 · " : ""}${row.quote_day}`
        : "成本估值";
    const gain = row.unrealized_minor;
    const badge =
      row.binding?.market === "hk_stock"
        ? "港"
        : row.binding?.market === "us_stock"
          ? "美"
          : row.binding?.market === "cn_a"
            ? /^[56]/.test(row.binding.symbol)
              ? "沪"
              : /^[013]/.test(row.binding.symbol)
                ? "深"
                : "北"
            : undefined;
    const detail =
      gain === null
        ? "盈亏 —"
        : [
            displayAmount(gain, row.currency, true),
            row.unrealized_tenths === null ? null : percentTenths(row.unrealized_tenths),
          ]
            .filter(Boolean)
            .join(" · ");
    return (
      <ActionRow
        label={row.name}
        subtitle={`${basis}${row.currency !== "CNY" && !row.fx_day ? " · 缺少汇率" : ""}`}
        value={formatNativeAmount(row.value_minor, row.currency)}
        valueDetail={detail}
        valueDetailTone={
          gain === null
            ? "muted"
            : BigInt(gain) > 0n
              ? "positive"
              : BigInt(gain) < 0n
                ? "danger"
                : "muted"
        }
        badge={badge}
        icon="chart"
        action={`holding-${index}`}
        payload={{ id: row.id }}
      />
    );
  };
}

export function PortfolioPage(
  props: HeroProps & {
    dimension: () => NaviExtension.PortfolioAllocationDimension | null;
    previous: boolean;
    loading: boolean;
  },
): JSX.Element {
  const data = () => props.data;
  // Pages of rows are bounded; unchanged groups retain their representation
  // when another group is paged or the portfolio is refreshed.
  const page = <K extends "accounts" | "holdings" | "debts">(kind: K) =>
    computed(() => data()[kind], {
      equals: (old, next) => JSON.stringify(old) === JSON.stringify(next),
    });
  const accounts = page("accounts");
  const holdings = page("holdings");
  const debts = page("debts");
  return (
    <Stack testID="native-assets-overview" gap={16}>
      {data().quote_refresh === "loading" && <Caption text="正在刷新价格…" />}
      {data().quote_refresh === "failed" && (
        <Glass>
          <Caption text="价格刷新失败" />
          <ActionRow
            label="重试刷新价格"
            subtitle="仍使用已保存的价格（如有）。明细保留实际观测日期。"
            action="retry-portfolio-quotes"
          />
        </Glass>
      )}
      <PortfolioTotals
        data={data()}
        history={props.history}
        period={props.period}
        canHistory={props.canHistory}
        historyLoading={props.historyLoading}
        historyError={props.historyError}
        historyRetry={props.historyRetry}
      />
      <AllocationOverview allocation={data().allocation} dimension={props.dimension()} />
      <PortfolioBalance data={data()} />
      <Stack gap={16}>
        <Hairline />
        <Stack gap={6}>
          <GroupHeader title="账户" count={accounts().total} value={data().cash_subtotal} />
          {accounts().total === 0 ? (
            <Caption text="暂无账户。" />
          ) : (
            <>
              <Stack gap={0}>
                {accounts().items.map((row, i) => (
                  <Stack gap={0}>
                    {i > 0 && (
                      <View style={{ marginLeft: 42 }}>
                        <Hairline />
                      </View>
                    )}
                    <AccountRow row={row} index={i} />
                  </Stack>
                ))}
              </Stack>
              <Pager
                page={accounts()}
                kind="accounts"
                previous={props.previous}
                loading={props.loading}
              />
            </>
          )}
        </Stack>
        <Hairline />
        <Stack gap={6}>
          <GroupHeader title="持仓" count={holdings().total} value={data().holdings_subtotal} />
          {holdings().total === 0 ? (
            <Caption text="暂无持仓。" />
          ) : (
            <>
              {(holdings().total > 1 || data().unrealized.unavailable_count > 0) && (
                <Unrealized data={data()} />
              )}
              <Stack gap={0}>
                {holdings().items.map((row, i) => (
                  <Stack gap={0}>
                    {i > 0 && (
                      <View style={{ marginLeft: 42 }}>
                        <Hairline />
                      </View>
                    )}
                    <HoldingRow row={row} index={i} />
                  </Stack>
                ))}
              </Stack>
              <Pager
                page={holdings()}
                kind="holdings"
                previous={props.previous}
                loading={props.loading}
              />
            </>
          )}
        </Stack>
        <Hairline />
        <Stack gap={6}>
          <GroupHeader title="负债" count={debts().total} value={data().debt_subtotal} />
          {debts().total === 0 ? (
            <Caption text="暂无负债。" />
          ) : (
            <>
              <Stack gap={0}>
                {debts().items.map((row, i) => (
                  <Stack gap={0}>
                    {i > 0 && (
                      <View style={{ marginLeft: 42 }}>
                        <Hairline />
                      </View>
                    )}
                    <AccountRow row={row} index={i} />
                  </Stack>
                ))}
              </Stack>
              <Pager
                page={debts()}
                kind="debts"
                previous={props.previous}
                loading={props.loading}
              />
            </>
          )}
        </Stack>
      </Stack>
      <Section title="资产工具">
        <Stack gap={0}>
          <ActionRow
            label="新建账户或持仓"
            action="tool-add-account"
            payload={{ tool: "new-entry" }}
          />
          <Hairline />
          {data().archived_account_count > 0 && (
            <>
              <ToolButton
                tool="archived-accounts"
                label={`已归档账户（${data().archived_account_count}）`}
              />
              <Hairline />
            </>
          )}
          {data().closed_holding_count > 0 && (
            <>
              <ToolButton
                tool="closed-holdings"
                label={`清仓记录（${data().closed_holding_count}）`}
              />
              <Hairline />
            </>
          )}
          <ToolButton tool="prices-and-rates" label="价格与汇率" />
        </Stack>
      </Section>
    </Stack>
  );
}
