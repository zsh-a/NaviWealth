import { shiftDay } from "../../sdk/dates";
import { formatNativeAmount } from "../../sdk/format";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { type DraftPage, DraftPanel } from "./drafts";
import { GarminPanel } from "./garmin";
import {
  CONFIRMED_KINDS,
  type Filters,
  KIND_LABELS,
  postingItem,
  recordTitle,
  shortened,
  summaryLabel,
} from "./records";

export function RecordsDenied(): JSX.Element {
  return (
    <card title="记录总览">
      <text text="允许读取记录后，即可查看账本、饮食、体重、Garmin、事件和待审核草稿。权限可在扩展详情中更改。" />
    </card>
  );
}

export function EntryActions({ day }: { day: string }): JSX.Element {
  return (
    <stack>
      <button label="新增记录" action="new-entry" />
      <button label="导入账单" action="statement-import" />
      <button label="记录日历" action="open-calendar" payload={{ day }} />
    </stack>
  );
}
function FilterPanel({
  filters,
  index,
}: {
  filters: Filters;
  index: NaviExtension.RecordIndex;
}): JSX.Element {
  const { period, from, to, earliest, today, kind, search, focus, weightsOnly } = filters;
  let newer = shiftDay(to, period);
  if (newer > today) {
    newer = today;
  }
  return (
    <card title="记录筛选">
      <text text={focus ? to : `${from} — ${to}`} />
      {focus
        ? [
            index.previous !== null && (
              <button label="上一记录日" action="focus-prev" payload={{ day: index.previous }} />
            ),
            index.next !== null && (
              <button label="下一记录日" action="focus-next" payload={{ day: index.next }} />
            ),
            <button label="全部日期" action="all-days" />,
          ]
        : [
            <button label="近 7 天" action="period-7" />,
            <button label="近 30 天" action="period-30" />,
            <button label="近 90 天" action="period-90" />,
            <button label="近 365 天" action="period-365" />,
            <control
              control={{
                key: "range-end",
                binding: "state",
                label: "截至日期",
                value: to,
                spec: { type: "date", min: earliest, max: today },
              }}
            />,
            from > earliest && (
              <button label="上一时段" action="range-older" payload={{ end: shiftDay(from, -1) }} />
            ),
            to < today && <button label="下一时段" action="range-newer" payload={{ end: newer }} />,
            to < today && <button label="回到今天" action="range-today" />,
          ]}
      <control
        control={{
          key: "kind",
          binding: "state",
          label: "记录类型",
          value: kind,
          spec: {
            type: "chips",
            options: [
              { value: "all", label: "全部" },
              { value: "body", label: "身体" },
              ...CONFIRMED_KINDS.map((value) => ({ value, label: KIND_LABELS[value] })),
            ],
          },
        }}
      />
      {kind === "body" && (
        <control
          control={{
            key: "weights-only",
            binding: "state",
            label: "仅有体重的日期",
            value: weightsOnly,
            spec: { type: "toggle" },
          }}
        />
      )}
      <control
        control={{
          key: "search",
          binding: "state",
          label: "搜索记录",
          value: search,
          spec: { type: "text", max_chars: 120, allow_empty: true },
        }}
      />
    </card>
  );
}

function TimelineRow({ row, index }: { row: NaviExtension.RecordRow; index: number }): JSX.Element {
  const title = recordTitle(row);
  const label = shortened(title, 80);
  const summary = row.summary;
  return (
    <stack>
      <button label={label} action={`record-${index}`} payload={{ record: row.record }} />
      {label !== title && <text text={title} />}
      <text text={`${KIND_LABELS[row.record.kind]} · ${row.time ?? "时间未记录"}`} />
      <text text={summaryLabel(summary)} />
      {summary.type === "transaction" && summary.postings.length > 0 && (
        <list items={summary.postings.slice(0, 2).map(postingItem)} />
      )}
      {summary.type === "transaction" && summary.posting_count > 2 && (
        <text text={`另有 ${summary.posting_count - 2} 条账户分录，详情可查看。`} />
      )}
    </stack>
  );
}

function DayGroup({
  day,
  rows,
}: {
  day: NaviExtension.RecordDay;
  rows: { row: NaviExtension.RecordRow; index: number }[];
}): JSX.Element {
  const health = [
    ...(day.kcal !== null ? [`饮食 ${day.kcal.toFixed(1)} kcal`] : []),
    ...(day.weight_kg !== null ? [`体重 ${day.weight_kg} kg`] : []),
    ...(day.garmin ? ["有 Garmin 记录"] : []),
  ].join(" · ");
  return (
    <card title={day.day}>
      <text text={`当日符合筛选 ${day.records} 条 · 全日汇总`} />
      {day.spending.map(({ currency, minor }) => (
        <text text={`净支出 ${formatNativeAmount(minor, currency)}`} />
      ))}
      {health.length > 0 && <text text={health} />}
      {rows.map(({ row, index }) => (
        <TimelineRow row={row} index={index} />
      ))}
    </card>
  );
}

export function TimelineView({
  data,
  index,
  filters,
  drafts,
}: {
  data: NaviExtension.RecordsResult;
  index: NaviExtension.RecordIndex;
  filters: Filters;
  drafts: DraftPage;
}): JSX.Element {
  const { page } = data;
  const rows = page.items.map((row, index) => ({ row, index }));
  return (
    <stack>
      <EntryActions day={filters.to} />
      <FilterPanel filters={filters} index={index} />
      <DraftPanel page={drafts} />
      <text text="记录时间线" />
      <text text={`共 ${page.total} 条记录`} />
      {page.total === 0 ? (
        <text
          text={filters.focus ? "此日期没有符合筛选的记录。" : "所选区间与筛选条件下没有记录。"}
        />
      ) : (
        [
          index.days.map((day) => (
            <DayGroup day={day} rows={rows.filter(({ row }) => row.record.day === day.day)} />
          )),
          <stack>
            <text
              text={`第 ${page.offset + 1}–${page.offset + page.items.length} / 共 ${page.total} 条记录`}
            />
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
          </stack>,
        ]
      )}
      {index.garmin && <GarminPanel status={index.garmin} from={filters.from} to={filters.to} />}
    </stack>
  );
}
