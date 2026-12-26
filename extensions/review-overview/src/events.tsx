import { HistoryDisclosure } from "naviwealth-sdk/assets/ui";
import { shiftDay } from "naviwealth-sdk/dates";
import { type InfiniteQueryResource, useInfiniteQuery, useQuery } from "naviwealth-sdk/queries";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, Metric, QueryContent, seriesSelection } from "naviwealth-sdk/ui";
import { computed, signal, View } from "nsh";
import { DayLink } from "./daily";
import { eventAmount, eventRef, originalValue, sameEvent, sleepMinutes } from "./event-format";
import { chartMinor, dated, short, span } from "./format";
import { tr } from "./i18n";
import { ID, openPage, type PageProps } from "./page-types";
import { Period } from "./period";
import { type Feature, periodLabel } from "./selection";
import {
  ActionGroup,
  ContextHeader,
  colors,
  Footnote,
  Heatmap,
  Label,
  PageStack,
  Panel,
  Rows,
  SelectRow,
  Stack,
  Trend,
} from "./ui";

type Detail = NaviExtension.ReviewEventDetail;
type RecordDetail = Extract<Detail["detail"], { type: "records" }>;
type Association = Extract<Detail["detail"], { type: "sleep-association" }>;
const PAGE_SIZE = 8;
function EventSeries(props: {
  row: NaviExtension.ReviewEventKindRow;
  summary: Detail;
  page: PageProps;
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
  const inspected = seriesSelection(() => JSON.stringify([identity(), summary().current]), "");
  const current = computed(
    () => observed().find((day) => day.day === inspected()) ?? observed().at(-1),
  );
  function openRecords(day = "") {
    if (day) {
      inspected.set(day);
      props.page.calendar.inspected.set(day);
    }
    openPage(props.run, "event-records", summary().selection, { ...identity(), day });
  }
  return (
    <Panel title={item().name}>
      <Footnote>
        {[
          item().owner_name,
          props.row.archived ? tr("已归档 · 可查看历史记录") : props.row.pinned ? tr("已固定") : "",
        ]
          .filter(Boolean)
          .join(" · ")}
      </Footnote>
      <Metric
        scale="lead"
        value={eventAmount(item().current, item().unit)}
        caption={tr("记录 %{n} 天 · 前期 %{v}", {
          n: observed().length,
          v: eventAmount(item().previous, item().unit),
        })}
      />
      <If when={!monthly() && days().length > 1 && observed().length > 0 && safe()}>
        <Trend
          label={tr("每日事件计数")}
          unit={short(item().unit.trim(), 12) || tr("次数")}
          points={points()}
          selectionKey={JSON.stringify([identity(), summary().selection])}
        />
      </If>
      {safe() && monthly() && observed().length > 0 && (
        <Stack gap={4}>
          <If when={current()}>
            {(day) => (
              <DayLink
                id="event-selected"
                point={{ day: day().day, amount: eventAmount(day().value, item().unit) }}
                onDay={openRecords}
              />
            )}
          </If>
          <Heatmap
            label={tr("月度事件分布")}
            selected={current()?.day}
            actionPrefix="event-day"
            unit={short(item().unit.trim(), 12) || tr("次数")}
            points={points().map((point) => ({
              ...point,
              value: point.value === 0 ? null : point.value,
            }))}
            max={Math.max(1, ...chartValues().map((value) => value ?? 0))}
            onDay={openRecords}
          />
        </Stack>
      )}
      {!safe() && <Footnote>{tr("计数超出图形精确范围，以下保留实际计数。")}</Footnote>}
      {observed().length ? (
        (!monthly() || !safe()) && (
          <Stack gap={6}>
            <Rows
              items={observed().map((day) => ({
                title: dated(day.day),
                value: eventAmount(day.value, item().unit),
                id: `event-day-${day.day}`,
                onPress: () => openRecords(day.day),
              }))}
            />
            {observed().length < days().length && (
              <Footnote>{tr("其余日期没有该事件的记录。")}</Footnote>
            )}
          </Stack>
        )
      ) : (
        <Label muted>{tr("本期没有该事件的记录。")}</Label>
      )}
      <ActionGroup
        items={[
          {
            title: tr("查看本期全部记录"),
            id: "open-event-records",
            onPress: () => openRecords(),
          },
        ]}
      />
      <SleepAssociation page={props.page} selection={summary().selection} event={identity()} />
    </Panel>
  );
}

export function EventsPage(props: PageProps) {
  const { selection } = props.calendar;
  const selected = signal<NaviExtension.ReviewEventRef | null>(null);
  const query = useInfiniteQuery<Detail, NaviExtension.ReviewEventKindRow>(
    ID,
    () => props.scope,
    (page) => ({
      type: "review-event-detail",
      selection: selection(),
      detail: { type: "kinds", page },
    }),
    () => props.active !== false,
    PAGE_SIZE,
    (value) => (value.detail.type === "kinds" ? value.detail.page : null),
    () => "event-kinds",
  );
  const rows = query.items;
  return (
    <PageStack>
      <Period calendar={props.calendar} query={query} comparison="full" />
      <QueryContent
        query={query}
        render={(result) => {
          const chosen = () => {
            const key = selected();
            return key ? (rows().find((row) => sameEvent(row.event, key)) ?? rows()[0]) : rows()[0];
          };
          return (
            <PageStack>
              <Panel first title={tr("事件类型")}>
                {rows().length ? (
                  <Stack gap={8}>
                    <ContinuousList
                      items={rows()}
                      keyExtractor={(row) => JSON.stringify([row.event.owner, row.event.kind])}
                      resource={query}
                      autoLoad={false}
                      testID="event-kind-list"
                      estimatedItemSize={64}
                      moreLabel={tr("查看更多事件类型")}
                    >
                      {(item, index) => (
                        <View
                          style={{
                            borderTopWidth: index() === 0 ? 0 : 0.5,
                            borderColor: colors().line,
                          }}
                        >
                          <SelectRow
                            title={short(item().event.name, 28)}
                            subtitle={short(item().event.owner_name, 24)}
                            value={eventAmount(item().event.current, item().event.unit)}
                            selected={item() === chosen()}
                            id={`event-select-${index()}`}
                            onPress={() => selected.set(eventRef(item().event))}
                          />
                        </View>
                      )}
                    </ContinuousList>
                  </Stack>
                ) : (
                  <Label muted>{tr("所选期间没有可显示的事件类型。")}</Label>
                )}
              </Panel>
              <If when={!!chosen()}>
                <EventSeries
                  row={chosen() as NaviExtension.ReviewEventKindRow}
                  summary={result()}
                  page={props}
                  run={props.run}
                />
              </If>
            </PageStack>
          );
        }}
      />
    </PageStack>
  );
}
function EventRecords(
  props: PageProps & {
    summary: Detail;
    detail: RecordDetail;
    query: InfiniteQueryResource<Detail, NaviExtension.ReviewEventRecord>;
  },
) {
  const summary = () => props.summary;
  const detail = () => props.detail;
  const rows = props.query.items;
  return (
    <PageStack>
      <ContextHeader
        title={detail().name}
        meta={`${detail().owner_name} · ${detail().day ? dated(detail().day ?? undefined) : `${periodLabel(summary().selection)} · ${span(summary().current)}`}`}
      />
      {rows().length ? (
        <Stack gap={8}>
          <Footnote>{tr("共 %{total} 条记录", { total: detail().page.total })}</Footnote>
          <ContinuousList
            items={rows()}
            keyExtractor={(row) => row.id}
            resource={props.query}
            testID="event-record-list"
            estimatedItemSize={62}
          >
            {(row, index) => (
              <Rows
                topHairline
                items={[
                  {
                    title: detail().day
                      ? row().time.slice(0, 5)
                      : `${dated(row().day)} · ${row().time}`,
                    sub:
                      row().owner_name !== detail().owner_name || row().name !== detail().name
                        ? `${row().owner_name} · ${row().name}`
                        : undefined,
                    value: originalValue(row().value, detail().value),
                    id: `open-event-record-${index()}`,
                    onPress: () =>
                      props.run({
                        type: "open-review-event",
                        selection: summary().selection,
                        event: detail().event,
                        id: row().id,
                        day: row().day,
                      }),
                  },
                ]}
              />
            )}
          </ContinuousList>
        </Stack>
      ) : (
        <Label muted>{tr("没有该事件的记录。")}</Label>
      )}
    </PageStack>
  );
}
/** Average sleep on days with and without the event, read when opened. */
function SleepAssociation(props: {
  page: PageProps;
  selection: PageProps["selection"];
  event: NaviExtension.ReviewEventRef;
}) {
  const open = signal(false);
  const query = useQuery<Detail>(
    ID,
    () => props.page.scope,
    () => ({
      type: "review-event-detail",
      selection: props.selection,
      detail: { type: "sleep-association", event: props.event },
    }),
    () => props.page.active !== false && open(),
  );
  return (
    <HistoryDisclosure
      id="open-event-association"
      title={tr("与睡眠记录关联")}
      expanded={open()}
      toggle={() => open.set(!open())}
    >
      <QueryContent
        query={query}
        render={(value) => {
          const observed = () => (value().detail as Association).observation;
          const minutes = (logged: boolean) => {
            const row = observed();
            return row.status === "complete"
              ? sleepMinutes(logged ? row.logged_minutes : row.other_minutes)
              : "—";
          };
          return (
            <Stack gap={8} testID="event-association">
              <Rows
                items={[
                  {
                    title: tr("记录该事件的睡眠观测日"),
                    sub: tr("%{logged_days} 天", { logged_days: observed().logged_days }),
                    value: minutes(true),
                  },
                  {
                    title: tr("未记录该事件的睡眠观测日"),
                    sub: tr("%{other_days} 天", { other_days: observed().other_days }),
                    value: minutes(false),
                  },
                ]}
              />
              <Footnote>
                {observed().status === "complete"
                  ? tr("以上为两组平均睡眠时长。仅为观察关联，不能说明事件导致睡眠变化。")
                  : tr("两组各至少需要 2 个有睡眠记录的日期，目前不足以比较。")}
              </Footnote>
            </Stack>
          );
        }}
      />
    </HistoryDisclosure>
  );
}
export function EventDetailPage(
  props: PageProps & { feature: Extract<Feature, { route: "event-records" }> },
) {
  const query = useInfiniteQuery<Detail, NaviExtension.ReviewEventRecord>(
    ID,
    () => props.scope,
    (page) => ({
      type: "review-event-detail",
      selection: props.feature.selection,
      detail: {
        type: "records",
        event: props.feature.event,
        day: props.feature.day,
        page,
      },
    }),
    () => props.active !== false,
    PAGE_SIZE,
    (value) => (value.detail.type === "records" ? value.detail.page : null),
  );
  return (
    <QueryContent
      query={query}
      render={(value) => (
        <EventRecords
          {...props}
          summary={value()}
          detail={value().detail as RecordDetail}
          query={query}
        />
      )}
    />
  );
}
