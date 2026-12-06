import { shiftDay } from "../sdk/dates";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../sdk/ui";
import { chartMinor, short, span } from "./format";

function eventAmount(value: string, unit: string): string {
  return unit === "" ? value : `${value} ${short(unit, Math.max(1, 150 - [...value].length))}`;
}

export function Events({
  events,
  previous,
}: {
  events: NaviExtension.ReviewEvents;
  previous: NaviExtension.ReviewSpan;
}): JSX.Element {
  const rows = events.items.slice(0, 3).map((item) => ({
    title: item.name,
    value: eventAmount(item.current, item.unit),
    sub: `前期 ${eventAmount(item.previous, item.unit)}`,
  }));
  return (
    <card title="事件">
      {rows.length > 0 ? (
        <stack>
          <text text={`前期完整区间：${span(previous)}`} />
          <list items={rows} />
          {events.total > rows.length && (
            <text text={`已列 ${rows.length} / ${events.total} 个事件类型，完整记录见事件详情。`} />
          )}
        </stack>
      ) : (
        <text text="所选期间没有可显示的事件类型。" />
      )}
      <button label="查看事件详情" action="open-events" />
    </card>
  );
}

const EVENT_PAGE_SIZE = 8;

function EventSeries({
  item,
  summary,
}: {
  item: NaviExtension.ReviewEvent;
  summary: NaviExtension.ReviewSummary;
}): JSX.Element {
  const days = item.daily.map((value, index) => ({
    day: shiftDay(summary.current.from, index),
    value,
  }));
  const chartValues = days.map((day) => chartMinor(day.value));
  const safe = chartValues.every((value) => value !== null);
  const rows = days
    .filter((day) => day.value !== "0")
    .map((day) => ({ title: day.day, value: eventAmount(day.value, item.unit) }));
  return (
    <card title={item.name}>
      <text text={item.owner_name} />
      {item.unit !== "" && <text text={item.unit} />}
      <metric value={eventAmount(item.current, item.unit)} caption="本期" />
      <text text={`前期 ${eventAmount(item.previous, item.unit)}`} />
      {safe && days.length >= 2 && summary.selection.period === "week" && (
        <sparkline
          label="每日事件计数"
          unit={short(item.unit.trim(), 12) || "次数"}
          points={days.map((day, index) => ({ day: day.day, value: chartValues[index] }))}
        />
      )}
      {safe && summary.selection.period === "month" && (
        <calendar-heatmap
          label="月度事件分布"
          unit={short(item.unit.trim(), 12) || "次数"}
          start={summary.current.from}
          values={chartValues}
          max={Math.max(1, ...chartValues.map((v) => v ?? 0))}
        />
      )}
      {!safe && <text text="计数超出图形精确范围，以下保留实际计数。" />}
      {rows.length > 0 ? (
        <stack>
          <list items={rows.slice(0, 16)} />
          {rows.length > 16 && <list items={rows.slice(16)} />}
          {rows.length < days.length && <text text="其余日期计数为 0。" />}
        </stack>
      ) : (
        <text text="本期各日计数均为 0。" />
      )}
    </card>
  );
}

export function EventsDetail({
  summary,
  state,
}: {
  summary: NaviExtension.ReviewSummary;
  state: Readonly<NaviExtension.State>;
}): JSX.Element {
  const events = summary.events;
  if (!events) {
    return <text text="当前没有获得事件汇总。" />;
  }
  const pages = Math.max(1, Math.ceil(events.items.length / EVENT_PAGE_SIZE));
  const stored = state["event-page"];
  const page =
    typeof stored === "number" && Number.isInteger(stored) && stored >= 0
      ? Math.min(stored, pages - 1)
      : 0;
  const items = events.items.slice(page * EVENT_PAGE_SIZE, (page + 1) * EVENT_PAGE_SIZE);
  const selected =
    items.find(
      (item) => item.owner === state["event-owner"] && item.kind === state["event-kind"],
    ) ?? items[0];
  return (
    <stack>
      <text text={`前期完整区间：${span(summary.previous_full)}`} />
      <card title="事件类型">
        <text
          text={`${events.total} 个类型${events.total > events.items.length ? ` · 当前汇总提供 ${events.items.length} 个` : ""}`}
        />
        {items.length > 0 ? (
          <list
            items={items.map((item) => ({
              title: item.name,
              value: eventAmount(item.current, item.unit),
              sub: short(item.owner_name, 140),
            }))}
          />
        ) : (
          <text text="所选期间没有可显示的事件类型。" />
        )}
        {items.map((item, i) => (
          <button
            label={`${item === selected ? "已选 · " : "查看 · "}${short(item.name, 52)}`}
            action={`event-select-${i}`}
            payload={{ owner: item.owner, kind: item.kind }}
          />
        ))}
        {page > 0 && (
          <button label="上一页事件" action="event-page-prev" payload={{ page: page - 1 }} />
        )}
        {page + 1 < pages && (
          <button label="下一页事件" action="event-page-next" payload={{ page: page + 1 }} />
        )}
        {pages > 1 && <text text={`第 ${page + 1} / ${pages} 页`} />}
      </card>
      {selected && <EventSeries item={selected} summary={summary} />}
      <button label="打开原生事件与扩展 · 详细记录及关联" action="open-native" />
    </stack>
  );
}

export function Notes({ notes }: { notes: NaviExtension.ReviewNotes }): JSX.Element {
  const recent = [...notes.items].reverse().slice(0, 3);
  return (
    <card title="复盘笔记">
      {recent.length > 0 ? (
        <text
          text={`本期 ${notes.items.length} 条${notes.items.length > 3 ? " · 最近 3 条" : ""}`}
        />
      ) : (
        <text text="本期还没有复盘笔记。" />
      )}
      {recent.map((item) => {
        const chars = [...item.text];
        return (
          <stack>
            <text text={item.day} />
            <text text={chars.slice(0, 140).join("")} />
            {chars.length > 140 && <text text="显示前 140 字符，完整原文见笔记。" />}
          </stack>
        );
      })}
      <button label="查看与编辑笔记" action="open-notes" />
    </card>
  );
}
