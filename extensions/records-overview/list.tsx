import { shiftDay } from "../sdk/dates";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../sdk/ui";
import {
  ACTION_LABELS,
  type Filters,
  KIND_LABELS,
  postingItem,
  RECORD_KINDS,
  recordTitle,
  recordWhen,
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

function FilterPanel({ filters }: { filters: Filters }): JSX.Element {
  const { period, from, to, earliest, today, kind, search } = filters;
  let newer = shiftDay(to, period);
  if (newer > today) {
    newer = today;
  }
  return (
    <card title="记录筛选">
      <text text={`${from} — ${to}`} />
      <button label="近 7 天" action="period-7" />
      <button label="近 30 天" action="period-30" />
      <button label="近 90 天" action="period-90" />
      <button label="近 365 天" action="period-365" />
      <control
        control={{
          key: "range-end",
          binding: "state",
          label: "截至日期",
          value: to,
          spec: { type: "date", min: earliest, max: today },
        }}
      />
      {from > earliest && (
        <button label="上一时段" action="range-older" payload={{ end: shiftDay(from, -1) }} />
      )}
      {to < today && <button label="下一时段" action="range-newer" payload={{ end: newer }} />}
      {to < today && <button label="回到今天" action="range-today" />}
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
              ...RECORD_KINDS.map((value) => ({ value, label: KIND_LABELS[value] })),
            ],
          },
        }}
      />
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
      <text text={`${KIND_LABELS[row.record.kind]} · ${recordWhen(row)}`} />
      <text text={summaryLabel(summary)} />
      {summary.type === "transaction" && summary.postings.length > 0 && (
        <list items={summary.postings.slice(0, 2).map(postingItem)} />
      )}
      {summary.type === "transaction" && summary.posting_count > 2 && (
        <text text={`另有 ${summary.posting_count - 2} 条账户分录，详情可查看。`} />
      )}
      {row.record.kind === "draft" && row.actions.includes("review") && (
        <button
          label={ACTION_LABELS.review}
          action={`record-review-${index}`}
          payload={{ record: row.record, action: "review" }}
        />
      )}
    </stack>
  );
}

export function TimelineView({
  data,
  filters,
}: {
  data: NaviExtension.RecordsResult;
  filters: Filters;
}): JSX.Element {
  const { page } = data;
  return (
    <stack>
      <FilterPanel filters={filters} />
      <card title="记录时间线">
        <text text={`共 ${page.total} 条记录`} />
        {page.total === 0 ? (
          <text text="所选区间与筛选条件下没有记录。" />
        ) : (
          [
            page.items.map((row, index) => <TimelineRow row={row} index={index} />),
            <text
              text={`第 ${page.offset + 1}–${page.offset + page.items.length} 条 / 共 ${page.total} 条`}
            />,
            page.offset > 0 && (
              <button
                label="上一页记录"
                action="records-prev"
                payload={{ offset: Math.max(0, page.offset - page.limit) }}
              />
            ),
            page.offset + page.items.length < page.total && (
              <button
                label="下一页记录"
                action="records-next"
                payload={{ offset: page.offset + page.limit }}
              />
            ),
          ]
        )}
        <text text="待审核草稿单独标记，不代表已经保存。" />
      </card>
    </stack>
  );
}
