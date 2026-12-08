import { shiftDay } from "naviwealth-sdk/dates";
import { useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { batch, computed, effect, signal } from "nsh";
import { eventAmount, eventRef, originalValue, sameEvent, sleepMinutes } from "./event-format";
import { chartMinor, short, span } from "./format";
import { ID, openPage, type PageProps } from "./page-types";
import { Period } from "./period";
import { type Feature, periodLabel, type Selection } from "./selection";
import { Figure, Heatmap, Label, Pager, Panel, Resource, Row, Rows, Stack, Trend } from "./ui";

type Detail = NaviExtension.ReviewEventDetail;
type RecordDetail = Extract<Detail["detail"], { type: "records" }>;
type Association = Extract<Detail["detail"], { type: "sleep-association" }>;
const PAGE_SIZE = 8;
function EventSeries(props: {
  row: NaviExtension.ReviewEventKindRow;
  summary: Detail;
  run: PageProps["run"];
}) {
  const item = () => props.row.event;
  const identity = () => eventRef(item());
  const summary = () => props.summary;
  const days = computed(() =>
    item().daily.map((value, index) => ({ day: shiftDay(summary().current.from, index), value })),
  );
  const observed = computed(() => days().filter((day) => day.value !== "0"));
  const chartValues = computed(() => days().map((day) => chartMinor(day.value)));
  const safe = () => chartValues().every((value) => value !== null);
  const monthly = () => summary().selection.period === "month";
  const points = computed(() =>
    days().map((day, index) => ({ day: day.day, value: chartValues()[index] })),
  );
  // No event value is fabricated from a missing observation. A zero count
  // appears in the event series, but only the observed dates can open records.
  const openRecords = (day = "") =>
    openPage(props.run, "event-records", summary().selection, { ...identity(), day });
  return (
    <Panel title={item().name}>
      <Label small muted>
        {[
          item().owner_name,
          props.row.archived ? "已归档 · 可查看历史记录" : props.row.pinned ? "已固定" : "",
          item().unit,
        ]
          .filter(Boolean)
          .join(" · ")}
      </Label>
      <Figure value={eventAmount(item().current, item().unit)} caption="本期" />
      <Label>前期 {eventAmount(item().previous, item().unit)}</Label>
      <If when={!monthly()}>
        <Trend
          label="每日事件计数"
          unit={short(item().unit.trim(), 12) || "次数"}
          points={safe() && days().length >= 2 ? points() : []}
          status={safe() && days().length >= 2 ? null : "所选期间暂无可绘制的事件计数。"}
          selectionKey={JSON.stringify([identity(), summary().selection])}
        />
      </If>
      {safe() && monthly() && (
        <Heatmap
          label="月度事件分布"
          actionPrefix="event-day"
          unit={short(item().unit.trim(), 12) || "次数"}
          points={points().map((point) => ({
            ...point,
            value: point.value === 0 ? null : point.value,
          }))}
          max={Math.max(1, ...chartValues().map((value) => value ?? 0))}
          onDay={openRecords}
        />
      )}
      {!safe() && <Label>计数超出图形精确范围，以下保留实际计数。</Label>}
      {observed().length ? (
        <Stack>
          {observed().map((day) => (
            <Row
              title={day.day}
              value={eventAmount(day.value, item().unit)}
              id={monthly() && safe() ? undefined : `event-day-${day.day}`}
              onPress={monthly() && safe() ? undefined : () => openRecords(day.day)}
            />
          ))}
          {observed().length < days().length && (
            <Label small muted>
              其余日期没有该事件的记录。
            </Label>
          )}
        </Stack>
      ) : (
        <Label>本期没有该事件的记录。</Label>
      )}
      <Row title="查看本期全部记录" id="open-event-records" onPress={() => openRecords()} />
      <Row
        title="与睡眠记录关联"
        id="open-event-association"
        onPress={() => openPage(props.run, "event-association", summary().selection, identity())}
      />
    </Panel>
  );
}

export function EventsPage(props: PageProps) {
  const selection = signal(props.selection),
    offset = signal(0);
  const selected = signal<NaviExtension.ReviewEventRef | null>(null);
  const query = useQuery<Detail>(
    ID,
    () => props.scope,
    () => ({
      type: "review-event-detail",
      selection: selection(),
      detail: { type: "kinds", page: { offset: offset(), limit: PAGE_SIZE } },
    }),
    () => props.active !== false,
    () => "review-event-kinds",
  );
  effect(() => {
    const detail = query.data()?.detail;
    if (
      !query.loading() &&
      detail?.type === "kinds" &&
      detail.page.offset > 0 &&
      detail.page.offset >= detail.page.total
    ) {
      offset.set(Math.max(0, Math.floor((detail.page.total - 1) / PAGE_SIZE) * PAGE_SIZE));
    }
  });
  function change(next: Selection) {
    batch(() => {
      offset.set(0);
      selected.set(null);
      selection.set(next);
    });
  }
  return (
    <Stack>
      <Period
        selection={selection()}
        summary={query.display()}
        pending={query.previous()}
        updating={query.loading()}
        onChange={change}
      />
      <Resource {...query}>
        {(result) => {
          const page = () => {
            const detail = result().detail;
            return detail.type === "kinds"
              ? detail.page
              : { offset: 0, total: 0, limit: PAGE_SIZE, items: [] };
          };
          const chosen = () => {
            const key = selected();
            return key
              ? (page().items.find((row) => sameEvent(row.event, key)) ?? page().items[0])
              : page().items[0];
          };
          return (
            <Stack>
              <Label small muted>
                前期完整区间：{span(result().previous_full)}
              </Label>
              <Panel title="事件类型">
                {page().items.length ? (
                  page().items.map((item, index) => (
                    <Row
                      title={`${item === chosen() ? "已选 · " : "查看 · "}${short(item.event.name, 28)} · ${short(item.event.owner_name, 24)}`}
                      value={eventAmount(item.event.current, item.event.unit)}
                      id={`event-select-${index}`}
                      onPress={() => selected.set(eventRef(item.event))}
                    />
                  ))
                ) : (
                  <Label>所选期间没有可显示的事件类型。</Label>
                )}
                <Pager
                  offset={page().offset}
                  count={page().items.length}
                  limit={page().limit}
                  total={page().total}
                  noun="个类型"
                  id="event-page"
                  onChange={(value) => {
                    if (!query.previous()) {
                      batch(() => {
                        selected.set(null);
                        offset.set(value);
                      });
                    }
                  }}
                />
              </Panel>
              <If when={!!chosen()}>
                <EventSeries
                  row={chosen() as NaviExtension.ReviewEventKindRow}
                  summary={result()}
                  run={props.run}
                />
              </If>
              {props.contributions?.(result().selection)}
            </Stack>
          );
        }}
      </Resource>
    </Stack>
  );
}
function EventRecords(
  props: PageProps & { summary: Detail; detail: RecordDetail; onOffset: (offset: number) => void },
) {
  const summary = () => props.summary;
  const detail = () => props.detail;
  const page = () => detail().page;
  return (
    <Panel title={detail().name}>
      <Label small muted>
        {detail().owner_name}
      </Label>
      <Label>
        {periodLabel(summary().selection)} · {detail().day ?? span(summary().current)}
      </Label>
      {page().items.length ? (
        page().items.map((row, i) => (
          <Row
            title={`${row.day} ${row.time}`}
            subtitle={`${row.owner_name} · ${row.name}`}
            value={originalValue(row.value, detail().value)}
            id={`open-event-record-${i}`}
            onPress={() =>
              props.run({
                type: "open-review-event",
                selection: summary().selection,
                event: detail().event,
                id: row.id,
                day: row.day,
              })
            }
          />
        ))
      ) : (
        <Label>没有该事件的记录。</Label>
      )}
      <Pager
        offset={page().offset}
        count={page().items.length}
        limit={page().limit}
        total={page().total}
        noun="条记录"
        id="records"
        onChange={props.onOffset}
      />
    </Panel>
  );
}
function SleepAssociation(props: { summary: Detail; detail: Association }) {
  const observed = () => props.detail.observation;
  const minutes = (logged: boolean) => {
    const value = observed();
    return value.status === "complete"
      ? sleepMinutes(logged ? value.logged_minutes : value.other_minutes)
      : "—";
  };
  return (
    <Panel title={`${props.detail.name}与睡眠`}>
      <Label small muted>
        {props.detail.owner_name}
      </Label>
      <Label>
        {periodLabel(props.summary.selection)} · {span(props.summary.current)}
      </Label>
      <Label>仅比较本期有睡眠时长记录的日期；未记录该事件不等于事件未发生。</Label>
      <Rows
        items={[
          {
            title: "记录该事件的睡眠观测日",
            sub: `${observed().logged_days} 天`,
            value: minutes(true),
          },
          {
            title: "未记录该事件的睡眠观测日",
            sub: `${observed().other_days} 天`,
            value: minutes(false),
          },
        ]}
      />
      <Label>
        {observed().status === "complete"
          ? "以上为两组平均睡眠时长。仅为观察关联，不能说明事件导致睡眠变化。"
          : "两组各至少需要 2 个有睡眠记录的日期，目前不足以比较。"}
      </Label>
    </Panel>
  );
}
export function EventDetailPage(
  props: PageProps & {
    feature: Extract<Feature, { route: "event-records" | "event-association" }>;
  },
) {
  const offset = signal(0);
  const query = useQuery<Detail>(
    ID,
    () => props.scope,
    () => ({
      type: "review-event-detail",
      selection: props.feature.selection,
      detail:
        props.feature.route === "event-records"
          ? {
              type: "records",
              event: props.feature.event,
              day: props.feature.day,
              page: { offset: offset(), limit: PAGE_SIZE },
            }
          : { type: "sleep-association", event: props.feature.event },
    }),
    () => props.active !== false,
    () => "event-detail",
  );
  effect(() => {
    const detail = query.data()?.detail;
    if (
      !query.loading() &&
      detail?.type === "records" &&
      detail.page.offset > 0 &&
      detail.page.offset >= detail.page.total
    ) {
      offset.set(Math.max(0, Math.floor((detail.page.total - 1) / PAGE_SIZE) * PAGE_SIZE));
    }
  });
  return (
    <Resource {...query}>
      {(value) => {
        const detail = () => value().detail;
        return (
          <Stack>
            <If when={detail().type === "records"}>
              <EventRecords
                {...props}
                summary={value()}
                detail={detail() as RecordDetail}
                onOffset={(next) => {
                  if (!query.previous()) {
                    offset.set(next);
                  }
                }}
              />
            </If>
            <If when={detail().type === "sleep-association"}>
              <SleepAssociation summary={value()} detail={detail() as Association} />
            </If>
          </Stack>
        );
      }}
    </Resource>
  );
}
