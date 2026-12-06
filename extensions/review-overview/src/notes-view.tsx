// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { Period } from "./period";
import { textParts } from "./text-parts";

export const NOTES_PAGE_SIZE = 6;
export const NOTE_DAY = "note-day";

export function NotesPage({
  summary,
  offset,
  day,
}: {
  summary: NaviExtension.ReviewSummary;
  offset: number;
  day: string;
}): JSX.Element {
  const items = [...(summary.notes?.items ?? [])].reverse();
  const page = items.slice(offset, offset + NOTES_PAGE_SIZE);
  const existing = items.some((item) => item.day === day);
  return (
    <stack>
      <Period summary={summary} />
      <card title="写下本期观察">
        <control
          control={{
            key: NOTE_DAY,
            binding: "state",
            label: "笔记日期",
            value: day,
            spec: { type: "date", min: summary.current.from, max: summary.current.to },
          }}
        />
        <button
          label={existing ? "编辑所选日期笔记" : "添加所选日期笔记"}
          action="edit-note"
          payload={{ day }}
        />
      </card>
      <card title="本期笔记">
        <text
          text={
            items.length
              ? `第 ${offset + 1}–${offset + page.length} / 共 ${items.length} 条笔记`
              : "本期还没有笔记。"
          }
        />
        {page.map((item, index) => (
          <stack>
            <text text={item.day} />
            {textParts(item.text).map((part) => (
              <text text={part} />
            ))}
            <button
              label={`编辑 ${item.day} 笔记`}
              action={`edit-note-${index}`}
              payload={{ day: item.day }}
            />
          </stack>
        ))}
        {offset > 0 && (
          <button
            label="上一页笔记"
            action="notes-prev"
            payload={{ offset: Math.max(0, offset - NOTES_PAGE_SIZE) }}
          />
        )}
        {offset + page.length < items.length && (
          <button
            label="下一页笔记"
            action="notes-next"
            payload={{ offset: offset + NOTES_PAGE_SIZE }}
          />
        )}
      </card>
    </stack>
  );
}
