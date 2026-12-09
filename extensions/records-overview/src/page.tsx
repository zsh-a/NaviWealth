import { shiftDay } from "naviwealth-sdk/dates";
import { kindNames } from "naviwealth-sdk/format";
import {
  command,
  type NativePageProps,
  type PageScope,
  useDay,
  useQuery,
} from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  DesignText,
  IconAction,
  Note,
  palette,
  ResourceState,
  Row,
  Screen,
  Section,
  Surface,
  Tabs,
} from "naviwealth-sdk/ui";
import { cleanup, effect, signal, View } from "nsh";
import { Input } from "nsh/base";
import { dateLabel } from "./presentation";
import { ID, initialDay, type Kind, kinds, queryKinds } from "./queries";
import { DateBand, Drafts, TimelineRow } from "./timeline-ui";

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
  const period = signal(30);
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
      offset.set(0);
      search.set(value);
    }, 180);
  }
  const filterOpen = signal(false);
  const toolsOpen = signal(false);
  const weightsOnly = signal(false);
  const offset = signal(0);
  const draftOffset = signal(0);
  const drafts = useQuery<NaviExtension.PendingDraftsResult>(
    ID,
    () => props.scope,
    () => (focus ? null : { type: "pending-drafts", page: { offset: draftOffset(), limit: 4 } }),
    props.active,
  );
  const query = useQuery<NaviExtension.RecordsResult>(
    ID,
    () => props.scope,
    () => {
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
            page: { offset: offset(), limit: 8 },
          }
        : null;
    },
    props.active,
  );
  // A direct discard or record deletion can shrink the last page. Keep the
  // nearest remaining page instead of leaving an empty paginated view.
  effect(() => {
    const page = drafts.data()?.page;
    if (page && page.offset === draftOffset() && page.offset > 0 && page.offset >= page.total) {
      draftOffset.set(Math.max(0, Math.floor((page.total - 1) / page.limit) * page.limit));
    }
  });
  effect(() => {
    const page = query.data()?.page;
    if (page && page.offset === offset() && page.offset > 0 && page.offset >= page.total) {
      offset.set(Math.max(0, Math.floor((page.total - 1) / page.limit) * page.limit));
    }
  });
  function select(value: Kind) {
    kind.set(value);
    offset.set(0);
  }
  function move(day: string) {
    end.set(day);
    offset.set(0);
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
    !focus &&
    drafts.data()?.page.total === 0 &&
    query.data()?.page.total === 0 &&
    kind() === "all" &&
    !search().trim();
  const toolbar = () => (
    <>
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
    </>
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
              disabled={!query.data()?.index?.previous}
              id="focus-prev"
              run={() => {
                const day = query.data()?.index?.previous;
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
              disabled={!query.data()?.index?.next}
              id="focus-next"
              run={() => {
                const day = query.data()?.index?.next;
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
                offset.set(0);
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
                {[7, 30, 90, 365].map((days) => (
                  <Action
                    label={`近 ${days} 天`}
                    id={`period-${days}`}
                    size="compact"
                    selected={period() === days}
                    run={() => {
                      period.set(days);
                      offset.set(0);
                    }}
                  />
                ))}
              </Row>
              <Row>
                <Action
                  label="上一时段"
                  id="range-older"
                  size="compact"
                  run={() => {
                    const day = from();
                    if (day) {
                      move(shiftDay(day, -1));
                    }
                  }}
                />
                <Action
                  label="下一时段"
                  id="range-newer"
                  size="compact"
                  disabled={to() === current()}
                  run={() => {
                    const day = to(),
                      now = current();
                    if (day && now) {
                      const next = shiftDay(day, period());
                      if (next > now) {
                        move(now);
                      } else {
                        move(next);
                      }
                    }
                  }}
                />
                <Action
                  label="回到今天"
                  id="range-today"
                  size="compact"
                  run={() => {
                    end.set(undefined);
                    offset.set(0);
                  }}
                />
              </Row>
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
      {!focus && (
        <Drafts resource={drafts} offset={(value) => draftOffset.set(value)} run={props.run} />
      )}
      <ResourceState resource={query} />
      {() => {
        const result = query.data();
        if (!result) {
          return null;
        }
        const page = result.page;
        const byDay = new Map<string, NaviExtension.RecordRow[]>();
        for (const row of page.items) {
          const list = byDay.get(row.record.day) ?? [];
          list.push(row);
          byDay.set(row.record.day, list);
        }
        return (
          <>
            {page.total === 0 ? (
              !focus &&
              drafts.data()?.page.total !== 0 &&
              kind() === "all" &&
              !search().trim() ? null : (
                <Surface padding={16} gap={12} radius={18}>
                  <DesignText variant="title">还没有记录</DesignText>
                  <Note>
                    {focus ? "此日期没有符合筛选的记录。" : "所选区间与筛选条件下没有记录。"}
                  </Note>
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
              )
            ) : (
              [...byDay].map(([day, rows]) => {
                const detail = result.index?.days.find((d) => d.day === day);
                return (
                  <View style={{ gap: 0 }}>
                    {detail ? (
                      <DateBand
                        day={detail}
                        filtered={kind() !== "all" || !!search().trim()}
                        current={current()}
                      />
                    ) : (
                      <DesignText variant="headline">{dateLabel(day, current()).date}</DesignText>
                    )}
                    <View testID="extension-timeline-rail" style={{ paddingTop: 4 }}>
                      {rows.map((r, i) => (
                        <TimelineRow
                          row={r}
                          scope={props.scope}
                          index={page.items.indexOf(r)}
                          last={i === rows.length - 1}
                          run={() => openRecord(r)}
                        />
                      ))}
                    </View>
                  </View>
                );
              })
            )}
            {(page.total > 0 || (!focus && drafts.data()?.page.total === 0)) && (
              <View
                style={{ flexDirection: "row", alignItems: "center", flexWrap: "wrap", gap: 8 }}
              >
                {page.offset > 0 && (
                  <Action
                    label="上一页"
                    accessibilityLabel="上一页记录"
                    id="records-prev"
                    run={() => offset.set(Math.max(0, page.offset - page.limit))}
                  />
                )}
                <View style={{ flex: 1, minWidth: 0 }}>
                  <Note>共 {page.total} 条记录</Note>
                  {page.total > page.limit && (
                    <Note>
                      第 {page.offset + 1}–{page.offset + page.items.length} 条
                    </Note>
                  )}
                </View>
                {page.offset + page.items.length < page.total && (
                  <Action
                    label="下一页"
                    accessibilityLabel="下一页记录"
                    id="records-next"
                    run={() => offset.set(page.offset + page.limit)}
                  />
                )}
              </View>
            )}
          </>
        );
      }}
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
