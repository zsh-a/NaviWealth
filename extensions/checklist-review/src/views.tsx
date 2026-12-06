import { shiftDay } from "../../sdk/dates";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";

const DATE_MIN = "1900-01-01";
const DATE_MAX = "2100-12-31";

export function Progress({
  day,
  today,
  pending,
  done,
}: {
  day: string;
  today: string;
  pending: number;
  done: number;
}): JSX.Element {
  const total = pending + done;
  return (
    <stack>
      <card title="清单进度">
        <text text={day} />
        <control
          control={{
            key: "day",
            binding: "state",
            label: "查看日期",
            value: day,
            spec: { type: "date", min: DATE_MIN, max: DATE_MAX },
          }}
        />
        {day > DATE_MIN && (
          <button label="前一天" action="day-prev" payload={{ day: shiftDay(day, -1) }} />
        )}
        {day < DATE_MAX && (
          <button label="后一天" action="day-next" payload={{ day: shiftDay(day, 1) }} />
        )}
        {day !== today && <button label="回到今天" action="day-today" />}
        <metric value={`${done} / ${total}`} caption="已完成 / 全部事项" />
        {total > 0 ? (
          <progress label="完成进度" value={done} max={total} />
        ) : (
          <text text="当日没有事项。" />
        )}
        <list
          items={[
            { title: "待完成", value: `${pending} 项` },
            { title: "已完成", value: `${done} 项` },
            { title: "全部事项", value: `${total} 项` },
          ]}
        />
        <text text="数量来自每日清单的只读服务，不读取事项名称或其他私有字段。" />
      </card>
    </stack>
  );
}
