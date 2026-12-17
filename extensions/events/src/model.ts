import { shiftDay } from "naviwealth-sdk/dates";
import { civilDate } from "naviwealth-sdk/format";
import type { useOwnEvents } from "naviwealth-sdk/services";
import type { NaviExtension } from "naviwealth-sdk/types";
import { tr } from "./i18n";

export type Snapshot = NonNullable<ReturnType<ReturnType<typeof useOwnEvents>["data"]>>;
export type Tracker = Snapshot["kinds"][number];
export type Entry = Snapshot["events"][number];

export function templates(): NaviExtension.RecordKind[] {
  return [
    { id: "water", name: tr("喝水"), value: { type: "quantity", unit: "ml", step: 250 } },
    { id: "reading", name: tr("阅读"), value: { type: "duration", step_minutes: 15 } },
    { id: "training", name: tr("运动"), value: { type: "duration", step_minutes: 30 } },
    { id: "mood", name: tr("心情"), value: { type: "scale" } },
    { id: "overtime", name: tr("加班"), value: { type: "duration", step_minutes: 60 } },
    { id: "linen", name: tr("换床单"), value: { type: "occurrence" } },
  ];
}

export function unit(spec: NaviExtension.ValueSpec) {
  if (spec.type === "quantity") {
    return spec.unit;
  }
  if (spec.type === "duration") {
    return tr("分钟");
  }
  return tr("次");
}
export function shortcut(spec: NaviExtension.ValueSpec) {
  switch (spec.type) {
    case "quantity":
      return `+${spec.step} ${spec.unit}`;
    case "duration":
      return `+${spec.step_minutes} ${unit(spec)}`;
    case "scale":
      return tr("程度 1–5");
    default:
      return tr("记一次");
  }
}

const histories = new WeakMap<Snapshot["events"], Map<string, Entry[]>>();
export function entries(data: Snapshot, id: string) {
  const events = data.events;
  let grouped = histories.get(events);
  if (!grouped) {
    grouped = new Map();
    for (const row of events) {
      const rows = grouped.get(row.kind_id);
      if (rows) {
        rows.push(row);
      } else {
        grouped.set(row.kind_id, [row]);
      }
    }
    histories.set(events, grouped);
  }
  return grouped.get(id) ?? [];
}

export function label(row: Entry, spec: NaviExtension.ValueSpec) {
  const v = row.value;
  if (v.type === "scale") {
    return `${v.value}/5`;
  }
  if (v.type === "occurrence") {
    return tr("已记录");
  }
  return `${v.value} ${unit(spec)}`;
}

export function date(day: string, today: string) {
  if (day === today) {
    return tr("今天");
  }
  if (day === shiftDay(today, -1)) {
    return tr("昨天");
  }
  return civilDate(day);
}

export function summary(rows: Entry[], spec: NaviExtension.ValueSpec, today: string, span: number) {
  const first = shiftDay(today, 1 - span);
  const selected = rows.filter((row) => row.day >= first);
  const daily = new Map<string, number>();
  const levels = [0, 0, 0, 0, 0];
  for (const row of selected) {
    const v = row.value;
    const n = v.type === "duration" || v.type === "quantity" ? v.value : 1;
    daily.set(row.day, (daily.get(row.day) ?? 0) + n);
    if (v.type === "scale") {
      levels[v.value - 1]++;
    }
  }
  const total = [...daily.values()].reduce((sum, n) => sum + n, 0);
  const series = Array.from({ length: span }, (_, index) => {
    const day = shiftDay(first, index);
    return { day, value: daily.get(day) ?? 0 };
  });
  const latest = selected[0];
  const primary = !latest
    ? "—"
    : spec.type === "scale"
      ? label(latest, spec)
      : `${total} ${unit(spec)}`;
  const details = [tr("记录 %{n} 天", { n: daily.size })];
  if (latest && spec.type === "duration") {
    details.push(tr("平均每次 %{n} 分钟", { n: Math.round(total / selected.length) }));
  }
  if (latest && spec.type === "quantity") {
    details.push(
      tr("记录日均 %{v}", { v: `${Number((total / daily.size).toFixed(1))} ${unit(spec)}` }),
    );
  }
  if (latest && spec.type === "occurrence") {
    details.push(tr("上次 %{date}", { date: date(latest.day, today) }));
  }
  if (latest && spec.type === "scale") {
    details.push(tr("共 %{n} 次", { n: selected.length }));
  }
  return {
    selected,
    series,
    levels,
    primary,
    caption: latest ? details.join(" · ") : tr("这段时间暂无记录"),
  };
}
