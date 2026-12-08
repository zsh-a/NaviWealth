import { formatMillionths, formatNativeAmount } from "naviwealth-sdk/assets/money";
import { ActionButton, Caption, Card, Facts, Metric, Stack } from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import type { JSX } from "nsh";
import { missingLabel, Pager, sourceLabel, summaryValue } from "./common";

type Detail = NaviExtension.SnapshotDetailResult;

function HoldingRow(props: { row: NaviExtension.SnapshotHolding }): JSX.Element {
  return () => {
    const { row } = props;
    return (
      <Stack>
        <Caption text={row.name} />
        <Facts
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
      </Stack>
    );
  };
}

function Balances(props: { page: Detail["balances"]; pending: boolean }): JSX.Element {
  return () => {
    const { page } = props;
    return (
      <Card title="账户">
        <Caption text="原币账户余额，保留当时记录的正负号。" />
        {page.total === 0 ? (
          <Caption text="本次未留存账户余额。" />
        ) : (
          <Facts
            items={page.items.map((row) => ({
              title: row.name,
              sub: `${row.kind === "cash" ? "资金账户" : "负债"} · ${row.currency}`,
              value: formatNativeAmount(row.native_minor, row.currency),
            }))}
          />
        )}
        <Pager page={page} prefix="balances" noun="个账户" label="账户" disabled={props.pending} />
      </Card>
    );
  };
}

function Holdings(props: { page: Detail["holdings"]; pending: boolean }): JSX.Element {
  return () => {
    const { page } = props;
    return (
      <Card title="持仓">
        {page.total === 0 ? (
          <Caption text="本次未留存持仓。" />
        ) : (
          page.items.map((row) => <HoldingRow row={row} />)
        )}
        <Pager page={page} prefix="holdings" noun="个持仓" label="持仓" disabled={props.pending} />
      </Card>
    );
  };
}

function Rates(props: { rates: Detail["rates"] }): JSX.Element {
  return () => {
    const { rates } = props;
    return (
      <Card title="汇率">
        {rates.length === 0 ? (
          <Caption text="本次未留存折算汇率。" />
        ) : (
          rates.map((rate) => (
            <Stack>
              <Caption text={`${rate.currency} → CNY`} />
              <Facts
                items={[
                  { title: "留存汇率", value: formatMillionths(rate.rate_scaled) },
                  { title: "汇率日期", value: rate.day },
                  { title: "来源", value: sourceLabel(rate.source) },
                ]}
              />
            </Stack>
          ))
        )}
      </Card>
    );
  };
}

export function DetailPage(props: { data: Detail; pending: boolean }): JSX.Element {
  const partial = () => props.data.summary.missing_currencies.length > 0;
  return (
    <Stack>
      <Card title="快照明细">
        <Caption text={`留存日期 ${props.data.summary.day}`} />
        <Caption text={`留存于 ${props.data.summary.captured_at}`} />
        <Metric
          value={summaryValue(props.data.summary)}
          caption={partial() ? "仅含可折算部分" : "完整留存净值"}
        />
        <Facts
          items={[
            {
              title: partial() ? "已知资产" : "资产",
              value: formatNativeAmount(props.data.assets_minor, "CNY"),
            },
            {
              title: partial() ? "已知负债" : "负债",
              value: formatNativeAmount(props.data.debt_minor, "CNY"),
            },
          ]}
        />
        <If when={partial()}>
          <Caption text={missingLabel(props.data.summary.missing_currencies)} />
        </If>
        <Caption text="以下是本次快照保存的原始名称、金额与价格来源，不随当前账本变动。" />
        <ActionButton label="返回快照记录" action="snapshot-back" />
      </Card>
      <Balances page={props.data.balances} pending={props.pending} />
      <Holdings page={props.data.holdings} pending={props.pending} />
      <Rates rates={props.data.rates} />
    </Stack>
  );
}
