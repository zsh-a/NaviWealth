// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { type DraftPage, DraftPanel } from "./drafts";
import type { CalendarRange } from "./filters";
import { GarminPanel } from "./garmin";

export function CalendarPage({
  range,
  index,
  drafts,
}: {
  range: CalendarRange;
  index: NaviExtension.RecordIndex;
  drafts: DraftPage;
}): JSX.Element {
  const values = index.days.map((day) => day.records);
  return (
    <stack>
      <card title="日期记录数">
        <text text={`${range.from} — ${range.to}`} />
        <calendar-heatmap
          label="记录日历"
          unit="条记录"
          start={range.from}
          values={values}
          max={Math.max(1, ...values)}
          day_actions={index.days.map(({ day }) => ({
            day,
            action: `day-${day}`,
            payload: { day },
          }))}
        />
        <text text="显示所有正式记录；也可以查看没有记录的日期。" />
        {range.previous !== null && (
          <button label="上个月" action="calendar-prev" payload={{ day: range.previous }} />
        )}
        {range.next !== null && (
          <button label="下个月" action="calendar-next" payload={{ day: range.next }} />
        )}
        {range.day !== range.today && <button label="今天" action="calendar-today" />}
        <control
          control={{
            key: "calendar-day",
            binding: "state",
            label: "跳转日期",
            value: range.day,
            spec: { type: "date", min: range.earliest, max: range.today },
          }}
        />
        <button label="查看所选日期" action="calendar-focus" payload={{ day: range.day }} />
      </card>
      <DraftPanel page={drafts} />
      {index.garmin && <GarminPanel status={index.garmin} from={range.from} to={range.to} />}
    </stack>
  );
}
