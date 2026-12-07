import { formatNativeAmount } from "../../sdk/format";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { AllocationOverview } from "./allocation";
import { signedNativeAmount } from "./format";
import { HistoryOverview, type HistoryPeriod, type HistoryPoint } from "./history";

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

export function ToolButton({
  tool,
  label,
}: {
  tool: NaviExtension.AssetTool;
  label: string;
}): JSX.Element {
  return <action-row label={label} action={`tool-${tool}`} payload={{ tool }} />;
}

function knownBalance(data: Portfolio): boolean {
  return (
    data.has_values &&
    [data.cash_subtotal, data.holdings_subtotal, data.debt_subtotal].some(
      (subtotal) => subtotal.minor !== null,
    )
  );
}

function PortfolioTotals({
  data,
  history,
  period,
  canHistory,
}: {
  data: Portfolio;
  history: HistoryPoint[];
  period: HistoryPeriod;
  canHistory: boolean;
}): JSX.Element {
  const partial = data.missing_currencies.length > 0;
  const known = knownBalance(data);
  return (
    <section>
      <figure
        label={partial ? "可折算净资产" : "净资产"}
        value={known ? formatNativeAmount(data.net_minor, data.currency) : "—"}
        scale="display"
        caption={data.day}
      />
      {!known && (
        <text
          text={data.has_values ? "暂无可折算的资产或负债金额。" : "尚无已确认资产余额或估值。"}
        />
      )}
      {partial && (
        <text
          text={`缺少 ${data.missing_currencies.join("、")} 汇率，以上仅为可折算部分。明细保留原币金额。`}
        />
      )}
      {data.missing_currencies.map((currency) => (
        <action-row
          label={`查看 ${currency} 汇率`}
          action={`missing-rate-${currency.toLowerCase()}`}
          payload={{ currency }}
        />
      ))}
      {data.comparison && (period === "month" || !canHistory) && (
        <text
          text={`较 ${data.comparison.from}：${signedNativeAmount(data.comparison.change_minor, data.currency)}`}
        />
      )}
      {canHistory && known && <HistoryOverview period={period} points={history} />}
      <action-button
        label="查看资产估算历史"
        action="tool-asset-history"
        payload={{ tool: "asset-history" }}
        variant="ghost"
      />
    </section>
  );
}

function PortfolioBalance({ data }: { data: Portfolio }): JSX.Element {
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
    <stack>
      <row>
        <figure
          label={partial ? "可折算资产合计" : "资产合计"}
          value={known && assetsKnown ? formatNativeAmount(data.assets_minor, data.currency) : "—"}
          scale="tile"
        />
        <figure
          label={partial ? "可折算负债合计" : "负债合计"}
          value={known && debtKnown ? formatNativeAmount(data.debt_minor, data.currency) : "—"}
          scale="tile"
        />
      </row>
      {data.holdings.total > 0 && <text text="没有报价的持仓按成本估值，明细标明估值依据。" />}
    </stack>
  );
}

function Subtotal({
  title,
  value,
}: {
  title: string;
  value: NaviExtension.PortfolioSubtotal;
}): JSX.Element {
  return (
    <stack>
      <list
        items={[
          {
            title: value.missing_currencies.length > 0 ? `${title}（可折算部分）` : title,
            value: value.minor === null ? "—" : formatNativeAmount(value.minor, "CNY"),
          },
        ]}
      />
      {value.missing_currencies.length > 0 && (
        <text text={`缺少 ${value.missing_currencies.join("、")} 汇率；原币明细仍保留。`} />
      )}
    </stack>
  );
}
function Unrealized({ data }: { data: Portfolio }): JSX.Element {
  const { minor, unavailable_count: unavailable } = data.unrealized;
  return (
    <stack>
      <list
        items={[
          {
            title: unavailable > 0 ? "已知未实现盈亏" : "未实现盈亏",
            value: minor === null ? "—" : signedNativeAmount(minor, "CNY"),
          },
        ]}
      />
      {unavailable > 0 && <text text={`${unavailable} 个持仓缺少可用报价或汇率，未计入盈亏。`} />}
    </stack>
  );
}

function Pager({
  page,
  kind,
}: {
  page: NaviExtension.Page<Account | Holding>;
  kind: "accounts" | "holdings" | "debts";
}): JSX.Element {
  const label = kind === "accounts" ? "账户" : kind === "holdings" ? "持仓" : "负债";
  return (
    <stack>
      <text
        text={`第 ${page.offset + 1}–${page.offset + page.items.length} 个 / 共 ${page.total} 个${label}`}
      />
      {(page.offset > 0 || page.offset + page.items.length < page.total) && (
        <row>
          {page.offset > 0 && (
            <action-button
              variant="ghost"
              label={`上一页${label}`}
              action={`${kind}-prev`}
              payload={{ offset: Math.max(0, page.offset - page.limit) }}
            />
          )}
          {page.offset + page.items.length < page.total && (
            <action-button
              variant="ghost"
              label={`下一页${label}`}
              action={`${kind}-next`}
              payload={{ offset: page.offset + page.limit }}
            />
          )}
        </row>
      )}
    </stack>
  );
}

function AccountRow({ row, index }: { row: Account; index: number }): JSX.Element {
  const details = `${row.archived ? "已归档 · " : ""}${row.checked_day ? `核对 ${row.checked_day}` : "未核对"}${fxLine(row)}`;
  return (
    <action-row
      label={row.name}
      subtitle={details}
      value={
        row.balance_minor === null
          ? "尚无确认余额"
          : formatNativeAmount(row.balance_minor, row.currency)
      }
      icon="account"
      action={`${row.kind === "liability" ? "debt" : "account"}-${index}`}
      payload={{ id: row.id }}
    />
  );
}

function HoldingRow({ row, index }: { row: Holding; index: number }): JSX.Element {
  const basis =
    row.basis === "quote"
      ? `报价 ${row.quote_day}${source(row.quote_source)}`
      : "成本估值 · 暂无报价";
  const gain =
    row.unrealized_minor === null
      ? "未实现盈亏 —"
      : `未实现盈亏 ${signedNativeAmount(row.unrealized_minor, row.currency)}`;
  return (
    <action-row
      label={row.name}
      subtitle={`${basis}${fxLine(row)} · ${gain}`}
      value={formatNativeAmount(row.value_minor, row.currency)}
      icon="holding"
      action={`holding-${index}`}
      payload={{ id: row.id }}
    />
  );
}

export function PortfolioPage({
  data,
  history,
  period,
  canHistory,
  dimension,
  tab,
}: {
  data: Portfolio;
  history: HistoryPoint[];
  period: HistoryPeriod;
  canHistory: boolean;
  dimension: NaviExtension.PortfolioAllocationDimension | null;
  tab: boolean;
}): JSX.Element {
  const content = (
    <stack>
      {data.quote_refresh === "loading" && <text text="正在刷新价格…" />}
      {data.quote_refresh === "failed" && (
        <surface>
          <text text="价格刷新失败" />
          <action-row
            label="重试刷新价格"
            subtitle="仍使用已保存的价格（如有）。明细保留实际观测日期。"
            action="retry-portfolio-quotes"
          />
        </surface>
      )}
      <PortfolioTotals data={data} history={history} period={period} canHistory={canHistory} />
      {AllocationOverview({ allocation: data.allocation, dimension })}
      <PortfolioBalance data={data} />
      <surface>
        <section title="账户">
          <Subtotal title="账户合计" value={data.cash_subtotal} />
          {data.accounts.total === 0 ? (
            <text text="暂无账户。" />
          ) : (
            [
              data.accounts.items.map((row, i) => <AccountRow row={row} index={i} />),
              <Pager page={data.accounts} kind="accounts" />,
            ]
          )}
        </section>
        <section title="持仓">
          <Subtotal title="持仓合计" value={data.holdings_subtotal} />
          {data.holdings.total === 0 ? (
            <text text="暂无持仓。" />
          ) : (
            [
              <Unrealized data={data} />,
              data.holdings.items.map((row, i) => <HoldingRow row={row} index={i} />),
              <Pager page={data.holdings} kind="holdings" />,
            ]
          )}
        </section>
        <section title="负债">
          <Subtotal title="负债合计" value={data.debt_subtotal} />
          {data.debts.total === 0 ? (
            <text text="暂无负债。" />
          ) : (
            [
              data.debts.items.map((row, i) => <AccountRow row={row} index={i} />),
              <Pager page={data.debts} kind="debts" />,
            ]
          )}
        </section>
      </surface>
      <section title="资产维护">
        {!tab && <ToolButton tool="new-entry" label="新增记录" />}
        {!tab && <ToolButton tool="statement-import" label="导入账单" />}
        {data.archived_account_count > 0 && (
          <ToolButton
            tool="archived-accounts"
            label={`已归档账户（${data.archived_account_count}）`}
          />
        )}
        {data.closed_holding_count > 0 && (
          <ToolButton tool="closed-holdings" label={`清仓记录（${data.closed_holding_count}）`} />
        )}
        <ToolButton tool="prices-and-rates" label="价格与汇率" />
        <ToolButton tool="asset-snapshots" label="净值快照" />
      </section>
    </stack>
  );
  return tab ? (
    <page
      title="资产"
      toolbar={[
        {
          label: "新增记录",
          action: "tool-new-entry",
          payload: { tool: "new-entry" },
          icon: "add",
        },
        {
          label: "导入账单",
          action: "tool-statement-import",
          payload: { tool: "statement-import" },
          icon: "receipt",
        },
      ]}
    >
      {content.type === "stack" ? content.children : content}
    </page>
  ) : (
    content
  );
}

export function PortfolioDenied(): JSX.Element {
  return (
    <stack>
      <text text="允许读取资产概览后，即可查看账本的净资产、账户与持仓。权限可在扩展详情中更改。" />
    </stack>
  );
}
