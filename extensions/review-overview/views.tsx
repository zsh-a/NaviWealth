// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../sdk/ui";
import { Events, EventsDetail, Notes } from "./activity";
import { Finance, FinanceDetail } from "./finance";
import { flowAmount, measured, signedMoney, weight } from "./format";
import { Health } from "./health";
import { Period } from "./period";
import type { DetailRoute } from "./selection";

export function ReviewDenied(): JSX.Element {
  return <text text="请在扩展权限中允许读取回顾汇总，才能查看所选期间的记录。" />;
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
  route: Exclude<DetailRoute, "body"> | null;
  state: Readonly<NaviExtension.State>;
}): JSX.Element {
  if (route !== null) {
    const content =
      route === "finance" ? FinanceDetail({ summary, today }) : EventsDetail({ summary, state });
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
