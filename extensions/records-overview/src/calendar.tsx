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
      <section title="日期记录数">
        <row>
          {range.previous !== null && (
            <action-button
              variant="ghost"
              label="上个月"
              action="calendar-prev"
              payload={{ day: range.previous }}
            />
          )}
          <text text={range.from.slice(0, 7)} />
          {range.next !== null && (
            <action-button
              variant="ghost"
              label="下个月"
              action="calendar-next"
              payload={{ day: range.next }}
            />
          )}
          {range.day !== range.today && (
            <action-button variant="ghost" label="今天" action="calendar-today" />
          )}
        </row>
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
        <control
          control={{
            key: "calendar-day",
            binding: "state",
            label: "跳转日期",
            value: range.day,
            spec: { type: "date", min: range.earliest, max: range.today },
          }}
        />
        <action-button
          variant="primary"
          label="查看所选日期"
          action="calendar-focus"
          payload={{ day: range.day }}
        />
      </section>
      {drafts.total > 0 && <DraftPanel page={drafts} />}
      {index.garmin && <GarminPanel status={index.garmin} from={range.from} to={range.to} />}
    </stack>
  );
}
