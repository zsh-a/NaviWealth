import { shiftDay } from "../../sdk/dates";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { eventAmount, eventRef, originalValue, sameEvent, sleepMinutes } from "./event-format";
import { chartMinor, short, span } from "./format";
import { Period } from "./period";
import { periodLabel } from "./selection";

type Detail = NaviExtension.ReviewEventDetail;
type KindRows = Extract<Detail["detail"], { type: "kinds" }>;
type RecordRows = Extract<Detail["detail"], { type: "records" }>;
type Association = Extract<Detail["detail"], { type: "sleep-association" }>;

function pageCount(page: NaviExtension.Page<unknown>, noun: string): string {
  return page.total === 0
    ? `共 0 ${noun}`
    : `第 ${page.offset + 1}–${page.offset + page.items.length} / 共 ${page.total} ${noun}`;
}

function EventSeries({
  row,
  summary,
}: {
  row: NaviExtension.ReviewEventKindRow;
  summary: Detail;
}): JSX.Element {
  const item = row.event;
  const identity = eventRef(item);
  const days = item.daily.map((value, index) => ({
    day: shiftDay(summary.current.from, index),
    value,
  }));
  const chartValues = days.map((day) => chartMinor(day.value));
  const safe = chartValues.every((value) => value !== null);
  const observed = days.filter((day) => day.value !== "0");
  const monthly = summary.selection.period === "month";
  const dayActions = observed.map((day) => ({
    day: day.day,
    action: `event-day-${day.day}`,
    payload: { ...identity, day: day.day },
  }));
  return (
    <card title={item.name}>
      <text text={item.owner_name} />
      {row.archived && <text text="已归档 · 可查看历史记录" />}
      {row.pinned && !row.archived && <text text="已固定" />}
      {item.unit !== "" && <text text={item.unit} />}
      <metric value={eventAmount(item.current, item.unit)} caption="本期" />
      <text text={`前期 ${eventAmount(item.previous, item.unit)}`} />
      {safe && !monthly && days.length >= 2 && (
        <sparkline
          label="每日事件计数"
          unit={short(item.unit.trim(), 12) || "次数"}
          points={days.map((day, index) => ({ day: day.day, value: chartValues[index] }))}
        />
      )}
      {safe && monthly && (
        <calendar-heatmap
          label="月度事件分布"
          unit={short(item.unit.trim(), 12) || "次数"}
          start={summary.current.from}
          values={chartValues}
          max={Math.max(1, ...chartValues.map((value) => value ?? 0))}
          day_actions={dayActions}
        />
      )}
      {!safe && <text text="计数超出图形精确范围，以下保留实际计数。" />}
      {observed.length > 0 ? (
        <stack>
          <list
            items={observed
              .slice(0, 16)
              .map((day) => ({ title: day.day, value: eventAmount(day.value, item.unit) }))}
          />
          {observed.length > 16 && (
            <list
              items={observed
                .slice(16)
                .map((day) => ({ title: day.day, value: eventAmount(day.value, item.unit) }))}
            />
          )}
          {observed.length < days.length && <text text="其余日期没有该事件的记录。" />}
        </stack>
      ) : (
        <text text="本期没有该事件的记录。" />
      )}
      {(!monthly || !safe) &&
        [dayActions.slice(0, 16), dayActions.slice(16)]
          .filter((group) => group.length > 0)
          .map((group) => (
            <stack>
              {group.map((action) => (
                <button
                  label={`查看 ${action.day} 的记录`}
                  action={action.action}
                  payload={action.payload}
                />
              ))}
            </stack>
          ))}
      <button label="查看本期全部记录" action="open-event-records" payload={identity} />
      <button label="与睡眠记录关联" action="open-event-association" payload={identity} />
    </card>
  );
}

export function EventKindsPage({
  summary,
  value,
  state,
}: {
  summary: Detail;
  value: KindRows;
  state: Readonly<NaviExtension.State>;
}): JSX.Element {
  const { page } = value;
  const chosen = {
    owner: typeof state["event-owner"] === "string" ? state["event-owner"] : "",
    kind: typeof state["event-kind"] === "string" ? state["event-kind"] : "",
  };
  const selected = page.items.find((item) => sameEvent(item.event, chosen)) ?? page.items[0];
  return (
    <stack>
      <Period summary={summary} />
      <text text={`前期完整区间：${span(summary.previous_full)}`} />
      <card title="事件类型">
        <text text={pageCount(page, "个类型")} />
        {page.items.length > 0 ? (
          <list
            items={page.items.map(({ event: item }) => ({
              title: item.name,
              value: eventAmount(item.current, item.unit),
              sub: item.owner_name,
            }))}
          />
        ) : (
          <text text="所选期间没有可显示的事件类型。" />
        )}
        {page.items.map((item, index) => (
          <button
            label={`${item === selected ? "已选 · " : "查看 · "}${short(item.event.name, 28)} · ${short(item.event.owner_name, 24)}`}
            action={`event-select-${index}`}
            payload={eventRef(item.event)}
          />
        ))}
        {page.offset > 0 && (
          <button
            label="上一页事件"
            action="event-page-prev"
            payload={{ offset: Math.max(0, page.offset - page.limit) }}
          />
        )}
        {page.offset + page.items.length < page.total && (
          <button
            label="下一页事件"
            action="event-page-next"
            payload={{ offset: page.offset + page.limit }}
          />
        )}
      </card>
      {selected && <EventSeries row={selected} summary={summary} />}
      <review-contributions selection={summary.selection} />
    </stack>
  );
}

export function EventRecordsPage({
  summary,
  value,
}: {
  summary: Detail;
  value: RecordRows;
}): JSX.Element {
  const { page } = value;
  return (
    <stack>
      <card title={value.name}>
        <text text={value.owner_name} />
        <text text={`${periodLabel(summary.selection)} · ${value.day ?? span(summary.current)}`} />
        <text text={pageCount(page, "条记录")} />
        {page.items.length > 0 ? (
          <list
            items={page.items.map((row) => ({
              title: `${row.day} ${row.time}`,
              sub: `${row.owner_name} · ${row.name}`,
              value: originalValue(row.value, value.value),
            }))}
          />
        ) : (
          <text text="没有该事件的记录。" />
        )}
        {page.items.map((row, index) => (
          <button
            label={`查看 ${row.day} ${row.time}`}
            action={`open-event-record-${index}`}
            payload={{ id: row.id, day: row.day }}
          />
        ))}
        {page.offset > 0 && (
          <button
            label="上一页记录"
            action="records-prev"
            payload={{ offset: Math.max(0, page.offset - page.limit) }}
          />
        )}
        {page.offset + page.items.length < page.total && (
          <button
            label="下一页记录"
            action="records-next"
            payload={{ offset: page.offset + page.limit }}
          />
        )}
      </card>
    </stack>
  );
}

export function AssociationPage({
  summary,
  value,
}: {
  summary: Detail;
  value: Association;
}): JSX.Element {
  const observed = value.observation;
  return (
    <stack>
      <card title={`${value.name}与睡眠`}>
        <text text={value.owner_name} />
        <text text={`${periodLabel(summary.selection)} · ${span(summary.current)}`} />
        <text text="仅比较本期有睡眠时长记录的日期；未记录该事件不等于事件未发生。" />
        <list
          items={[
            {
              title: "记录该事件的睡眠观测日",
              sub: `${observed.logged_days} 天`,
              value: observed.status === "complete" ? sleepMinutes(observed.logged_minutes) : "—",
            },
            {
              title: "未记录该事件的睡眠观测日",
              sub: `${observed.other_days} 天`,
              value: observed.status === "complete" ? sleepMinutes(observed.other_minutes) : "—",
            },
          ]}
        />
        {observed.status === "complete" ? (
          <text text="以上为两组平均睡眠时长。仅为观察关联，不能说明事件导致睡眠变化。" />
        ) : (
          <text text="两组各至少需要 2 个有睡眠记录的日期，目前不足以比较。" />
        )}
      </card>
    </stack>
  );
}
