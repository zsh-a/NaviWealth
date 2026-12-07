import { cleanup, effect, locale, signal, Text, View } from "nsh";
import { Input } from "nsh/base";
import { amount, kindNames, recordValue, shiftDay } from "./format";
import { command, today, useQuery, type PageScope } from "./runtime";
import { Action, ActionRow, Figure, Note, ResourceState, Row, Section, palette } from "./ui";

const ID = "records-overview";
type Kind = "all" | "body" | Exclude<NaviExtension.RecordType, "draft">;
const kinds: Exclude<NaviExtension.RecordType, "draft">[] = [
  "transaction",
  "meal",
  "weight",
  "garmin",
  "event",
];
const actions: Record<NaviExtension.RecordAction, string> = {
  open: "打开原生记录",
  edit: "编辑记录",
  delete: "删除记录",
  review: "继续审核草稿",
};
function queryKinds(kind: Kind): NaviExtension.RecordType[] {
  return kind === "all" ? kinds : kind === "body" ? ["weight", "garmin"] : [kind];
}
function initialDay(scope: PageScope): string | undefined {
  return scope.type === "feature" && typeof scope.params.day === "string"
    ? scope.params.day
    : undefined;
}
function useToday(active: () => boolean) {
  const day = signal<string>();
  let generation = 0;
  cleanup(() => generation++);
  effect(() => {
    if (!active()) return;
    const ticket = ++generation;
    void today().then((value) => {
      if (ticket === generation) day.set(value);
    });
  });
  return day;
}

function Drafts(props: {
  scope: PageScope;
  active: () => boolean;
  run: (c: NaviExtension.Command) => void;
}) {
  const offset = signal(0);
  const drafts = useQuery<NaviExtension.PendingDraftsResult>(
    ID,
    () => props.scope,
    () => ({ type: "pending-drafts", page: { offset: offset(), limit: 4 } }),
    props.active,
  );
  return (
    <>
      <ResourceState resource={drafts} />
      {() => {
        const page = drafts.data()?.page;
        if (!page || !page.total) return null;
        return (
          <Section glass title={"共 " + page.total + " 条待审核草稿"}>
            {page.items.map((r, i) => (
              <ActionRow
                id={"record-review-" + i}
                label={r.title || "待审核草稿"}
                subtitle={r.record.day + " · " + recordValue(r)}
                disabled={!r.actions.includes("review")}
                run={() => props.run({ type: "record-action", record: r.record, action: "review" })}
              />
            ))}
            <Row>
              {page.offset > 0 && (
                <Action
                  label="上一页草稿"
                  run={() => offset.set(Math.max(0, page.offset - page.limit))}
                />
              )}
              {page.offset + page.items.length < page.total && (
                <Action label="下一页草稿" run={() => offset.set(page.offset + page.limit)} />
              )}
            </Row>
          </Section>
        );
      }}
    </>
  );
}

function DateBand(props: { day: NaviExtension.RecordDay; filtered: boolean }) {
  const p = palette();
  return (
    <View
      style={{
        position: "sticky",
        top: 0,
        zIndex: 1,
        paddingVertical: 8,
        paddingHorizontal: 6,
        gap: 3,
        backgroundColor: "transparent",
        backgroundImage: `linear-gradient(to bottom, ${p().timelineTop}, ${p().timelineBottom} 46%)`,
        backdropFilter: "blur(40px) saturate(2)",
        borderBottomWidth: 0.5,
        borderColor: p().line,
      }}
    >
      <Text style={{ color: p().ink, fontWeight: 600, fontSize: 17 }}>
        {new Intl.DateTimeFormat(locale(), {
          weekday: "long",
          month: "long",
          day: "numeric",
          timeZone: "UTC",
        }).format(new Date(props.day.day + "T00:00:00Z"))}
      </Text>
      <Note>
        {props.filtered ? "当日符合筛选 " : ""}
        {props.day.records} 条记录{props.filtered ? " · 全日汇总" : ""}
      </Note>
      <Row>
        {props.day.spending.map((item) => (
          <Note>支出 {amount(item.minor, item.currency)}</Note>
        ))}
        {props.day.kcal !== null && <Note>饮食 {props.day.kcal.toFixed(1)} kcal</Note>}
        {props.day.weight_kg !== null && <Note>体重 {props.day.weight_kg} kg</Note>}
        {props.day.garmin && <Note>有 Garmin 记录</Note>}
      </Row>
    </View>
  );
}

function Detail(props: {
  scope: PageScope;
  active: () => boolean;
  run: (c: NaviExtension.Command) => void;
}) {
  const record =
    props.scope.type === "feature" ? (props.scope.params as NaviExtension.RecordRef) : null;
  const resource = useQuery<NaviExtension.RecordRow>(
    ID,
    () => props.scope,
    () => (record ? { type: "record", record } : null),
    props.active,
  );
  return (
    <View style={{ gap: 16 }}>
      <ResourceState resource={resource} />
      {() => {
        const r = resource.data();
        if (!r) return null;
        const s = r.summary;
        return (
          <>
            <Section title={r.title || kindNames[r.record.kind]}>
              <Note>
                {r.record.day} · {r.time ?? "时间未记录"} · {kindNames[r.record.kind]}
              </Note>
              <Figure label="记录" value={recordValue(r)} large />
            </Section>
            {s.type === "transaction" && (
              <Section title="本人账户分录">
                <Note>共 {s.posting_count} 条账户分录 · 保留账本符号及原币金额</Note>
                {s.postings.map((p) => (
                  <Row>
                    <Note>{p.account}</Note>
                    <Text>{amount(p.minor, p.currency)}</Text>
                  </Row>
                ))}
              </Section>
            )}
            {s.type === "meal" && (
              <Section title="饮食记录">
                <Note>
                  {s.slot} · {s.food_count} 项食物
                </Note>
              </Section>
            )}
            {(s.type === "transaction" || s.type === "meal") && (
              <Section title="来源">
                <Note>{s.source.kind}</Note>
                {s.source.detail && <Note>{s.source.detail}</Note>}
                {s.source.version && <Note>{s.source.version}</Note>}
              </Section>
            )}
            {s.type === "garmin" && (
              <Section title="Garmin 测量">
                {Object.entries(s.summary).map(([key, value]) => (
                  <Row>
                    <Note>{key}</Note>
                    <Text>{String(value)}</Text>
                  </Row>
                ))}
              </Section>
            )}
            <Section title="记录操作">
              {r.actions.map((a) => (
                <Action
                  label={actions[a]}
                  id={"detail-" + a}
                  run={() => props.run({ type: "record-action", record: r.record, action: a })}
                />
              ))}
            </Section>
          </>
        );
      }}
    </View>
  );
}

function Calendar(props: {
  scope: PageScope;
  active: () => boolean;
  run: (c: NaviExtension.Command) => void;
}) {
  const current = useToday(props.active);
  const selected = signal(initialDay(props.scope));
  const month = () => (selected() ?? current())?.slice(0, 7);
  const from = () => (month() ? month() + "-01" : null);
  const to = () => {
    const first = from(),
      now = current();
    if (!first || !now) return null;
    const end = shiftDay(shiftDay(first, 32).slice(0, 7) + "-01", -1);
    return end > now ? now : end;
  };
  const resource = useQuery<NaviExtension.RecordDaysResult>(
    ID,
    () => props.scope,
    () => {
      const start = from(),
        end = to();
      return start && end
        ? { type: "record-days", from: start, to: end, kinds, search: null, weights_only: false }
        : null;
    },
    props.active,
  );
  function focus(day: string) {
    props.run({ type: "open-page", route: "record-day", params: { day, filter: "all" } });
  }
  return (
    <View style={{ gap: 16 }}>
      <Section title="日期记录数">
        <Row>
          <Action
            label="上个月"
            id="calendar-prev"
            run={() => {
              const first = from();
              if (first) selected.set(shiftDay(first, -1));
            }}
          />
          <Note>{month()}</Note>
          <Action
            label="下个月"
            id="calendar-next"
            disabled={month() === current()?.slice(0, 7)}
            run={() => {
              const first = from();
              if (first) selected.set(shiftDay(first, 32).slice(0, 7) + "-01");
            }}
          />
          <Action label="今天" id="calendar-today" run={() => selected.set(current())} />
        </Row>
        <ResourceState resource={resource} />
        <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 4 }}>
          {resource.data()?.index.days.map((day) => (
            <View style={{ width: "13%", minHeight: 56, alignItems: "center" }}>
              <Action
                label={day.day.slice(-2)}
                id={"day-" + day.day}
                selected={day.records > 0}
                run={() => focus(day.day)}
              />
              <Note>{day.records}</Note>
            </View>
          ))}
        </View>
        <Note>显示所有正式记录；也可以查看没有记录的日期。</Note>
        <Action
          primary
          label="查看所选日期"
          id="calendar-focus"
          disabled={!selected() && !current()}
          run={() => {
            const day = selected() ?? current();
            if (day) focus(day);
          }}
        />
      </Section>
      <Drafts scope={props.scope} active={props.active} run={props.run} />
    </View>
  );
}

function Timeline(props: {
  scope: PageScope;
  active: () => boolean;
  run: (c: NaviExtension.Command) => void;
}) {
  const p = palette();
  const current = useToday(props.active);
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
  const search = signal("");
  const filterOpen = signal(false);
  const weightsOnly = signal(false);
  const offset = signal(0);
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
  function select(value: Kind) {
    kind.set(value);
    offset.set(0);
  }
  function move(day: string) {
    end.set(day);
    offset.set(0);
  }
  function openRecord(r: NaviExtension.RecordRow) {
    props.run({ type: "open-page", route: "record-detail", params: { ...r.record } });
  }
  function utility(target: NaviExtension.RecordUtilityTarget) {
    props.run({ type: "record-utility", target });
  }
  return (
    <View style={{ gap: 16 }}>
      <Row>
        <Action
          label="记录筛选"
          id="toggle-filters"
          selected={filterOpen()}
          run={() => filterOpen.set(!filterOpen())}
        />
        <Action
          label="记录日历"
          id="open-calendar"
          disabled={!to()}
          run={() => {
            const day = to();
            if (day) props.run({ type: "open-page", route: "record-calendar", params: { day } });
          }}
        />
        <Action label="新增记录" id="new-entry" run={() => utility({ type: "new-entry" })} />
        <Action
          label="导入账单"
          id="statement-import"
          run={() => utility({ type: "statement-import" })}
        />
      </Row>
      {focus && (
        <Section title={to()}>
          <Row>
            {query.data()?.index?.previous && (
              <Action
                label="上一记录日"
                id="focus-prev"
                run={() => {
                  const day = query.data()?.index?.previous;
                  if (day) move(day);
                }}
              />
            )}
            <Action label="全部日期" id="all-days" run={() => utility({ type: "all-days" })} />
            {query.data()?.index?.next && (
              <Action
                label="下一记录日"
                id="focus-next"
                run={() => {
                  const day = query.data()?.index?.next;
                  if (day) move(day);
                }}
              />
            )}
          </Row>
        </Section>
      )}
      <Row>
        {(["all", "transaction", "meal", "body", "event"] as Kind[]).map((k) => (
          <Action
            label={k === "all" ? "全部" : k === "body" ? "身体" : kindNames[k]}
            id={"kind-" + k}
            selected={
              kind() === k || (k === "body" && (kind() === "weight" || kind() === "garmin"))
            }
            run={() => select(k)}
          />
        ))}
      </Row>
      {["body", "weight", "garmin"].includes(kind()) && (
        <Row>
          {(["body", "weight", "garmin"] as Kind[]).map((k) => (
            <Action
              label={k === "body" ? "全部身体" : kindNames[k as "weight" | "garmin"]}
              id={"body-" + k}
              selected={kind() === k}
              run={() => select(k)}
            />
          ))}
          {kind() === "body" && (
            <Action
              label="仅有体重的日期"
              selected={weightsOnly()}
              run={() => {
                weightsOnly.set(!weightsOnly());
                offset.set(0);
              }}
            />
          )}
        </Row>
      )}
      <Drafts scope={props.scope} active={props.active} run={props.run} />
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
                    label={"近 " + days + " 天"}
                    id={"period-" + days}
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
                  run={() => {
                    const day = from();
                    if (day) move(shiftDay(day, -1));
                  }}
                />
                <Action
                  label="下一时段"
                  id="range-newer"
                  disabled={to() === current()}
                  run={() => {
                    const day = to(),
                      now = current();
                    if (day && now) {
                      const next = shiftDay(day, period());
                      move(next > now ? now : next);
                    }
                  }}
                />
                <Action
                  label="回到今天"
                  id="range-today"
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
            value={search()}
            maxLength={120}
            onChange={(event) => {
              search.set(event.value);
              offset.set(0);
            }}
            style={{
              minHeight: 44,
              padding: 10,
              borderRadius: 12,
              borderWidth: 1,
              borderColor: p().line,
              color: p().ink,
            }}
          />
        </Section>
      )}
      <ResourceState resource={query} />
      {() => {
        const result = query.data();
        if (!result) return null;
        const page = result.page;
        const byDay = new Map<string, NaviExtension.RecordRow[]>();
        for (const row of page.items) {
          const list = byDay.get(row.record.day) ?? [];
          list.push(row);
          byDay.set(row.record.day, list);
        }
        return (
          <>
            <Note>共 {page.total} 条记录</Note>
            {page.total === 0 ? (
              <Note>{focus ? "此日期没有符合筛选的记录。" : "所选区间与筛选条件下没有记录。"}</Note>
            ) : (
              [...byDay].map(([day, rows]) => {
                const detail = result.index?.days.find((d) => d.day === day);
                return (
                  <View style={{ gap: 4 }}>
                    {detail ? (
                      <DateBand day={detail} filtered={kind() !== "all" || !!search().trim()} />
                    ) : (
                      <Text>{day}</Text>
                    )}
                    <View style={{ borderLeftWidth: 0.5, borderColor: p().line, paddingLeft: 12 }}>
                      {rows.map((r) => (
                        <ActionRow
                          id={"record-" + page.items.indexOf(r)}
                          label={r.title || kindNames[r.record.kind]}
                          subtitle={[r.time?.slice(0, 5), kindNames[r.record.kind]]
                            .filter(Boolean)
                            .join(" · ")}
                          value={recordValue(r)}
                          run={() => openRecord(r)}
                        />
                      ))}
                    </View>
                  </View>
                );
              })
            )}
            {page.total > 0 && (
              <Note>
                第 {page.offset + 1}–{page.offset + page.items.length} / 共 {page.total} 条记录
              </Note>
            )}
            <Row>
              {page.offset > 0 && (
                <Action
                  label="上一页记录"
                  id="records-prev"
                  run={() => offset.set(Math.max(0, page.offset - page.limit))}
                />
              )}
              {page.offset + page.items.length < page.total && (
                <Action
                  label="下一页记录"
                  id="records-next"
                  run={() => offset.set(page.offset + page.limit)}
                />
              )}
            </Row>
            {result.index?.garmin && (
              <Section title="Garmin">
                <Note>
                  {result.index.garmin.covered ? "所选日期已同步" : "所选日期尚未完整同步"}
                </Note>
                {result.index.garmin.sync_supported && (
                  <Action
                    label="同步 Garmin"
                    id="sync-garmin"
                    run={() => utility({ type: "sync-garmin", from: result.from, to: result.to })}
                  />
                )}
                <Action
                  label="Garmin 设置"
                  id="garmin-settings"
                  run={() => utility({ type: "garmin-settings" })}
                />
              </Section>
            )}
          </>
        );
      }}
    </View>
  );
}

export function RecordsPage(props: { scope: PageScope; active?: boolean }) {
  const error = signal<string | null>(null);
  const active = () => props.active !== false;
  function run(intent: NaviExtension.Command) {
    error.set(null);
    void command(ID, props.scope, intent).catch((e: unknown) => error.set(String(e)));
  }
  return (
    <View
      testID={"native-records-" + (props.scope.type === "feature" ? props.scope.route : "overview")}
      style={{ gap: 12 }}
    >
      {error() && <Note error>{error()}</Note>}
      {props.scope.type === "feature" && props.scope.route === "record-detail" ? (
        <Detail scope={props.scope} active={active} run={run} />
      ) : props.scope.type === "feature" && props.scope.route === "record-calendar" ? (
        <Calendar scope={props.scope} active={active} run={run} />
      ) : (
        <Timeline scope={props.scope} active={active} run={run} />
      )}
    </View>
  );
}
