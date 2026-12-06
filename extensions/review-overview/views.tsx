// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../sdk/ui";
import { Events, EventsDetail, Notes } from "./activity";
import { Finance, FinanceDetail } from "./finance";
import { flowAmount, measured, signedMoney, span, weight } from "./format";
import { BodyDetail, Health } from "./health";
import {
  CURRENCY_KEY,
  type DetailRoute,
  MAX_BACK,
  PERIOD_KEY,
  periodKey,
  periodLabel,
  periodOptions,
} from "./selection";

export function ReviewDenied(): JSX.Element {
  return <text text="请在扩展权限中允许读取回顾汇总，才能查看所选期间的记录。" />;
}

function Period({ summary }: { summary: NaviExtension.ReviewSummary }): JSX.Element {
  const selection = summary.selection;
  return (
    <card title="回顾期间">
      <control
        control={{
          key: PERIOD_KEY,
          binding: "state",
          label: "期间",
          value: periodKey(selection),
          spec: { type: "chips", options: periodOptions(selection) },
        }}
      />
      <text
        text={`${periodLabel(selection)} · ${span(summary.current)}${selection.back === 0 ? " · 进行中" : ""}`}
      />
      {selection.back < MAX_BACK && <button label="较早一期" action="older" />}
      {selection.back > 0 && <button label="较近一期" action="newer" />}
      <control
        control={{
          key: CURRENCY_KEY,
          binding: "state",
          label: "金额币种",
          value: selection.currency,
          spec: {
            type: "chips",
            options: [
              { value: "CNY", label: "CNY" },
              { value: "HKD", label: "HKD" },
              { value: "USD", label: "USD" },
            ],
          },
        }}
      />
    </card>
  );
}

function Figures({ summary }: { summary: NaviExtension.ReviewSummary }): JSX.Element {
  const { finance, health, selection } = summary;
  return (
    <stack>
      <list
        items={[
          {
            title: "支出",
            value: finance
              ? flowAmount(
                  finance.spending.current_minor,
                  finance.spending.current_records,
                  selection.currency,
                )
              : "—",
          },
          {
            title: "净资产变化",
            value:
              finance?.net_worth.status === "complete"
                ? signedMoney(finance.net_worth.change_minor, "CNY")
                : "—",
          },
          { title: "体重变化", value: weight(health?.current.weight_change_kg ?? null) },
          {
            title: "日均摄入",
            sub: "仅记录日",
            value: measured(health?.current.average?.kcal ?? null, "kcal"),
          },
        ]}
      />
      <button label="打开 AI 回顾与追问" action="open-reading" />
    </stack>
  );
}

export function ReviewPage({
  summary,
  today,
  route,
  state,
}: {
  summary: NaviExtension.ReviewSummary;
  today: string;
  route: DetailRoute | null;
  state: Readonly<NaviExtension.State>;
}): JSX.Element {
  if (route !== null) {
    const content =
      route === "finance"
        ? FinanceDetail({ summary, today })
        : route === "body"
          ? BodyDetail({ summary })
          : EventsDetail({ summary, state });
    return (
      <stack>
        <Period summary={summary} />
        {content.type === "stack" ? content.children : content}
      </stack>
    );
  }
  return (
    <stack>
      <Period summary={summary} />
      <Figures summary={summary} />
      {summary.finance && (
        <Finance
          finance={summary.finance}
          currency={summary.selection.currency}
          previous={summary.previous}
        />
      )}
      {summary.health && <Health health={summary.health} previous={summary.previous_full} />}
      {summary.events && <Events events={summary.events} previous={summary.previous_full} />}
      {summary.notes && <Notes notes={summary.notes} />}
    </stack>
  );
}
