import { formatNativeAmount } from "../sdk/format";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../sdk/ui";

type Account = NaviExtension.PortfolioAccount;
type Holding = NaviExtension.PortfolioHolding;
type Portfolio = NaviExtension.PortfolioSummary;

function units(scaled: string): string {
  const negative = scaled.startsWith("-");
  const digits = (negative ? scaled.slice(1) : scaled).padStart(7, "0");
  const fraction = digits.slice(-6).replace(/0+$/, "");
  return `${negative ? "−" : ""}${digits.slice(0, -6)}${fraction ? `.${fraction}` : ""}`;
}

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
  return (
    <card title={partial ? "可折算净资产" : "净资产"}>
      <metric value={formatNativeAmount(data.net_minor, data.currency)} caption={data.day} />
      <list
        items={[
          { title: "资产合计", value: formatNativeAmount(data.assets_minor, data.currency) },
          { title: "负债合计", value: formatNativeAmount(data.debt_minor, data.currency) },
        ]}
      />
      {partial && (
        <text
          text={`缺少 ${data.missing_currencies.join("、")} 汇率，以上仅为可折算部分。明细保留原币金额。`}
        />
      )}
      <text text="没有报价的持仓按成本估值，明细标明估值依据。" />
      <button label="查看资产估算历史" action="open-history" />
    </card>
  );
}

function Pager({
  page,
  kind,
}: {
  page: NaviExtension.Page<Account | Holding>;
  kind: "accounts" | "holdings";
}): JSX.Element {
  const label = kind === "accounts" ? "账户" : "持仓";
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
      <button label={row.name} action={`account-${index}`} payload={{ id: row.id }} />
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
            sub: `数量 ${units(row.quantity_scaled)} · ${basis}${fxLine(row)}`,
          },
        ]}
      />
    </stack>
  );
}

export function PortfolioPage({ data }: { data: Portfolio }): JSX.Element {
  return (
    <stack>
      <PortfolioTotals data={data} />
      <card title="账户">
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
        {data.holdings.total === 0 ? (
          <text text="暂无持仓。" />
        ) : (
          [
            data.holdings.items.map((row, i) => <HoldingRow row={row} index={i} />),
            <Pager page={data.holdings} kind="holdings" />,
          ]
        )}
      </card>
      <card title="资产维护">
        <ToolButton tool="statement-import" label="导入账单" />
        <ToolButton
          tool="archived-accounts"
          label={`已归档账户（${data.archived_account_count}）`}
        />
        <ToolButton tool="closed-holdings" label={`清仓记录（${data.closed_holding_count}）`} />
        <ToolButton tool="prices-and-rates" label="价格与汇率" />
        <ToolButton tool="asset-history" label="原生资产变化" />
        <ToolButton tool="asset-snapshots" label="净值快照" />
      </card>
    </stack>
  );
}

export function PortfolioDenied(): JSX.Element {
  return (
    <stack>
      <text text="允许读取资产概览后，即可查看账本的净资产、账户与持仓。权限可在扩展详情中更改。" />
      <button label="查看资产估算历史" action="open-history" />
    </stack>
  );
}
