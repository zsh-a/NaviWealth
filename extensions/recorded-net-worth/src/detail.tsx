import { formatMillionths, formatNativeAmount } from "../../sdk/format";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { missingLabel, NativeDetail, Pager, sourceLabel, summaryValue } from "./common";

type Detail = NaviExtension.SnapshotDetailResult;

function HoldingRow({ row }: { row: NaviExtension.SnapshotHolding }): JSX.Element {
  return (
    <stack>
      <text text={row.name} />
      <list
        items={[
          { title: "数量", value: formatMillionths(row.quantity_scaled, true) },
          { title: "成本", value: formatNativeAmount(row.cost_minor, row.currency) },
          { title: "留存价值", value: formatNativeAmount(row.value_minor, row.currency) },
          {
            title: "单价",
            value:
              row.price_scaled === null
                ? "按成本计值"
                : `${row.currency} ${formatMillionths(row.price_scaled, true)}`,
          },
          {
            title: "留存价格来源",
            value: sourceLabel(row.source),
            ...(row.price_day === null ? {} : { sub: row.price_day }),
          },
        ]}
      />
    </stack>
  );
}

function Balances({ page }: { page: Detail["balances"] }): JSX.Element {
  return (
    <card title="账户">
      <text text="原币账户余额，保留当时记录的正负号。" />
      {page.total === 0 ? (
        <text text="本次未留存账户余额。" />
      ) : (
        <list
          items={page.items.map((row) => ({
            title: row.name,
            sub: `${row.kind === "cash" ? "资金账户" : "负债"} · ${row.currency}`,
            value: formatNativeAmount(row.native_minor, row.currency),
          }))}
        />
      )}
      <Pager page={page} prefix="balances" noun="个账户" label="账户" />
    </card>
  );
}

function Holdings({ page }: { page: Detail["holdings"] }): JSX.Element {
  return (
    <card title="持仓">
      {page.total === 0 ? (
        <text text="本次未留存持仓。" />
      ) : (
        page.items.map((row) => <HoldingRow row={row} />)
      )}
      <Pager page={page} prefix="holdings" noun="个持仓" label="持仓" />
    </card>
  );
}

function Rates({ rates }: { rates: Detail["rates"] }): JSX.Element {
  return (
    <card title="汇率">
      {rates.length === 0 ? (
        <text text="本次未留存折算汇率。" />
      ) : (
        rates.map((rate) => (
          <stack>
            <text text={`${rate.currency} → CNY`} />
            <list
              items={[
                { title: "留存汇率", value: formatMillionths(rate.rate_scaled) },
                { title: "汇率日期", value: rate.day },
                { title: "来源", value: sourceLabel(rate.source) },
              ]}
            />
          </stack>
        ))
      )}
    </card>
  );
}

export function DetailPage({ data }: { data: Detail }): JSX.Element {
  const partial = data.summary.missing_currencies.length > 0;
  return (
    <stack>
      <card title="快照明细">
        <text text={`留存日期 ${data.summary.day}`} />
        <text text={`留存于 ${data.summary.captured_at}`} />
        <metric
          value={summaryValue(data.summary)}
          caption={partial ? "仅含可折算部分" : "完整留存净值"}
        />
        <list
          items={[
            {
              title: partial ? "已知资产" : "资产",
              value: formatNativeAmount(data.assets_minor, "CNY"),
            },
            {
              title: partial ? "已知负债" : "负债",
              value: formatNativeAmount(data.debt_minor, "CNY"),
            },
          ]}
        />
        {partial && <text text={missingLabel(data.summary.missing_currencies)} />}
        <text text="以下是本次快照保存的原始名称、金额与价格来源，不随当前账本变动。" />
        <button label="返回快照记录" action="snapshot-back" />
      </card>
      <Balances page={data.balances} />
      <Holdings page={data.holdings} />
      <Rates rates={data.rates} />
      <NativeDetail />
    </stack>
  );
}
