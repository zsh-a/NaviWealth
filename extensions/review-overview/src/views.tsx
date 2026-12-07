// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { eventAmount } from "./event-format";
import { FinanceDetail } from "./finance";
import { flowAmount, measured, short, signedMoney, span, weight } from "./format";
import { intake, sleep } from "./health-format";
import { Period } from "./period";
import { QUESTIONS } from "./reading-view";
import { MAX_BACK, periodKey, periodLabel, periodOptions } from "./selection";

export function ReviewDenied(): JSX.Element {
  return <text text="请在扩展权限中允许读取回顾汇总，才能查看所选期间的记录。" />;
}

function Figures({ summary }: { summary: NaviExtension.ReviewSummary }): JSX.Element {
  const { finance, health, selection } = summary;
  return (
    <row>
      <figure
        label="支出"
        scale="tile"
        value={
          finance
            ? flowAmount(
                finance.spending.current_minor,
                finance.spending.current_records,
                selection.currency,
              )
            : "—"
        }
      />
      <figure
        label="净资产变化"
        scale="tile"
        value={
          finance?.net_worth.status === "complete"
            ? signedMoney(finance.net_worth.change_minor, "CNY")
            : "—"
        }
      />
      <figure
        label="体重变化"
        scale="tile"
        value={weight(health?.current.weight_change_kg ?? null)}
      />
      <figure
        label="日均摄入"
        scale="tile"
        caption="仅记录日"
        value={measured(health?.current.average?.kcal ?? null, "kcal")}
      />
    </row>
  );
}

function OverviewPeriod({ summary }: { summary: NaviExtension.ReviewSummary }): JSX.Element {
  const { selection, current, previous_full } = summary;
  const selected = periodKey(selection);
  const priorKey = `${selection.period}-${selection.back + 1}`;
  return (
    <section>
      <segments
        label="期间"
        options={periodOptions(selection).map(({ label, value }) => ({
          label,
          action: `period-${value}`,
          selected: value === selected,
          detail:
            value === selected
              ? span(current)
              : value === priorKey
                ? span(previous_full)
                : undefined,
        }))}
      />
      <text
        text={`${periodLabel(selection)} · ${span(current)}${selection.back === 0 ? " · 进行中" : ""}`}
      />
    </section>
  );
}

/** Keep period navigation and currency available without displacing the
 * current period's overview, reading and domain links. */
function OverviewControls({
  selection,
}: {
  selection: NaviExtension.ReviewSelection;
}): JSX.Element {
  return (
    <section title="回顾期间">
      <row>
        {selection.back < MAX_BACK && (
          <action-button label="较早一期" action="older" variant="ghost" />
        )}
        {selection.back > 0 && <action-button label="较近一期" action="newer" variant="ghost" />}
      </row>
      <segments
        label="金额币种"
        options={["CNY", "HKD", "USD"].map((label) => ({
          label,
          action: `currency-${label.toLowerCase()}`,
          selected: selection.currency === label,
        }))}
      />
    </section>
  );
}

function Topics({ summary }: { summary: NaviExtension.ReviewSummary }): JSX.Element {
  const { finance, health, events, notes, selection } = summary;
  return (
    <section title="分项回顾">
      {finance && (
        <action-row
          label="查看财务详情"
          subtitle={`收入 ${flowAmount(finance.income.current_minor, finance.income.current_records, selection.currency)} · 前期支出 ${flowAmount(finance.spending.previous_minor, finance.spending.previous_records, selection.currency)}`}
          action="open-finance"
          icon="transaction"
        />
      )}
      {health && (
        <action-row
          label="查看身体详情"
          subtitle={`${intake(health.current)} · 平均睡眠 ${sleep(health.current.recovery.sleep_seconds)}`}
          action="open-body"
          icon="weight"
        />
      )}
      {events && (
        <action-row
          label="查看事件详情"
          subtitle={
            events.items.length > 0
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
          action="open-events"
          icon="event"
        />
      )}
      {notes && (
        <action-row
          label="查看与编辑笔记"
          subtitle={
            notes.items.length
              ? short(notes.items[notes.items.length - 1].text, 140)
              : "本期还没有复盘笔记。"
          }
          value={`${notes.items.length} 条`}
          action="open-notes"
          icon="edit"
        />
      )}
    </section>
  );
}

export type OverviewStage = {
  period: NaviExtension.View;
  figures: NaviExtension.View;
  topics: NaviExtension.View;
  controls: NaviExtension.View;
};
export function overviewStage(summary: NaviExtension.ReviewSummary): OverviewStage {
  return {
    period: OverviewPeriod({ summary }),
    figures: Figures({ summary }),
    topics: Topics({ summary }),
    controls: OverviewControls({ selection: summary.selection }),
  };
}

function OverviewReading({ status }: { status: NaviExtension.ReviewReadingStatus }): JSX.Element {
  return (
    <surface>
      <section title="本期解读">
        {status.status === "empty" && (
          <text text="从记录一周开始。回顾会比较各期支出、摄入、体重与净资产变化。" />
        )}
        {status.status === "in-progress" && (
          <text text="这一期仍在进行中；结束后可生成解读，也可以查看上周或上月。" />
        )}
        {status.status === "preparing" && <text text="正在准备扩展汇总数字…" />}
        {status.status === "idle" && [
          <text text="让 AI 读一读所选期间，看看哪里变了。" />,
          <action-button
            label="生成解读"
            variant="tonal"
            icon="sparkle"
            action="generate-reading"
          />,
          <text text="只发送本期汇总数字及名称，不包含逐条记录、笔记或照片。解读中的数字由应用计算。" />,
        ]}
        {status.status === "running" && [
          <text text="正在解读所选期间…" />,
          <action-button label="停止" variant="ghost" action="stop-reading" />,
        ]}
        {status.status === "failed" && [
          <text text={short(`${status.title} · ${status.detail}`, 160)} />,
          <action-button
            label={status.setup ? "配置模型" : "重试"}
            variant="tonal"
            action={status.setup ? "reading-model-settings" : "generate-reading"}
          />,
        ]}
        {status.status === "done" &&
          status.page.items
            .filter((row) => row.type === "text")
            .slice(0, 1)
            .map((row) => <text text={short(row.text, 160)} />)}
        <action-row
          label="打开 AI 回顾与追问"
          subtitle="查看完整解读、计算依据或手动提问"
          action="open-reading"
          icon="sparkle"
        />
      </section>
    </surface>
  );
}

function QuestionCapsules(): JSX.Element {
  return (
    <stack>
      {[QUESTIONS.slice(0, 2), QUESTIONS.slice(2)].map((questions, rowIndex) => (
        <row>
          {questions.map((question, index) => (
            <action-button
              label={question}
              variant="tonal"
              action={`reading-suggestion-${rowIndex * 2 + index}`}
              payload={{ question }}
            />
          ))}
        </row>
      ))}
    </stack>
  );
}

export function ReviewOverview({
  stage,
  reading,
  isTab,
}: {
  stage: OverviewStage;
  reading: NaviExtension.ReviewReading;
  isTab: boolean;
}): JSX.Element {
  const content = [
    stage.period,
    stage.figures,
    <OverviewReading status={reading.status} />,
    <QuestionCapsules />,
    <surface>{stage.topics}</surface>,
    stage.controls,
  ];
  return isTab ? <page title="回顾">{content}</page> : <stack>{content}</stack>;
}

export function ReviewDetail({
  summary,
  today,
}: {
  summary: NaviExtension.ReviewSummary;
  today: string;
}): JSX.Element {
  const content = FinanceDetail({ summary, today });
  return (
    <stack>
      <Period summary={summary} />
      {content.type === "stack" ? content.children : content}
    </stack>
  );
}
