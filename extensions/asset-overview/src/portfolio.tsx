import { formatNativeAmount } from "../../sdk/format";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { AllocationOverview } from "./allocation";
import { scaledUnits, signedNativeAmount } from "./format";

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
  return <button label={label} action={`tool-${tool}`} payload={{ tool }} />;
}

function PortfolioTotals({ data }: { data: Portfolio }): JSX.Element {
  const partial = data.missing_currencies.length > 0;
  const known =
    data.has_values &&
    [data.cash_subtotal, data.holdings_subtotal, data.debt_subtotal].some(
      (subtotal) => subtotal.minor !== null,
    );
  const assetsKnown =
    data.cash_subtotal.minor !== null ||
    data.holdings_subtotal.minor !== null ||
    (data.cash_subtotal.missing_currencies.length === 0 &&
      data.holdings_subtotal.missing_currencies.length === 0);
  const debtKnown =
    data.debt_subtotal.minor !== null || data.debt_subtotal.missing_currencies.length === 0;
  return (
    <card title={partial ? "可折算净资产" : "净资产"}>
      <metric
        value={known ? formatNativeAmount(data.net_minor, data.currency) : "—"}
        caption={data.day}
      />
      <list
        items={[
          {
            title: partial ? "可折算资产合计" : "资产合计",
            value:
              known && assetsKnown ? formatNativeAmount(data.assets_minor, data.currency) : "—",
          },
          {
            title: partial ? "可折算负债合计" : "负债合计",
            value: known && debtKnown ? formatNativeAmount(data.debt_minor, data.currency) : "—",
          },
        ]}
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
        <button
          label={`查看 ${currency} 汇率`}
          action={`missing-rate-${currency.toLowerCase()}`}
          payload={{ currency }}
        />
      ))}
      {data.comparison && (
        <text
          text={`较 ${data.comparison.from}：${signedNativeAmount(data.comparison.change_minor, data.currency)}`}
        />
      )}
      <text text="没有报价的持仓按成本估值，明细标明估值依据。" />
      <ToolButton tool="asset-history" label="查看资产估算历史" />
    </card>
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
      {page.offset > 0 && (
        <button
          label={`上一页${label}`}
          action={`${kind}-prev`}
          payload={{ offset: Math.max(0, page.offset - page.limit) }}
        />
      )}
      {page.offset + page.items.length < page.total && (
        <button
          label={`下一页${label}`}
          action={`${kind}-next`}
          payload={{ offset: page.offset + page.limit }}
        />
      )}
    </stack>
  );
}

function AccountRow({ row, index }: { row: Account; index: number }): JSX.Element {
  const details = `${row.archived ? "已归档 · " : ""}${row.checked_day ? `核对 ${row.checked_day}` : "未核对"}${fxLine(row)}`;
  return (
    <stack>
      <button
        label={row.name}
        action={`${row.kind === "liability" ? "debt" : "account"}-${index}`}
        payload={{ id: row.id }}
      />
      <list
        items={[
          {
            title: row.kind === "liability" ? "负债余额" : "资产余额",
            value:
              row.balance_minor === null
                ? "尚无确认余额"
                : formatNativeAmount(row.balance_minor, row.currency),
            sub: details,
          },
        ]}
      />
    </stack>
  );
}

function HoldingRow({ row, index }: { row: Holding; index: number }): JSX.Element {
  const basis =
    row.basis === "quote" ? `报价 ${row.quote_day}${source(row.quote_source)}` : "暂无报价";
  return (
    <stack>
      <button label={row.name} action={`holding-${index}`} payload={{ id: row.id }} />
      <list
        items={[
          {
            title: row.basis === "quote" ? "市值" : "成本估值",
            value: formatNativeAmount(row.value_minor, row.currency),
            sub: `数量 ${scaledUnits(row.quantity_scaled)} · ${basis}${fxLine(row)}`,
          },
          { title: "持仓成本", value: formatNativeAmount(row.cost_minor, row.currency) },
          {
            title: "未实现盈亏",
            value:
              row.unrealized_minor === null
                ? "—"
                : signedNativeAmount(row.unrealized_minor, row.currency),
          },
        ]}
      />
    </stack>
  );
}

export function PortfolioPage({ data }: { data: Portfolio }): JSX.Element {
  return (
    <stack>
      {data.quote_refresh === "loading" && <text text="正在刷新价格…" />}
      {data.quote_refresh === "failed" && (
        <card title="价格刷新失败">
          <text text="仍使用已保存的价格（如有）。明细保留实际观测日期。" />
          <button label="重试刷新价格" action="retry-portfolio-quotes" />
        </card>
      )}
      <PortfolioTotals data={data} />
      {AllocationOverview({ allocation: data.allocation })}
      <card title="账户">
        <Subtotal title="账户合计" value={data.cash_subtotal} />
        {data.accounts.total === 0 ? (
          <text text="暂无账户。" />
        ) : (
          [
            data.accounts.items.map((row, i) => <AccountRow row={row} index={i} />),
            <Pager page={data.accounts} kind="accounts" />,
          ]
        )}
      </card>
      <card title="持仓">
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
      </card>
      <card title="负债">
        <Subtotal title="负债合计" value={data.debt_subtotal} />
        {data.debts.total === 0 ? (
          <text text="暂无负债。" />
        ) : (
          [
            data.debts.items.map((row, i) => <AccountRow row={row} index={i} />),
            <Pager page={data.debts} kind="debts" />,
          ]
        )}
      </card>
      <card title="资产维护">
        <ToolButton tool="new-entry" label="新增记录" />
        <ToolButton tool="statement-import" label="导入账单" />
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
      </card>
    </stack>
  );
}

export function PortfolioDenied(): JSX.Element {
  return (
    <stack>
      <text text="允许读取资产概览后，即可查看账本的净资产、账户与持仓。权限可在扩展详情中更改。" />
    </stack>
  );
}
