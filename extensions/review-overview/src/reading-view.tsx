// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { Period } from "./period";
import { textParts } from "./text-parts";

export const READING_PAGE_SIZE = 12;
export const ASK_KEY = "reading-question";
export const QUESTIONS = ["钱都花在哪了？", "和上一期比呢？", "体重有什么变化？"];
export function askError(question: string): string | null {
  const note = /^(记一下：|记一下:|记下：|Note:|note:)(.*)$/s.exec(question.trim());
  if (!note) {
    return null;
  }
  const line = note[2].trim();
  return [...line].length > 280 ? "笔记最长 280 字，请缩短后再发送。" : null;
}

function ReadingRow({
  row,
  index,
  previous,
}: {
  row: NaviExtension.ReviewReadingRow;
  index: number;
  previous: NaviExtension.ReviewReadingRow | undefined;
}): JSX.Element {
  switch (row.type) {
    case "text": {
      const heading =
        previous?.type === "text" && previous.role === row.role
          ? null
          : row.role === "highlight"
            ? "要点"
            : row.role === "note"
              ? "补充说明"
              : null;
      return heading ? (
        <stack>
          <text text={heading} />
          <text text={row.text} />
        </stack>
      ) : (
        <text text={row.text} />
      );
    }
    case "fact": {
      const label = `${row.label} ${row.value}`;
      if ([...label].length <= 160) {
        return <button label={label} action={`reading-fact-${index}`} payload={{ id: row.id }} />;
      }
      return (
        <stack>
          {textParts(row.label).map((part) => (
            <text text={part} />
          ))}
          {textParts(row.value).map((part) => (
            <text text={part} />
          ))}
          <button label="查看计算依据" action={`reading-fact-${index}`} payload={{ id: row.id }} />
        </stack>
      );
    }
    case "follow-up":
      return (
        <stack>
          {[...row.question].length > 160 &&
            textParts(row.question).map((part) => <text text={part} />)}
          <button
            label={[...row.question].length > 160 ? "继续追问" : row.question}
            action={`reading-follow-up-${index}`}
            payload={{ kind: row.kind, index: row.index }}
          />
        </stack>
      );
  }
}
function ReadingContent({ status }: { status: NaviExtension.ReviewReadingStatus }): JSX.Element {
  switch (status.status) {
    case "empty":
      return (
        <card title="本期解读">
          <text text="从记录一周开始。回顾会比较各期支出、摄入、体重与净资产变化。" />
        </card>
      );
    case "in-progress":
      return (
        <card title="本期解读">
          <text text="这一周仍在进行中；结束后可生成解读，也可以查看上周或上月。" />
        </card>
      );
    case "preparing":
      return (
        <card title="本期解读">
          <text text="正在准备扩展汇总数字…" />
        </card>
      );
    case "idle":
      return (
        <card title="本期解读">
          <text text="让 AI 读一读所选期间，看看哪里变了。" />
          <button label="生成解读" action="generate-reading" />
          <text text="只发送本期汇总数字及名称，不包含逐条记录、笔记或照片。解读中的数字由应用计算。" />
        </card>
      );
    case "running":
      return (
        <card title="本期解读">
          <text text="正在解读所选期间…" />
          <button label="停止" action="stop-reading" />
        </card>
      );
    case "failed":
      return (
        <card title={status.title}>
          {textParts(status.detail).map((part) => (
            <text text={part} />
          ))}
          <text text={`代码 ${status.code}`} />
          {status.setup ? (
            <button label="配置模型" action="reading-model-settings" />
          ) : (
            <button label="重试" action="generate-reading" />
          )}
        </card>
      );
    case "done": {
      const { page } = status;
      return (
        <card title="本期解读">
          {page.items.map((row, index) => (
            <ReadingRow
              row={row}
              index={index}
              previous={index > 0 ? page.items[index - 1] : undefined}
            />
          ))}
          <text
            text={
              page.total === 0
                ? "共 0 个内容项"
                : `第 ${page.offset + 1}–${page.offset + page.items.length} / 共 ${page.total} 个内容项`
            }
          />
          {page.offset > 0 && (
            <button
              label="上一页解读"
              action="reading-prev"
              payload={{ offset: Math.max(0, page.offset - page.limit) }}
            />
          )}
          {page.offset + page.items.length < page.total && (
            <button
              label="下一页解读"
              action="reading-next"
              payload={{ offset: page.offset + page.limit }}
            />
          )}
          {textParts(`模型 · ${status.by}`).map((part) => (
            <text text={part} />
          ))}
          <text text="数字来自你的记录，查看来源可核对应用计算依据。" />
          <button label="重新生成" action="generate-reading" />
        </card>
      );
    }
  }
}

export function ReadingPage({
  summary,
  question,
}: {
  summary: NaviExtension.ReviewReading;
  question: string;
}): JSX.Element {
  const problem = askError(question);
  return (
    <stack>
      <Period summary={summary} />
      <ReadingContent status={summary.status} />
      <card title="问问这一期">
        <control
          control={{
            key: ASK_KEY,
            binding: "state",
            label: "问问这一期",
            value: question,
            spec: { type: "text", max_chars: 400, allow_empty: true },
          }}
        />
        {problem ? (
          <text text={problem} />
        ) : (
          question.trim().length > 0 && <button label="发送问题或笔记" action="reading-ask" />
        )}
        <text text="提问会打开尚未发送的对话；输入「记一下：…」可为本期末日添加笔记，须先确认。" />
        {QUESTIONS.map((suggestion, index) => (
          <button
            label={suggestion}
            action={`reading-suggestion-${index}`}
            payload={{ question: suggestion }}
          />
        ))}
      </card>
    </stack>
  );
}
