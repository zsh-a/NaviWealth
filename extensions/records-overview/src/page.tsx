import { shiftDay } from "naviwealth-sdk/dates";
import { kindNames } from "naviwealth-sdk/format";
import {
  command,
  type NativePageProps,
  type PageScope,
  useDay,
  useInfiniteQuery,
} from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ContinuousList,
  DesignText,
  IconAction,
  Note,
  palette,
  Row,
  Screen,
  Section,
  Surface,
  Tabs,
} from "naviwealth-sdk/ui";
import { cleanup, computed, signal, View } from "nsh";
import { Input } from "nsh/base";
import type { ViewRef } from "nsh/types";
import { dateLabel } from "./presentation";
import { ID, initialDay, type Kind, kinds, queryKinds } from "./queries";
import { type TimelineItem, type TimelineProjection, timelineItems } from "./timeline";
import { DateBand, Drafts, TimelineRow } from "./timeline-ui";

const HISTORY_DAYS = 3660; // The records-overview manifest grants this inclusive window.

function Timeline(props: {
  scope: PageScope;
  active: () => boolean;
  run: (c: NaviExtension.Command) => void;
  error?: string | null;
}) {
  const p = palette();
  const { day: current, error: clockError } = useDay();
  const focus = props.scope.type === "feature" && props.scope.route === "record-day";
  const filter =
    props.scope.type === "feature" && typeof props.scope.params.filter === "string"
      ? props.scope.params.filter
      : "all";
  const kind = signal<Kind>(
    filter === "transactions"
      ? "transaction"
      : filter === "body"
        ? "body"
        : kinds.includes(filter as Exclude<NaviExtension.RecordType, "draft">)
          ? (filter as Kind)
          : "all",
  );
  const period = signal(HISTORY_DAYS);
  const end = signal(initialDay(props.scope));
  const to = () => end() ?? current();
  const from = () => {
    const day = to();
    return day ? (focus ? day : shiftDay(day, 1 - period())) : undefined;
  };
  const searchInput = signal("");
  const search = signal("");
  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  cleanup(() => clearTimeout(searchTimer));
  function changeSearch(value: string) {
    searchInput.set(value);
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => {
      // Only the settled text invalidates the native record query.
      search.set(value);
    }, 180);
  }
  const filterOpen = signal(false);
  const toolsOpen = signal(false);
  const weightsOnly = signal(false);
  const drafts = useInfiniteQuery<NaviExtension.PendingDraftsResult, NaviExtension.RecordRow>(
    ID,
    () => props.scope,
    (page) => (focus ? null : { type: "pending-drafts", page }),
    props.active,
    4,
    (value) => value.page,
  );
  const query = useInfiniteQuery<NaviExtension.RecordsResult, NaviExtension.RecordRow>(
    ID,
    () => props.scope,
    (page) => {
      const start = from(),
        last = to();
      return start && last
        ? {
            type: "records",
            from: start,
            to: last,
            kinds: queryKinds(kind()),
            search: search().trim() || null,
            weights_only: kind() === "body" && weightsOnly(),
            page,
          }
        : null;
    },
    props.active,
    16,
    (value) => value.page,
  );
  const projection = computed<TimelineProjection>((previous) =>
    timelineItems(query.pages(), previous),
  );
  const index = () => query.pages()[0]?.index;
  let top: ViewRef | undefined;
  function returnToday() {
    end.set(undefined);
    top?.reveal({ vertical: "start", animated: false });
  }
  // Warm tabs retain their scroll view and the List anchors its first visible
  // key across append and source revision changes.
  function select(value: Kind) {
    kind.set(value);
  }
  function move(day: string) {
    end.set(day);
  }
  function openRecord(r: NaviExtension.RecordRow) {
    if (r.actions.includes("open")) {
      props.run({ type: "record-action", record: r.record, action: "open" });
    }
  }
  function utility(target: NaviExtension.RecordUtilityTarget) {
    toolsOpen.set(false);
    props.run({ type: "record-utility", target });
  }
  const empty = () =>
    !focus && drafts.total() === 0 && query.total() === 0 && kind() === "all" && !search().trim();
  const toolbar = () => (
    <View
      ref={(node) => {
        top = node;
      }}
      style={{ flexDirection: "row", alignItems: "center", gap: 2 }}
    >
      <IconAction
        icon="filter"
        label="记录筛选"
        id="toggle-filters"
        run={() => {
          toolsOpen.set(false);
          filterOpen.set(!filterOpen());
        }}
      />
      <IconAction
        icon="more"
        label="更多记录操作"
        id="record-tools"
        run={() => {
          filterOpen.set(false);
          toolsOpen.set(!toolsOpen());
        }}
      />
      <IconAction
        icon="calendar"
        label="记录日历"
        id="open-calendar"
        disabled={!to()}
        run={() => {
          const day = to();
          if (day) {
            utility({ type: "choose-day", day, filter: kind() });
          }
        }}
      />
    </View>
  );
  const body = () => (
    <>
      {props.error && <Note error>{props.error}</Note>}
      {clockError() && <Note error>{clockError()}</Note>}
      {toolsOpen() && (
        <View testID="extension-record-tools-panel">
          <Surface padding={10} gap={2} radius={18}>
            <Row>
              <Action
                label="新增记录"
                size="compact"
                id="new-entry"
                run={() => utility({ type: "new-entry" })}
              />
              <Action
                label="导入账单"
                size="compact"
                id="statement-import"
                run={() => utility({ type: "statement-import" })}
              />
            </Row>
          </Surface>
        </View>
      )}
      {focus && (
        <View style={{ gap: 4 }}>
          <Row>
            <DesignText variant="headline">{to()}</DesignText>
            <Action
              label="‹"
              accessibilityLabel="上一记录日"
              size="compact"
              disabled={!index()?.previous}
              id="focus-prev"
              run={() => {
                const day = index()?.previous;
                if (day) {
                  move(day);
                }
              }}
            />
            <Action
              label="全部日期"
              size="compact"
              id="all-days"
              run={() => utility({ type: "all-days" })}
            />
            <Action
              label="›"
              accessibilityLabel="下一记录日"
              size="compact"
              disabled={!index()?.next}
              id="focus-next"
              run={() => {
                const day = index()?.next;
                if (day) {
                  move(day);
                }
              }}
            />
          </Row>
        </View>
      )}
      <Tabs
        label="记录类型"
        options={(["all", "transaction", "meal", "body", "event"] as Kind[]).map((k) => ({
          value: k,
          label:
            k === "all"
              ? "全部"
              : k === "body"
                ? "身体"
                : k === "transaction"
                  ? "收支"
                  : kindNames[k],
          accessibilityLabel: `记录类型: ${k === "all" ? "全部" : k === "body" ? "身体" : kindNames[k]}`,
          id: `kind-${k}`,
        }))}
        selected={kind() === "weight" || kind() === "garmin" ? "body" : kind()}
        onChange={(value) => select(value as Kind)}
      />
      {["body", "weight", "garmin"].includes(kind()) && (
        <Row>
          {(["body", "weight", "garmin"] as Kind[]).map((k) => (
            <Action
              label={k === "body" ? "全部身体" : kindNames[k as "weight" | "garmin"]}
              id={`body-${k}`}
              size="compact"
              selected={kind() === k}
              run={() => select(k)}
            />
          ))}
          {kind() === "body" && (
            <Action
              label="仅有体重的日期"
              size="compact"
              selected={weightsOnly()}
              run={() => {
                weightsOnly.set(!weightsOnly());
              }}
            />
          )}
        </Row>
      )}
      {filterOpen() && (
        <Section title="记录筛选">
          {!focus && (
            <>
              <Note>
                {from()} — {to()}
              </Note>
              <Row>
                {[HISTORY_DAYS, 7, 30, 90, 365].map((days) => (
                  <Action
                    label={days === HISTORY_DAYS ? "全部日期" : `近 ${days} 天`}
                    id={days === HISTORY_DAYS ? "period-all" : `period-${days}`}
                    size="compact"
                    selected={period() === days}
                    run={() => {
                      period.set(days);
                    }}
                  />
                ))}
              </Row>
              <Action label="回到今天" id="range-today" size="compact" run={returnToday} />
            </>
          )}
          <Input
            accessibilityLabel="搜索记录"
            placeholder="搜索记录"
            value={searchInput()}
            maxLength={120}
            onChange={(event) => changeSearch(event.value)}
            style={{
              minHeight: p().touch,
              paddingHorizontal: 12,
              paddingVertical: 10,
              borderRadius: 12,
              borderWidth: 0.5,
              borderColor: p().line,
              color: p().ink,
            }}
          />
        </Section>
      )}
      {!focus && <Drafts resource={drafts} run={props.run} />}
      {query.total() === 0 &&
        (focus || drafts.total() === 0 || kind() !== "all" || !!search().trim()) && (
          <Surface padding={16} gap={12} radius={18}>
            <DesignText variant="title">还没有记录</DesignText>
            <Note>{focus ? "此日期没有符合筛选的记录。" : "所选区间与筛选条件下没有记录。"}</Note>
            {empty() && !toolsOpen() && (
              <Row>
                <Action
                  primary
                  label="新增记录"
                  id="new-entry"
                  run={() => utility({ type: "new-entry" })}
                />
                <Action
                  label="导入账单"
                  id="statement-import"
                  run={() => utility({ type: "statement-import" })}
                />
              </Row>
            )}
          </Surface>
        )}
      {query.total() !== undefined && (query.total() !== 0 || (!focus && drafts.total() === 0)) && (
        <Note>共 {query.total()} 条记录</Note>
      )}
      <View testID="extension-records-timeline" style={{ marginHorizontal: -p().gutter }}>
        <ContinuousList<TimelineItem>
          testID="records-timeline"
          items={projection().items}
          resource={query}
          keyExtractor={(item) => item.key}
          stickyHeaderIndices={projection().headers}
          estimatedItemSize={64}
          moreLabel="加载更早记录"
          loadingLabel="正在加载更早记录…"
          endContent={
            <View testID="extension-records-footer" style={{ alignItems: "center", gap: 4 }}>
              <Note>
                {focus || period() !== HISTORY_DAYS ? "已到所选日期范围末尾" : "已到最早记录"}
              </Note>
              {!focus && <Action label="回到今天" id="records-return-today" run={returnToday} />}
            </View>
          }
        >
          {(read) => () => {
            const item = read();
            return item.type === "day" ? (
              item.detail ? (
                <DateBand
                  day={item.detail}
                  filtered={kind() !== "all" || !!search().trim()}
                  current={current()}
                />
              ) : (
                <View
                  style={{
                    paddingHorizontal: p().gutter,
                    paddingVertical: 8,
                    backgroundColor: p().canvas,
                  }}
                >
                  <DesignText variant="headline">{dateLabel(item.day, current()).date}</DesignText>
                </View>
              )
            ) : (
              <View style={{ paddingHorizontal: p().gutter, paddingTop: item.first ? 4 : 0 }}>
                <TimelineRow
                  row={item.row}
                  scope={props.scope}
                  index={item.index}
                  last={item.last}
                  run={() => openRecord(item.row)}
                />
              </View>
            );
          }}
        </ContinuousList>
      </View>
    </>
  );
  return props.scope.type === "tab" ? (
    <Screen title="记录" actions={toolbar()} testID="native-records-overview">
      {body()}
    </Screen>
  ) : (
    <View style={{ gap: 16 }}>
      <View style={{ flexDirection: "row", justifyContent: "flex-end", gap: 2 }}>{toolbar()}</View>
      {body()}
    </View>
  );
}

export function Page(props: NativePageProps) {
  if (!props.granted.includes("read-records")) {
    const message = <Note>允许读取记录后，才能查看已保存的记录和待确认草稿。</Note>;
    return props.scope.type === "tab" ? <Screen title="记录">{message}</Screen> : message;
  }
  const error = signal<string | null>(null);
  const active = () => props.active !== false;
  function run(intent: NaviExtension.Command) {
    error.set(null);
    void command(ID, props.scope, intent).catch((e: unknown) => error.set(String(e)));
  }
  if (props.scope.type === "tab") {
    return <Timeline scope={props.scope} active={active} run={run} error={error()} />;
  }
  return (
    <View
      testID={`native-records-${props.scope.type === "feature" ? props.scope.route : "overview"}`}
      style={{ gap: 16 }}
    >
      {error() && <Note error>{error()}</Note>}
      <Timeline scope={props.scope} active={active} run={run} />
    </View>
  );
}
