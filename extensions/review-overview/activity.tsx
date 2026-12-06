// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../sdk/ui";
import { span } from "./format";

function eventAmount(value: string, unit: string): string {
  return unit === "" ? value : `${value} ${unit}`;
}

export function Events({
  events,
  previous,
}: {
  events: NaviExtension.ReviewEvents;
  previous: NaviExtension.ReviewSpan;
}): JSX.Element {
  const rows = events.items.slice(0, 8).map((item) => ({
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
