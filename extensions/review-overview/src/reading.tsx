import {
  type InfiniteQueryResource,
  type QueryResource,
  useInfiniteQuery,
  useQuery,
} from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ActionRow,
  ContinuousList,
  DesignIcon,
  DesignText,
  IconAction,
  palette,
  QueryContent,
  Surface,
  textStyle,
} from "naviwealth-sdk/ui";
import { computed, fontScale, signal, View } from "nsh";
import { Input } from "nsh/base";
import { dated } from "./format";
import { tr } from "./i18n";
import { ID, openPage, type PageProps } from "./page-types";
import { Period } from "./period";
import { Footnote, Label, PageStack, Panel, Stack } from "./ui";

const READING_PAGE_SIZE = 12;
const EMPTY_READING = tr("记录支出、饮食或体重后，就能在这里比较每周和每月的变化。");
export const QUESTIONS = [tr("钱都花在哪了？"), tr("睡眠和头疼有关吗？"), tr("和上一期比呢？")];
/** The overview's one entry into a scoped, unsent conversation. */
const ASK_PERIOD = tr("这一期有什么值得注意的？");
function askError(question: string): string | null {
  const note = /^(记一下：|记一下:|记下：|Note:|note:)(.*)$/s.exec(question.trim());
  return note && [...note[2].trim()].length > 280 ? tr("笔记最长 280 字，请缩短后再发送。") : null;
}

type ReadingBlock = {
  index: number;
  startsQuestions: boolean;
  row: NaviExtension.ReviewReadingRow;
};

function readingBlocks(rows: readonly NaviExtension.ReviewReadingRow[]): ReadingBlock[] {
  const blocks: ReadingBlock[] = [];
  for (const [index, row] of rows.entries()) {
    const prior = blocks.at(-1);
    if (prior?.row.type === "text" && row.type === "text" && prior.row.role === row.role) {
      prior.row = { ...prior.row, text: prior.row.text + row.text };
    } else {
      blocks.push({
        index,
        row,
        startsQuestions:
          row.type === "follow-up" &&
          row.kind === "question" &&
          !(prior?.row.type === "follow-up" && prior.row.kind === "question"),
      });
    }
  }
  return blocks;
}

function ReadingBlockView(props: {
  block: ReadingBlock;
  disabled: boolean;
  execute: (target: NaviExtension.ReviewReadingTarget) => void;
}) {
  return () => {
    const { row, index } = props.block;
    if (row.type === "text") {
      return (
        <View style={{ paddingVertical: row.role === "highlight" ? 6 : 2 }}>
          <DesignText
            variant={row.role === "highlight" ? "headline" : "body"}
            tone={row.role === "note" ? "muted" : row.role === "highlight" ? "ink" : "body"}
          >
            {row.text}
          </DesignText>
        </View>
      );
    }
    if (row.type === "fact") {
      return (
        <ActionRow
          label={row.label}
          value={row.value}
          id={`reading-fact-${index}`}
          disabled={props.disabled}
          run={() => props.execute({ type: "fact", id: row.id })}
        />
      );
    }
    return (
      <Stack gap={2}>
        <If when={props.block.startsQuestions}>
          <DesignText variant="headline">{tr("继续追问")}</DesignText>
        </If>
        <ActionRow
          label={row.question}
          id={`reading-follow-up-${index}`}
          disabled={props.disabled}
          run={() => props.execute({ type: "follow-up", kind: row.kind, index: row.index })}
        />
      </Stack>
    );
  };
}

function ReadingContent(props: {
  status: NaviExtension.ReviewReadingStatus;
  disabled: boolean;
  execute: (target: NaviExtension.ReviewReadingTarget) => void;
  compact?: boolean;
  query?: InfiniteQueryResource<NaviExtension.ReviewReading, NaviExtension.ReviewReadingRow>;
}) {
  const rows = computed(() =>
    props.query
      ? props.query.items()
      : props.status.status === "done"
        ? props.status.page.items
        : [],
  );
  const blocks = computed(() => readingBlocks(rows()));
  type Entry = { type: "block"; block: ReadingBlock } | { type: "tail"; count: number };
  const entries = computed<Entry[]>(() => {
    const items: Entry[] = blocks().map((block) => ({ type: "block", block }));
    // Text chunks at a native page boundary may all extend the same block.
    // The trailing keyed row advances with the raw prefix so List's native
    // load-more latch resets without changing a visible paragraph's identity.
    if (props.query?.hasMore()) {
      items.push({ type: "tail", count: rows().length });
    }
    return items;
  });
  return () => {
    const status = props.status;
    switch (status.status) {
      case "empty":
        return (
          <Label small muted>
            {EMPTY_READING}
          </Label>
        );
      case "in-progress":
        return (
          <Label small muted>
            {tr("本期结束后可生成解读。")}
          </Label>
        );
      case "preparing":
        return <Label>{tr("正在准备扩展汇总数字…")}</Label>;
      case "idle":
        // The overview card puts Generate in its header; only the disclosure stays.
        if (props.compact) {
          return (
            <DesignText variant="caption" tone="muted">
              {tr("只发送两期汇总数字。")}
            </DesignText>
          );
        }
        return (
          <Stack gap={10}>
            <DesignText variant="body">
              {tr("比较这一期与上一期，用几句话说清哪里变了。")}
            </DesignText>
            <View style={{ alignItems: "flex-start" }}>
              <Action
                label={tr("生成解读")}
                variant="tonal"
                size="compact"
                leading={<DesignIcon icon="sparkle" tone="accent" size={15} />}
                id="generate-reading"
                disabled={props.disabled}
                run={() => props.execute({ type: "generate" })}
              />
            </View>
            <DesignText variant="caption" tone="muted">
              {tr(
                "只发送所选期间与对比期的汇总数字及名称，不包含逐条记录、笔记或照片。解读中的数字由应用计算。",
              )}
            </DesignText>
          </Stack>
        );
      case "running":
        return (
          <Stack>
            <Label>{tr("正在解读所选期间…")}</Label>
            <View style={{ alignItems: "flex-start" }}>
              <Action
                label={tr("停止")}
                id="stop-reading"
                disabled={props.disabled}
                run={() => props.execute({ type: "stop" })}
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
                {tr("代码 %{code}", { code: status.code })}
              </Label>
            )}
            <Action
              label={status.setup ? tr("配置模型") : tr("重试")}
              variant={status.setup ? "link" : "inline"}
              id={status.setup ? "reading-model-settings" : "generate-reading"}
              disabled={props.disabled}
              run={() => props.execute({ type: status.setup ? "model-settings" : "generate" })}
            />
          </Stack>
        );
      case "done": {
        const regenerate = (
          <View style={{ alignItems: "flex-start" }}>
            <Action
              label={status.stale ? tr("更新解读") : tr("重新生成")}
              variant={status.stale ? "tonal" : "inline"}
              size="compact"
              id="generate-reading"
              disabled={props.disabled}
              run={() => props.execute({ type: "generate" })}
            />
          </View>
        );
        const notice = status.stale && (
          <Stack gap={6}>
            <Label>{tr("汇总已变化，原解读生成于 %{date}。", { date: status.generated_on })}</Label>
            {regenerate}
          </Stack>
        );
        if (props.compact && notice) {
          return notice;
        }
        return (
          <Stack gap={8}>
            {notice}
            {props.query ? (
              <ContinuousList
                items={entries()}
                keyExtractor={(entry) =>
                  entry.type === "block" ? `block:${entry.block.index}` : `tail:${entry.count}`
                }
                resource={props.query}
                testID="reading-list"
                estimatedItemSize={96}
              >
                {(entry) => () => {
                  const row = entry();
                  return row.type === "tail" ? (
                    <View style={{ height: 1 }} />
                  ) : (
                    <View style={{ paddingBottom: 8 }}>
                      <ReadingBlockView
                        disabled={props.disabled}
                        block={row.block}
                        execute={props.execute}
                      />
                    </View>
                  );
                }}
              </ContinuousList>
            ) : (
              blocks().map((block) => (
                <ReadingBlockView disabled={props.disabled} block={block} execute={props.execute} />
              ))
            )}
            {props.compact && status.page.items.length < status.page.total && (
              <Footnote>
                {tr("另有 %{v} 项解读内容", { v: status.page.total - status.page.items.length })}
              </Footnote>
            )}
            <Footnote>
              {tr("%{date} · %{by}", {
                date: dated(status.generated_on),
                by: status.by,
              })}
            </Footnote>
            {!props.compact && !status.stale && regenerate}
          </Stack>
        );
      }
    }
  };
}

export function useOverviewReading(props: PageProps) {
  return useQuery<NaviExtension.ReviewReading>(
    ID,
    () => props.scope,
    () => ({
      type: "review-reading",
      selection: props.selection,
      page: { offset: 0, limit: READING_PAGE_SIZE },
    }),
    () => props.active !== false,
    () => "overview-reading",
  );
}

export function ReadingOverview(
  props: PageProps & {
    reading: QueryResource<NaviExtension.ReviewReading>;
    writeNote?: () => void;
  },
) {
  const reading = props.reading;
  const execute = (target: NaviExtension.ReviewReadingTarget) => {
    const current = reading.data();
    if (current) {
      props.run({ type: "review-reading", selection: current.selection, target });
    }
  };
  const open = () => openPage(props.run, "reading", props.selection);
  const inProgress = () => reading.data()?.status.status === "in-progress" && !reading.error();
  const done = () => reading.display()?.status.status === "done";
  const idle = () => reading.display()?.status.status === "idle";
  return (
    <View style={{ gap: 4 }}>
      <If when={!inProgress()}>
        <View
          style={{
            flexDirection: "row",
            flexWrap: "wrap",
            alignItems: "center",
            gap: 8,
            minHeight: 32,
          }}
        >
          <DesignIcon icon="sparkle" tone="accent" size={16} />
          <View style={{ flexGrow: 1 }}>
            <DesignText variant="headline">{tr("本期解读")}</DesignText>
          </View>
          {idle() && (
            <IconAction
              icon="info"
              id="open-reading"
              label={tr("解读说明")}
              disabled={!reading.data()}
              run={open}
            />
          )}
          {idle() ? (
            <Action
              label={tr("生成解读")}
              variant="primary"
              size="compact"
              disabled={!reading.data()}
              id="generate-reading"
              run={() => execute({ type: "generate" })}
            />
          ) : (
            <Action
              label={done() ? tr("展开全文") : tr("解读说明")}
              variant="inline"
              size="compact"
              disabled={!reading.data()}
              id="open-reading"
              run={open}
            />
          )}
        </View>
        <QueryContent
          compact
          query={reading}
          render={(result) => (
            <ReadingContent
              disabled={!reading.data()}
              compact
              status={result().status}
              execute={execute}
            />
          )}
        />
      </If>

      <View
        style={{
          flexDirection: "row",
          flexWrap: "wrap",
          alignItems: "center",
          justifyContent: "space-between",
          columnGap: 8,
        }}
      >
        <If when={inProgress()}>
          <IconAction icon="info" label={tr("期末可用")} id="open-reading" run={open} />
        </If>
        {props.writeNote && (
          <Action
            label={tr("写笔记")}
            accessibilityLabel={tr("写下本期观察")}
            leading={<DesignIcon icon="pencil" size={15} tone="accent" />}
            variant="inline"
            id="open-notes"
            run={props.writeNote}
          />
        )}
        <Action
          label={tr("问问这一期")}
          leading={<DesignIcon icon="sparkle" size={15} tone="accent" />}
          variant="inline"
          size="compact"
          id="ask-period"
          disabled={!reading.data()}
          run={() => execute({ type: "ask", question: ASK_PERIOD })}
        />
      </View>
    </View>
  );
}

export function QuestionCapsules(props: { ask: (question: string) => void; disabled?: boolean }) {
  // One wrapping row of tonal capsules: each reads as a tappable suggestion
  // and the row reflows naturally instead of stranding a fixed last group.
  return (
    <View
      style={{
        flexDirection: fontScale() > 1.2 ? "column" : "row",
        alignItems: "flex-start",
        flexWrap: "wrap",
        gap: 8,
      }}
    >
      {QUESTIONS.map((question, i) => (
        <Action
          label={question}
          variant="tonal"
          size="compact"
          id={`reading-suggestion-${i}`}
          disabled={props.disabled}
          run={() => props.ask(question)}
        />
      ))}
    </View>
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
        accessibilityLabel={tr("问问这一期")}
        value={question()}
        maxLength={400}
        multiline
        placeholder={tr("问问这一期，或记一下：…")}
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
          placeholderColor: p().muted,
          caretColor: p().accentInk,
        }}
      />
      <IconAction
        icon="send"
        variant="contrast"
        label={tr("发送问题或笔记")}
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
        <View style={{ borderRadius: 12, padding: 4, borderWidth: 1, borderColor: p().lineStrong }}>
          {input()}
        </View>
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
  const reading = useInfiniteQuery<NaviExtension.ReviewReading, NaviExtension.ReviewReadingRow>(
    ID,
    () => props.scope,
    (page) => ({
      type: "review-reading",
      selection: selection(),
      page,
    }),
    () => props.active !== false,
    READING_PAGE_SIZE,
    (value) => (value.status.status === "done" ? value.status.page : null),
    () => "reading",
  );
  const execute = (target: NaviExtension.ReviewReadingTarget) => {
    const displayed = reading.data();
    if (displayed) {
      props.run({ type: "review-reading", selection: displayed.selection, target });
    }
  };
  return (
    <PageStack>
      <Period
        currencies
        comparison="matched"
        selection={selection()}
        query={reading}
        onChange={selection.set}
      />
      <Panel first>
        <QueryContent
          query={reading}
          render={(value) => (
            <ReadingContent
              disabled={!reading.data()}
              status={value().status}
              execute={execute}
              query={reading}
            />
          )}
        />
      </Panel>
      <Stack gap={8}>
        <AskComposer
          ask={(question) => execute({ type: "ask", question })}
          disabled={!reading.data()}
        />
        <If when={!reading.items().some((row) => row.type === "follow-up")}>
          <QuestionCapsules
            ask={(text) => execute({ type: "ask", question: text })}
            disabled={!reading.data()}
          />
        </If>
      </Stack>
    </PageStack>
  );
}
