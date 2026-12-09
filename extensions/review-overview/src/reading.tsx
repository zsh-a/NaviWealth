import { useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action as DesignAction,
  DesignIcon,
  DesignText,
  Hairline,
  IconAction,
  palette,
  Surface,
  textStyle,
} from "naviwealth-sdk/ui";
import { batch, effect, fontScale, signal, View } from "nsh";
import { Input } from "nsh/base";
import { ID, openPage, type PageProps } from "./page-types";
import { Period } from "./period";
import type { Selection } from "./selection";
import { Action, Footnote, Label, Pager, PageStack, Panel, Resource, Row, Stack } from "./ui";

const READING_PAGE_SIZE = 12;
export const QUESTIONS = ["钱都花在哪了？", "睡眠和头疼有关吗？", "和上一期比呢？"];
function askError(question: string): string | null {
  const note = /^(记一下：|记一下:|记下：|Note:|note:)(.*)$/s.exec(question.trim());
  return note && [...note[2].trim()].length > 280 ? "笔记最长 280 字，请缩短后再发送。" : null;
}

function ReadingContent(props: {
  status: NaviExtension.ReviewReadingStatus;
  execute: (target: NaviExtension.ReviewReadingTarget) => void;
  compact?: boolean;
  onOffset?: (offset: number) => void;
  open?: () => void;
}) {
  return () => {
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
          <Stack gap={8}>
            <DesignText variant="body">比较这一期与上一期，看看哪里变了。</DesignText>
            <View style={{ flexDirection: "row", flexWrap: "wrap", alignItems: "center", gap: 8 }}>
              <DesignAction
                label="生成解读"
                variant="tonal"
                size="compact"
                leading={<DesignIcon icon="sparkle" tone="accent" size={15} />}
                id="generate-reading"
                run={() => props.execute({ type: "generate" })}
              />
              {props.open && (
                <DesignAction
                  label="完整解读"
                  variant="quiet"
                  size="compact"
                  id="open-reading"
                  run={props.open}
                />
              )}
            </View>
            <DesignText variant="caption" tone="muted">
              {props.compact
                ? "仅发送两期汇总，不发送逐条记录、笔记或照片。"
                : "只发送所选期间与对比期的汇总数字及名称，不包含逐条记录、笔记或照片。解读中的数字由应用计算。"}
            </DesignText>
          </Stack>
        );
      case "running":
        return (
          <Stack>
            <Label>正在解读所选期间…</Label>
            <View style={{ alignItems: "flex-start" }}>
              <Action
                label="停止"
                id="stop-reading"
                onPress={() => props.execute({ type: "stop" })}
              />
            </View>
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
        return (
          <Stack gap={8}>
            {status.page.items.map((row, index) => {
              if (row.type === "text") {
                const previous = status.page.items[index - 1];
                if (previous?.type === "text" && previous.role === row.role) {
                  return null;
                }
                const chunks: string[] = [row.text];
                for (const next of status.page.items.slice(index + 1)) {
                  if (next.type !== "text" || next.role !== row.role) {
                    break;
                  }
                  chunks.push(next.text);
                }
                return (
                  <Stack gap={4}>
                    {row.role === "highlight" && (
                      <DesignText variant="caption" tone="accent">
                        要点
                      </DesignText>
                    )}
                    {row.role === "note" && (
                      <DesignText variant="caption" tone="muted">
                        补充说明
                      </DesignText>
                    )}
                    <DesignText
                      variant={row.role === "highlight" ? "headline" : "body"}
                      tone={row.role === "note" ? "muted" : "body"}
                    >
                      {chunks.join("")}
                    </DesignText>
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
                <Row
                  title={row.question}
                  subtitle="继续追问"
                  id={`reading-follow-up-${index}`}
                  onPress={() =>
                    props.execute({ type: "follow-up", kind: row.kind, index: row.index })
                  }
                />
              );
            })}
            {props.compact && status.page.items.length < status.page.total && (
              <Footnote>另有 {status.page.total - status.page.items.length} 项解读内容</Footnote>
            )}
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
            <Footnote>模型 · {status.by} · 数字来自你的记录，查看来源可核对应用计算依据。</Footnote>
            {!props.compact && (
              <View style={{ alignItems: "flex-start" }}>
                <Action
                  label="重新生成"
                  quiet
                  size="compact"
                  id="generate-reading"
                  onPress={() => props.execute({ type: "generate" })}
                />
              </View>
            )}
          </Stack>
        );
      }
    }
  };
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
    () => JSON.stringify(props.selection),
  );
  const execute = (target: NaviExtension.ReviewReadingTarget) => {
    const current = reading.data();
    if (current) {
      props.run({ type: "review-reading", selection: current.selection, target });
    }
  };
  const open = () => openPage(props.run, "reading", props.selection);
  const ask = (question: string) => execute({ type: "ask", question });
  return (
    <Panel>
      <View style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>
        <DesignIcon icon="sparkle" tone="accent" size={18} />
        <DesignText variant="headline">AI 解读</DesignText>
      </View>
      <Surface kind="content" padding={16} radius={18} gap={10}>
        <Resource {...reading}>
          {(result) => (
            <ReadingContent compact status={result().status} execute={execute} open={open} />
          )}
        </Resource>
        {reading.data()?.status.status !== "idle" && (
          <View style={{ alignItems: "flex-start" }}>
            <DesignAction
              label="完整解读与依据"
              variant="quiet"
              size="compact"
              id="open-reading"
              run={open}
            />
          </View>
        )}
        <Hairline />
        <AskComposer ask={ask} inline disabled={!reading.data()} />
        <QuestionCapsules ask={ask} disabled={!reading.data()} />
      </Surface>
    </Panel>
  );
}

export function QuestionCapsules(props: { ask: (question: string) => void; disabled?: boolean }) {
  return (
    <Stack gap={4}>
      {[QUESTIONS.slice(0, 2), QUESTIONS.slice(2)].map((questions, group) => (
        <View
          style={{
            flexDirection: fontScale() > 1.2 ? "column" : "row",
            alignItems: "flex-start",
            flexWrap: "wrap",
            gap: 4,
          }}
        >
          {questions.map((question, i) => (
            <DesignAction
              label={question}
              variant="ghost"
              id={`reading-suggestion-${group * 2 + i}`}
              disabled={props.disabled}
              run={() => props.ask(question)}
            />
          ))}
        </View>
      ))}
    </Stack>
  );
}

/** The same contextual composer in the overview and the full reading. A
 * question opens an unsent conversation; a note is only written by the host
 * after confirmation. Keeping the draft lets the owner cancel and retry. */
function AskComposer(props: {
  ask: (question: string) => void;
  inline?: boolean;
  disabled?: boolean;
}) {
  const question = signal("");
  const p = palette();
  const problem = () => askError(question().trim());
  const ready = () => !props.disabled && !!question().trim() && !problem();
  const input = () => (
    <View style={{ flexDirection: "row", alignItems: "center", gap: 4, paddingLeft: 10 }}>
      <Input
        testID="extension-control-reading-question"
        accessibilityLabel="问问这一期"
        value={question()}
        maxLength={400}
        multiline
        placeholder="问问这一期，或记一下：…"
        onChange={({ value }) => question.set(value)}
        style={{
          ...textStyle("body"),
          minWidth: 0,
          flex: 1,
          minHeight: 44,
          maxHeight: 132,
          padding: 4,
          borderWidth: 0,
          backgroundColor: "transparent",
          color: p().ink,
        }}
      />
      <IconAction
        icon="send"
        variant="contrast"
        label="发送问题或笔记"
        id="reading-ask"
        disabled={!ready()}
        run={() => {
          if (ready()) {
            props.ask(question().trim());
          }
        }}
      />
    </View>
  );
  return (
    <Stack gap={4}>
      {props.inline ? (
        <View style={{ borderRadius: 16, padding: 4, backgroundColor: p().well }}>{input()}</View>
      ) : (
        <Surface kind="floating" radius={28} padding={4} gap={0}>
          {input()}
        </Surface>
      )}
      {problem() && (
        <DesignText variant="caption" tone="danger">
          {problem()}
        </DesignText>
      )}
    </Stack>
  );
}

export function ReadingPage(props: PageProps) {
  const selection = signal(props.selection);
  const offset = signal(0);
  const reading = useQuery<NaviExtension.ReviewReading>(
    ID,
    () => props.scope,
    () => ({
      type: "review-reading",
      selection: selection(),
      page: { offset: offset(), limit: READING_PAGE_SIZE },
    }),
    () => props.active !== false,
    () => "review-reading",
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
  const execute = (target: NaviExtension.ReviewReadingTarget) => {
    const displayed = reading.display();
    if (displayed) {
      props.run({ type: "review-reading", selection: displayed.selection, target });
    }
  };
  function change(next: Selection) {
    batch(() => {
      offset.set(0);
      selection.set(next);
    });
  }
  return (
    <PageStack>
      <Period
        currencies
        selection={selection()}
        summary={reading.display()}
        pending={reading.previous()}
        updating={reading.loading()}
        onChange={change}
      />
      <Panel title="本期解读" glass>
        <Resource {...reading}>
          {(value) => (
            <ReadingContent
              status={value().status}
              execute={execute}
              onOffset={(value) => {
                if (!reading.previous()) {
                  offset.set(value);
                }
              }}
            />
          )}
        </Resource>
      </Panel>
      <Stack gap={8}>
        <AskComposer
          ask={(question) => execute({ type: "ask", question })}
          disabled={!reading.data()}
        />
        <Footnote>
          提问会打开尚未发送的对话；输入「记一下：…」可为本期末日添加笔记，须先确认。
        </Footnote>
        <QuestionCapsules
          ask={(text) => execute({ type: "ask", question: text })}
          disabled={!reading.data()}
        />
      </Stack>
    </PageStack>
  );
}
