import { effect, fontScale, signal, View } from "nsh";
import { Input } from "nsh/base";
import { useQuery } from "../../native-sdk/runtime";
import { short } from "./format";
import { ID, openPage, type PageProps } from "./page-types";
import { Period } from "./period";
import type { Selection } from "./selection";
import { Action, colors, Label, Pager, Panel, Resource, Row, Stack } from "./ui";

const READING_PAGE_SIZE = 12;
export const QUESTIONS = ["钱都花在哪了？", "和上一期比呢？", "体重有什么变化？"];
function askError(question: string): string | null {
  const note = /^(记一下：|记一下:|记下：|Note:|note:)(.*)$/s.exec(question.trim());
  return note && [...note[2].trim()].length > 280 ? "笔记最长 280 字，请缩短后再发送。" : null;
}

function ReadingContent(props: {
  status: NaviExtension.ReviewReadingStatus;
  execute: (target: NaviExtension.ReviewReadingTarget) => void;
  compact?: boolean;
  onOffset?: (offset: number) => void;
}) {
  const status = props.status;
  switch (status.status) {
    case "empty":
      return <Label>从记录一周开始。回顾会比较各期支出、摄入、体重与净资产变化。</Label>;
    case "in-progress":
      return <Label>这一期仍在进行中；结束后可生成解读，也可以查看上周或上月。</Label>;
    case "preparing":
      return <Label>正在准备扩展汇总数字…</Label>;
    case "idle":
      return (
        <Stack>
          <Label>让 AI 读一读所选期间，看看哪里变了。</Label>
          <Action
            label="生成解读"
            tonal
            id="generate-reading"
            onPress={() => props.execute({ type: "generate" })}
          />
          <Label small muted>
            只发送本期汇总数字及名称，不包含逐条记录、笔记或照片。解读中的数字由应用计算。
          </Label>
        </Stack>
      );
    case "running":
      return (
        <Stack>
          <Label>正在解读所选期间…</Label>
          <Action label="停止" id="stop-reading" onPress={() => props.execute({ type: "stop" })} />
        </Stack>
      );
    case "failed":
      return (
        <Stack>
          <Label>{status.title}</Label>
          <Label small muted>
            {status.detail}
          </Label>
          {!props.compact && (
            <Label small muted>
              代码 {status.code}
            </Label>
          )}
          <Action
            label={status.setup ? "配置模型" : "重试"}
            tonal
            id={status.setup ? "reading-model-settings" : "generate-reading"}
            onPress={() => props.execute({ type: status.setup ? "model-settings" : "generate" })}
          />
        </Stack>
      );
    case "done": {
      if (props.compact) {
        return (
          <Stack>
            {status.page.items
              .filter((row) => row.type === "text")
              .slice(0, 1)
              .map((row) => (
                <Label>{short(row.text, 160)}</Label>
              ))}
          </Stack>
        );
      }
      return (
        <Stack>
          {status.page.items.map((row, index) => {
            if (row.type === "text") {
              const previous = status.page.items[index - 1];
              const label =
                previous?.type === "text" && previous.role === row.role
                  ? null
                  : row.role === "highlight"
                    ? "要点"
                    : row.role === "note"
                      ? "补充说明"
                      : null;
              return (
                <Stack gap={5}>
                  {label && (
                    <Label small muted>
                      {label}
                    </Label>
                  )}
                  <Label>{row.text}</Label>
                </Stack>
              );
            }
            if (row.type === "fact") {
              return (
                <Row
                  title={row.label}
                  value={row.value}
                  id={`reading-fact-${index}`}
                  onPress={() => props.execute({ type: "fact", id: row.id })}
                />
              );
            }
            return (
              <Action
                label={row.question}
                id={`reading-follow-up-${index}`}
                onPress={() =>
                  props.execute({ type: "follow-up", kind: row.kind, index: row.index })
                }
              />
            );
          })}
          {props.onOffset && (
            <Pager
              offset={status.page.offset}
              limit={status.page.limit}
              total={status.page.total}
              count={status.page.items.length}
              noun="个内容项"
              id="reading"
              onChange={props.onOffset}
            />
          )}
          <Label small muted>
            模型 · {status.by}
          </Label>
          <Label small muted>
            数字来自你的记录，查看来源可核对应用计算依据。
          </Label>
          <Action
            label="重新生成"
            id="generate-reading"
            onPress={() => props.execute({ type: "generate" })}
          />
        </Stack>
      );
    }
  }
}

export function ReadingOverview(props: PageProps) {
  const reading = useQuery<NaviExtension.ReviewReading>(
    ID,
    () => props.scope,
    () => ({
      type: "review-reading",
      selection: props.selection,
      page: { offset: 0, limit: READING_PAGE_SIZE },
    }),
    () => props.active !== false,
  );
  const execute = (target: NaviExtension.ReviewReadingTarget) =>
    props.run({ type: "review-reading", selection: props.selection, target });
  return (
    <Panel title="本期解读">
      <Resource {...reading}>
        {(result) => <ReadingContent compact status={result.status} execute={execute} />}
      </Resource>
      <Row
        title="打开 AI 回顾与追问"
        subtitle="查看完整解读、计算依据或手动提问"
        id="open-reading"
        onPress={() => openPage(props.run, "reading", props.selection)}
      />
    </Panel>
  );
}

export function QuestionCapsules(props: { ask: (question: string) => void }) {
  return (
    <Stack gap={6}>
      {[QUESTIONS.slice(0, 2), QUESTIONS.slice(2)].map((questions, group) => (
        <View
          style={{
            flexDirection: fontScale() > 1.2 ? "column" : "row",
            alignItems: "flex-start",
            flexWrap: "wrap",
            gap: 6,
          }}
        >
          {questions.map((question, i) => (
            <Action
              label={question}
              tonal
              id={`reading-suggestion-${group * 2 + i}`}
              onPress={() => props.ask(question)}
            />
          ))}
        </View>
      ))}
    </Stack>
  );
}

export function ReadingPage(props: PageProps) {
  const selection = signal(props.selection);
  const offset = signal(0);
  const question = signal("");
  const reading = useQuery<NaviExtension.ReviewReading>(
    ID,
    () => props.scope,
    () => ({
      type: "review-reading",
      selection: selection(),
      page: { offset: offset(), limit: READING_PAGE_SIZE },
    }),
    () => props.active !== false,
  );
  effect(() => {
    const status = reading.data()?.status;
    if (!status || reading.loading()) {
      return;
    }
    if (
      status.status === "done" &&
      status.page.offset > 0 &&
      status.page.offset >= status.page.total
    ) {
      offset.set(
        Math.max(0, Math.floor((status.page.total - 1) / READING_PAGE_SIZE) * READING_PAGE_SIZE),
      );
    } else if (status.status !== "done" && offset() > 0) {
      offset.set(0);
    }
  });
  const execute = (target: NaviExtension.ReviewReadingTarget) =>
    props.run({ type: "review-reading", selection: selection(), target });
  function change(next: Selection) {
    offset.set(0);
    selection.set(next);
  }
  return (
    <Stack>
      <Period selection={selection()} summary={reading.data()} onChange={change} />
      <Panel title="本期解读">
        <Resource {...reading}>
          {(value) => (
            <ReadingContent status={value.status} execute={execute} onOffset={offset.set} />
          )}
        </Resource>
      </Panel>
      <Panel title="问问这一期">
        <Input
          testID="extension-control-reading-question"
          accessibilityLabel="问问这一期"
          value={question()}
          maxLength={400}
          multiline
          placeholder="问问这一期"
          onChange={({ value }) => question.set(value)}
          style={{
            minHeight: 68,
            borderWidth: 0.5,
            borderColor: colors().line,
            borderRadius: 12,
            padding: 12,
            color: colors().ink,
            fontSize: 16,
            backgroundColor: colors().bottom,
          }}
        />
        {() => {
          const text = question().trim();
          const problem = askError(text);
          return problem ? (
            <Label>{problem}</Label>
          ) : text ? (
            <Action
              label="发送问题或笔记"
              id="reading-ask"
              tonal
              onPress={() => execute({ type: "ask", question: text })}
            />
          ) : null;
        }}
        <Label small muted>
          提问会打开尚未发送的对话；输入「记一下：…」可为本期末日添加笔记，须先确认。
        </Label>
        <QuestionCapsules ask={(text) => execute({ type: "ask", question: text })} />
      </Panel>
    </Stack>
  );
}
