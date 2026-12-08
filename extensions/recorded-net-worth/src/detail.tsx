import { formatMillionths, formatNativeAmount } from "naviwealth-sdk/assets/money";
import { ActionRow, Caption, Facts, MoneyMetric, Section, Stack } from "naviwealth-sdk/assets/ui";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Hairline } from "naviwealth-sdk/ui";
import type { JSX } from "nsh";
import { missingLabel, Pager, sourceLabel } from "./common";

type Detail = NaviExtension.SnapshotDetailResult;

function HoldingRow(props: { row: NaviExtension.SnapshotHolding }): JSX.Element {
  const row = () => props.row;
  const price = () => {
    const scaled = row().price_scaled;
    return scaled === null ? "按成本计值" : `${row().currency} ${formatMillionths(scaled, true)}`;
  };
  return (
    <Facts
      items={[
        {
          title: row().name,
          sub: `数量 ${formatMillionths(row().quantity_scaled, true)} · 留存价值`,
          value: formatNativeAmount(row().value_minor, row().currency),
        },
        {
          title: "成本",
          value: formatNativeAmount(row().cost_minor, row().currency),
        },
        {
          title: "留存单价",
          sub: `${sourceLabel(row().source)}${row().price_day === null ? "" : ` · ${row().price_day}`}`,
          value: price(),
        },
      ]}
    />
  );
}

function Balances(props: { page: Detail["balances"]; pending: boolean }): JSX.Element {
  return () => {
    const { page } = props;
    return (
      <Section title="账户">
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
      </Section>
    );
  };
}

function Holdings(props: { page: Detail["holdings"]; pending: boolean }): JSX.Element {
  return () => {
    const { page } = props;
    return (
      <Section title="持仓">
        {page.total === 0 ? (
          <Caption text="本次未留存持仓。" />
        ) : (
          <Stack gap={12}>
            {page.items.map((row, index) => (
              <>
                <If when={index > 0}>
                  <Hairline />
                </If>
                <HoldingRow row={row} />
              </>
            ))}
          </Stack>
        )}
        <Pager page={page} prefix="holdings" noun="个持仓" label="持仓" disabled={props.pending} />
      </Section>
    );
  };
}

function Rates(props: { rates: Detail["rates"] }): JSX.Element {
  return () => {
    const { rates } = props;
    return (
      <Section title="汇率">
        {rates.length === 0 ? (
          <Caption text="本次未留存折算汇率。" />
        ) : (
          <Facts
            items={rates.map((rate) => ({
              title: `${rate.currency} → CNY`,
              sub: `${rate.day} · ${sourceLabel(rate.source)}`,
              value: formatMillionths(rate.rate_scaled),
            }))}
          />
        )}
      </Section>
    );
  };
}

export function DetailPage(props: { data: Detail; pending: boolean }): JSX.Element {
  const partial = () => props.data.summary.missing_currencies.length > 0;
  return (
    <Stack gap={20}>
      <Section title="快照明细">
        <ActionRow label="返回快照记录" action="snapshot-back" />
        <Caption text={`${props.data.summary.day} · 留存日期`} />
        <MoneyMetric
          minor={props.data.summary.net_minor}
          currency="CNY"
          label={partial() ? "已知金额" : "完整留存净值"}
          caption={`留存于 ${props.data.summary.captured_at}`}
          scale="display"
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
        <Caption text="原始余额、估值和来源不随当前账本变动。" />
      </Section>
      <Balances page={props.data.balances} pending={props.pending} />
      <Holdings page={props.data.holdings} pending={props.pending} />
      <Rates rates={props.data.rates} />
    </Stack>
  );
}
