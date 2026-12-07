import type { JSX } from "nsh";
import { fontScale, View } from "nsh";
import { signedNativeAmount } from "../../native-sdk/assets/format";
import { formatNativeAmount } from "../../native-sdk/assets/money";
import {
  ActionButton,
  ActionRow,
  Caption,
  Facts,
  Glass,
  MoneyMetric,
  Row,
  Section,
  Stack,
} from "../../native-sdk/assets/ui";
import { DesignText, palette } from "../../native-sdk/ui";
import { AllocationOverview } from "./allocation";
import { Comparison, HistoryOverview, type HistoryPeriod, type HistoryPoint } from "./history";

type Account = NaviExtension.PortfolioAccount;
type Holding = NaviExtension.PortfolioHolding;
type Portfolio = NaviExtension.PortfolioSummary;

function source(value: string | null): string {
  if (!value) {
    return "";
  }
  const chars = Array.from(value);
  const label = chars.length > 30 ? `${chars.slice(0, 30).join("")}…` : value;
  return ` · ${label}`;
}

function fxLine(row: {
  currency: string;
  fx_day: string | null;
  fx_source: string | null;
}): string {
  if (row.currency === "CNY") {
    return "";
  }
  return row.fx_day ? ` · 汇率 ${row.fx_day}${source(row.fx_source)}` : " · 缺少汇率";
}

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

function PortfolioTotals(props: {
  data: Portfolio;
  history: () => HistoryPoint[];
  period: () => HistoryPeriod;
  canHistory: boolean;
}): JSX.Element {
  return () => {
    const { data, history, period, canHistory } = props;
    const partial = data.missing_currencies.length > 0;
    const known = knownBalance(data);
    return (
      <Section>
        <MoneyMetric
          label={partial ? "可折算净资产" : "净资产"}
          minor={known ? data.net_minor : null}
          currency={data.currency}
          scale="display"
          testID="asset-net-worth"
        />
        {!known && (
          <Caption
            text={data.has_values ? "暂无可折算的资产或负债金额。" : "尚无已确认资产余额或估值。"}
          />
        )}
        {partial && (
          <Caption
            text={`缺少 ${data.missing_currencies.join("、")} 汇率，以上仅为可折算部分。明细保留原币金额。`}
          />
        )}
        {data.missing_currencies.map((currency) => (
          <ActionRow
            label={`查看 ${currency} 汇率`}
            action={`missing-rate-${currency.toLowerCase()}`}
            payload={{ currency }}
          />
        ))}
        {data.comparison && (period() === "month" || !canHistory) && (
          <Comparison
            value={data.comparison.change_minor}
            from={data.comparison.from}
            baseline={data.comparison.start_minor}
            day={data.day}
            currency={data.currency}
          />
        )}
        {canHistory && known && (() => <HistoryOverview period={period()} points={history()} />)}
        {!data.comparison && !known && <Caption text={data.day} />}
      </Section>
    );
  };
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
              {known && assetsKnown ? formatNativeAmount(data.assets_minor, data.currency) : "—"}
            </DesignText>
          </View>
          <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 6, alignItems: "baseline" }}>
            <DesignText variant="caption" tone="muted">
              {partial ? "可折算负债合计" : "负债合计"}
            </DesignText>
            <DesignText variant="caption">
              {known && debtKnown ? formatNativeAmount(data.debt_minor, data.currency) : "—"}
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
            {value.minor === null ? "—" : formatNativeAmount(value.minor, "CNY")}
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
      <Stack>
        <Facts
          items={[
            {
              title: unavailable > 0 ? "已知未实现盈亏" : "未实现盈亏",
              value: minor === null ? "—" : signedNativeAmount(minor, "CNY"),
            },
          ]}
        />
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
          text={`第 ${page.offset + 1}–${page.offset + page.items.length} 个 / 共 ${page.total} 个${label}`}
        />
        {(page.offset > 0 || page.offset + page.items.length < page.total) && (
          <Row>
            {page.offset > 0 && (
              <ActionButton
                variant="ghost"
                label={`上一页${label}`}
                action={`${kind}-prev`}
                payload={{ offset: Math.max(0, page.offset - page.limit) }}
              />
            )}
            {page.offset + page.items.length < page.total && (
              <ActionButton
                variant="ghost"
                label={`下一页${label}`}
                action={`${kind}-next`}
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
    const details = `${row.archived ? "已归档 · " : ""}${row.checked_day ? `核对 ${row.checked_day}` : "未核对"}${fxLine(row)}`;
    return (
      <ActionRow
        label={row.name}
        subtitle={details}
        value={
          row.balance_minor === null
            ? "尚无确认余额"
            : formatNativeAmount(row.balance_minor, row.currency)
        }
        icon={row.kind === "liability" ? "card" : "wallet"}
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
        ? `报价 ${row.quote_day}${source(row.quote_source)}`
        : "成本估值 · 暂无报价";
    const gain =
      row.unrealized_minor === null
        ? "未实现盈亏 —"
        : `未实现盈亏 ${signedNativeAmount(row.unrealized_minor, row.currency)}`;
    return (
      <ActionRow
        label={row.name}
        subtitle={`${basis}${fxLine(row)} · ${gain}`}
        value={formatNativeAmount(row.value_minor, row.currency)}
        icon="chart"
        action={`holding-${index}`}
        payload={{ id: row.id }}
      />
    );
  };
}

export function PortfolioPage(props: {
  data: Portfolio;
  history: () => HistoryPoint[];
  period: () => HistoryPeriod;
  canHistory: boolean;
  dimension: () => NaviExtension.PortfolioAllocationDimension | null;
}): JSX.Element {
  return () => {
    const { data, history, period, canHistory, dimension } = props;
    const p = palette();
    return (
      <Stack testID="native-assets-overview" gap={16}>
        {data.quote_refresh === "loading" && <Caption text="正在刷新价格…" />}
        {data.quote_refresh === "failed" && (
          <Glass>
            <Caption text="价格刷新失败" />
            <ActionRow
              label="重试刷新价格"
              subtitle="仍使用已保存的价格（如有）。明细保留实际观测日期。"
              action="retry-portfolio-quotes"
            />
          </Glass>
        )}
        <PortfolioTotals data={data} history={history} period={period} canHistory={canHistory} />
        {() => <AllocationOverview allocation={data.allocation} dimension={dimension()} />}
        <PortfolioBalance data={data} />
        <View style={{ marginHorizontal: -20 }}>
          <Glass padding={20} radius={32} gap={18}>
            <Stack gap={6}>
              <GroupHeader title="账户" count={data.accounts.total} value={data.cash_subtotal} />
              {data.accounts.total === 0 ? (
                <Caption text="暂无账户。" />
              ) : (
                [
                  data.accounts.items.map((row, i) => <AccountRow row={row} index={i} />),
                  <Pager page={data.accounts} kind="accounts" />,
                ]
              )}
            </Stack>
            <View style={{ height: 0.5, backgroundColor: p().line }} />
            <Stack gap={6}>
              <GroupHeader
                title="持仓"
                count={data.holdings.total}
                value={data.holdings_subtotal}
              />
              {data.holdings.total === 0 ? (
                <Caption text="暂无持仓。" />
              ) : (
                [
                  <Unrealized data={data} />,
                  data.holdings.items.map((row, i) => <HoldingRow row={row} index={i} />),
                  <Pager page={data.holdings} kind="holdings" />,
                ]
              )}
              {data.holdings.total > 0 && (
                <Caption text="没有报价的持仓按成本估值，明细标明估值依据。" />
              )}
            </Stack>
            <View style={{ height: 0.5, backgroundColor: p().line }} />
            <Stack gap={6}>
              <GroupHeader title="负债" count={data.debts.total} value={data.debt_subtotal} />
              {data.debts.total === 0 ? (
                <Caption text="暂无负债。" />
              ) : (
                [
                  data.debts.items.map((row, i) => <AccountRow row={row} index={i} />),
                  <Pager page={data.debts} kind="debts" />,
                ]
              )}
            </Stack>
          </Glass>
        </View>
        <Section title="资产维护">
          {data.archived_account_count > 0 && (
            <ToolButton
              tool="archived-accounts"
              label={`已归档账户（${data.archived_account_count}）`}
            />
          )}
          {data.closed_holding_count > 0 && (
            <ToolButton tool="closed-holdings" label={`清仓记录（${data.closed_holding_count}）`} />
          )}
          <ToolButton tool="asset-history" label="查看资产估算历史" />
          <ToolButton tool="prices-and-rates" label="价格与汇率" />
          <ToolButton tool="asset-snapshots" label="净值快照" />
        </Section>
      </Stack>
    );
  };
}
