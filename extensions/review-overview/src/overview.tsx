import { fontScale, signal, View } from "nsh";
import { useQuery } from "../../native-sdk/runtime";
import { eventAmount } from "./event-format";
import { flowAmount, measured, short, signedMoney, weight } from "./format";
import { intake, sleep } from "./health-format";
import { ID, openPage, type PageProps } from "./page-types";
import { Period, PeriodControls } from "./period";
import { QuestionCapsules, ReadingOverview } from "./reading";
import { Figure, Panel, Resource, Row, Stack } from "./ui";

function Figures(props: { summary: NaviExtension.ReviewSummary }) {
  const summary = props.summary;
  const { finance, health, selection } = summary;
  // Two columns preserve the figure hierarchy on compact Android widths.
  const values = [
    {
      label: "支出",
      value: finance
        ? flowAmount(
            finance.spending.current_minor,
            finance.spending.current_records,
            selection.currency,
          )
        : "—",
    },
    {
      label: "净资产变化",
      value:
        finance?.net_worth.status === "complete"
          ? signedMoney(finance.net_worth.change_minor, "CNY")
          : "—",
    },
    { label: "体重变化", value: weight(health?.current.weight_change_kg ?? null) },
    {
      label: "日均摄入",
      value: measured(health?.current.average?.kcal ?? null, "kcal"),
      caption: "仅记录日",
    },
  ];
  return (
    <Stack gap={14}>
      {[values.slice(0, 2), values.slice(2)].map((pair) => (
        <View style={{ flexDirection: fontScale() > 1.2 ? "column" : "row", gap: 12 }}>
          {pair.map((item) => (
            <Figure {...item} />
          ))}
        </View>
      ))}
    </Stack>
  );
}

function Topics(props: { summary: NaviExtension.ReviewSummary; open: (route: string) => void }) {
  const { finance, health, events, notes, selection } = props.summary;
  return (
    <Panel title="分项回顾">
      {finance && (
        <Row
          title="查看财务详情"
          subtitle={`收入 ${flowAmount(finance.income.current_minor, finance.income.current_records, selection.currency)} · 前期支出 ${flowAmount(finance.spending.previous_minor, finance.spending.previous_records, selection.currency)}`}
          id="open-finance"
          onPress={() => props.open("finance")}
        />
      )}
      {health && (
        <Row
          title="查看身体详情"
          subtitle={`${intake(health.current)} · 平均睡眠 ${sleep(health.current.recovery.sleep_seconds)}`}
          id="open-body"
          onPress={() => props.open("body")}
        />
      )}
      {events && (
        <Row
          title="查看事件详情"
          subtitle={
            events.items.length
              ? short(
                  events.items
                    .slice(0, 2)
                    .map((item) => `${item.name} ${eventAmount(item.current, item.unit)}`)
                    .join(" · "),
                  150,
                )
              : "所选期间没有可显示的事件类型。"
          }
          value={`${events.total} 种`}
          id="open-events"
          onPress={() => props.open("events")}
        />
      )}
      {notes && (
        <Row
          title="查看与编辑笔记"
          subtitle={
            notes.items.length
              ? short(notes.items[notes.items.length - 1].text, 140)
              : "本期还没有复盘笔记。"
          }
          value={`${notes.items.length} 条`}
          id="open-notes"
          onPress={() => props.open("notes")}
        />
      )}
    </Panel>
  );
}

export function Overview(props: PageProps) {
  const selection = signal(props.selection);
  const summary = useQuery<NaviExtension.ReviewSummary>(
    ID,
    () => props.scope,
    () => ({ type: "review-summary", selection: selection() }),
    () => props.active !== false,
  );
  return (
    <Stack gap={18}>
      <Period overview selection={selection()} summary={summary.data()} onChange={selection.set} />
      <Resource {...summary}>{(value) => <Figures summary={value} />}</Resource>
      <ReadingOverview {...props} active={props.active} selection={selection()} />
      <QuestionCapsules
        ask={(question) =>
          props.run({
            type: "review-reading",
            selection: selection(),
            target: { type: "ask", question },
          })
        }
      />
      <Resource {...summary}>
        {(value) => (
          <Topics summary={value} open={(route) => openPage(props.run, route, value.selection)} />
        )}
      </Resource>
      <PeriodControls selection={selection()} onChange={selection.set} />
    </Stack>
  );
}
