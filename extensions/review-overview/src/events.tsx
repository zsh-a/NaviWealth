import { shiftDay } from "naviwealth-sdk/dates";
import { type InfiniteQueryResource, useInfiniteQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { ContinuousList, InfiniteContent, Metric } from "naviwealth-sdk/ui";
import { batch, computed, signal, View } from "nsh";
import { eventAmount, eventRef, originalValue, sameEvent, sleepMinutes } from "./event-format";
import { chartMinor, dated, short, span } from "./format";
import { tr } from "./i18n";
import { ID, openPage, type PageProps } from "./page-types";
import { Period } from "./period";
import { type Feature, periodLabel, type Selection } from "./selection";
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
      <Footnote>
        {[
          item().owner_name,
          props.row.archived ? tr("已归档 · 可查看历史记录") : props.row.pinned ? tr("已固定") : "",
          item().unit,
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
      <If when={!monthly()}>
        <Trend
          label={tr("每日事件计数")}
          unit={short(item().unit.trim(), 12) || tr("次数")}
          points={safe() && days().length >= 2 ? points() : []}
          status={safe() && days().length >= 2 ? null : tr("所选期间暂无可绘制的事件计数。")}
          selectionKey={JSON.stringify([identity(), summary().selection])}
        />
      </If>
      {safe() && monthly() && (
        <Heatmap
          label={tr("月度事件分布")}
          actionPrefix="event-day"
          unit={short(item().unit.trim(), 12) || tr("次数")}
          points={points().map((point) => ({
            ...point,
            value: point.value === 0 ? null : point.value,
          }))}
          max={Math.max(1, ...chartValues().map((value) => value ?? 0))}
          onDay={openRecords}
        />
      )}
      {!safe() && <Footnote>{tr("计数超出图形精确范围，以下保留实际计数。")}</Footnote>}
      {observed().length ? (
        <Stack gap={6}>
          <Rows
            items={observed().map((day) => ({
              title: dated(day.day),
              value: eventAmount(day.value, item().unit),
              id: monthly() && safe() ? undefined : `event-day-${day.day}`,
              onPress: monthly() && safe() ? undefined : () => openRecords(day.day),
            }))}
          />
          {observed().length < days().length && (
            <Footnote>{tr("其余日期没有该事件的记录。")}</Footnote>
          )}
        </Stack>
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
          {
            title: tr("与睡眠记录关联"),
            id: "open-event-association",
            onPress: () =>
              openPage(props.run, "event-association", summary().selection, identity()),
          },
        ]}
      />
    </Panel>
  );
}

export function EventsPage(props: PageProps) {
  const selection = signal(props.selection);
  const selected = signal<NaviExtension.ReviewEventRef | null>(null);
  const query = useInfiniteQuery<Detail>(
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
  );
  const rows = computed(() =>
    query
      .pages()
      .flatMap((value) => (value.detail.type === "kinds" ? value.detail.page.items : [])),
  );
  function change(next: Selection) {
    batch(() => {
      selected.set(null);
      selection.set(next);
    });
  }
  const compare = () => {
    const result = query.first();
    return result ? tr("前期完整区间：%{v}", { v: span(result.previous_full) }) : undefined;
  };
  return (
    <PageStack>
      <Period
        selection={selection()}
        summary={query.first()}
        compare={compare()}
        pending={false}
        updating={query.loading() && !query.first()}
        onChange={change}
      />
      <InfiniteContent
        query={query}
        render={(result) => {
          const chosen = () => {
            const key = selected();
            return key ? (rows().find((row) => sameEvent(row.event, key)) ?? rows()[0]) : rows()[0];
          };
          return (
            <PageStack>
              <Panel focus title={tr("事件类型")}>
                {rows().length ? (
                  <Stack gap={8}>
                    <Footnote>{tr("共 %{v} 个类型", { v: query.total() })}</Footnote>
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
    query: InfiniteQueryResource<Detail>;
  },
) {
  const summary = () => props.summary;
  const detail = () => props.detail;
  const rows = computed(() =>
    props.query
      .pages()
      .flatMap((value) => (value.detail.type === "records" ? value.detail.page.items : [])),
  );
  return (
    <PageStack>
      <ContextHeader
        title={detail().name}
        meta={`${detail().owner_name} · ${periodLabel(summary().selection)} · ${detail().day ? dated(detail().day ?? undefined) : span(summary().current)}`}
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
                    title: `${dated(row().day)} · ${row().time}`,
                    sub: `${row().owner_name} · ${row().name}`,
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
function SleepAssociation(props: { summary: Detail; detail: Association }) {
  const observed = () => props.detail.observation;
  const minutes = (logged: boolean) => {
    const value = observed();
    return value.status === "complete"
      ? sleepMinutes(logged ? value.logged_minutes : value.other_minutes)
      : "—";
  };
  return (
    <PageStack>
      <ContextHeader
        title={tr("%{name}与睡眠", { name: props.detail.name })}
        meta={`${props.detail.owner_name} · ${periodLabel(props.summary.selection)} · ${span(props.summary.current)}`}
        note={tr("仅比较本期有睡眠时长记录的日期；未记录该事件不等于事件未发生。")}
      />
      <Stack gap={8}>
        <Rows
          topHairline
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
    </PageStack>
  );
}
export function EventDetailPage(
  props: PageProps & {
    feature: Extract<Feature, { route: "event-records" | "event-association" }>;
  },
) {
  const query = useInfiniteQuery<Detail>(
    ID,
    () => props.scope,
    (page) => ({
      type: "review-event-detail",
      selection: props.feature.selection,
      detail:
        props.feature.route === "event-records"
          ? {
              type: "records",
              event: props.feature.event,
              day: props.feature.day,
              page,
            }
          : { type: "sleep-association", event: props.feature.event },
    }),
    () => props.active !== false,
    PAGE_SIZE,
    (value) => (value.detail.type === "records" ? value.detail.page : null),
  );
  return (
    <InfiniteContent
      query={query}
      render={(value) => {
        const detail = () => value().detail;
        return (
          <Stack>
            <If when={detail().type === "records"}>
              <EventRecords
                {...props}
                summary={value()}
                detail={detail() as RecordDetail}
                query={query}
              />
            </If>
            <If when={detail().type === "sleep-association"}>
              <SleepAssociation summary={value()} detail={detail() as Association} />
            </If>
          </Stack>
        );
      }}
    />
  );
}
