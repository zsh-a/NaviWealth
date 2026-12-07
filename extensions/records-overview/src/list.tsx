import { shiftDay } from "../../sdk/dates";
import { formatNativeAmount } from "../../sdk/format";
import type { Child } from "../../sdk/ui";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { type DraftPage, DraftPanel } from "./drafts";
import { GarminPanel } from "./garmin";
import {
  type Filters,
  type KindFilter,
  mealSlot,
  originLabel,
  postingItem,
  recordTitle,
  shortened,
  summaryLabel,
} from "./records";

export function RecordsDenied({ standalone = false }: { standalone?: boolean } = {}): JSX.Element {
  const message = (
    <text text="允许读取记录后，即可查看账本、饮食、体重、Garmin、事件和待审核草稿。权限可在扩展详情中更改。" />
  );
  return standalone ? <section>{message}</section> : <page title="记录">{message}</page>;
}

function isBody(kind: KindFilter): boolean {
  return kind === "body" || kind === "weight" || kind === "garmin";
}

function KindStrip({ filters }: { filters: Filters }): JSX.Element {
  const { kind, weightsOnly } = filters;
  const choices: { kind: KindFilter; label: string }[] = [
    { kind: "all", label: "全部" },
    { kind: "transaction", label: "交易" },
    { kind: "meal", label: "饮食" },
    { kind: "body", label: "身体" },
    { kind: "event", label: "事件" },
  ];
  return (
    <stack>
      <segments
        label="记录类型"
        options={choices.map((choice) => ({
          label: choice.label,
          action: `kind-${choice.kind}`,
          selected: choice.kind === "body" ? isBody(kind) : kind === choice.kind,
        }))}
      />
      {isBody(kind) && (
        <segments
          label="身体类型"
          options={(
            [
              { kind: "body", label: "全部身体" },
              { kind: "weight", label: "体重" },
              { kind: "garmin", label: "Garmin" },
            ] as const
          ).map((choice) => ({
            label: choice.label,
            action: `body-${choice.kind}`,
            selected: choice.kind === kind,
          }))}
        />
      )}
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
    </stack>
  );
}

function FocusNavigation({
  index,
  filters,
}: {
  index: NaviExtension.RecordIndex;
  filters: Filters;
}): JSX.Element {
  return (
    <section title={filters.to}>
      <row>
        {index.previous !== null && (
          <action-button
            variant="ghost"
            label="上一记录日"
            action="focus-prev"
            payload={{ day: index.previous }}
          />
        )}
        <action-button variant="ghost" label="全部日期" action="all-days" />
        {index.next !== null && (
          <action-button
            variant="ghost"
            label="下一记录日"
            action="focus-next"
            payload={{ day: index.next }}
          />
        )}
      </row>
      <action-button variant="ghost" label="记录筛选" action="toggle-filters" icon="search" />
    </section>
  );
}

function FilterPanel({ filters }: { filters: Filters }): JSX.Element {
  const { period, from, to, earliest, today, search, focus } = filters;
  let newer = shiftDay(to, period);
  if (newer > today) {
    newer = today;
  }
  return (
    <section title="记录筛选">
      {!focus && [
        <text text={`${from} — ${to}`} />,
        <segments
          label="日期范围"
          options={([7, 30, 90, 365] as const).map((days) => ({
            label: `近 ${days} 天`,
            action: `period-${days}`,
            selected: period === days,
          }))}
        />,
        <control
          control={{
            key: "range-end",
            binding: "state",
            label: "截至日期",
            value: to,
            spec: { type: "date", min: earliest, max: today },
          }}
        />,
        (from > earliest || to < today) && (
          <row>
            {from > earliest && (
              <action-button
                variant="ghost"
                label="上一时段"
                action="range-older"
                payload={{ end: shiftDay(from, -1) }}
              />
            )}
            {to < today && (
              <action-button
                variant="ghost"
                label="下一时段"
                action="range-newer"
                payload={{ end: newer }}
              />
            )}
            {to < today && <action-button variant="ghost" label="回到今天" action="range-today" />}
          </row>
        ),
      ]}
      <control
        control={{
          key: "search",
          binding: "state",
          label: "搜索记录",
          value: search,
          spec: { type: "text", max_chars: 120, allow_empty: true },
        }}
      />
    </section>
  );
}

function rowContent(summary: NaviExtension.RecordSummary): { subtitle: string; value: string } {
  switch (summary.type) {
    case "transaction": {
      const postings = summary.postings.slice(0, 2).map(postingItem);
      return {
        subtitle: shortened(
          [
            postings.map((posting) => posting.title).join(" → "),
            originLabel(summary.source),
            ...(summary.posting_count > 2 ? [`共 ${summary.posting_count} 条分录`] : []),
          ]
            .filter(Boolean)
            .join(" · "),
          160,
        ),
        value: postings.length
          ? postings.map((posting) => posting.value).join("\n")
          : `${summary.posting_count} 条账户分录`,
      };
    }
    case "meal":
      return {
        subtitle: `${mealSlot(summary.slot)} · ${summary.food_count} 项食物`,
        value: `${summary.kcal.toFixed(1)} kcal`,
      };
    case "weight":
      return { subtitle: "身体测量", value: `${summary.kg} kg` };
    case "garmin":
      return { subtitle: "Garmin 健康测量", value: summaryLabel(summary) };
    case "event":
      return { subtitle: "通用事件", value: summaryLabel(summary) };
    case "draft":
      return { subtitle: "待审核草稿", value: summaryLabel(summary) };
  }
}

function TimelineRow({ row, index }: { row: NaviExtension.RecordRow; index: number }): JSX.Element {
  const { summary, record } = row;
  const { subtitle, value } = rowContent(summary);
  const icon = record.kind === "meal" ? "food" : record.kind === "draft" ? "receipt" : record.kind;
  return (
    <action-row
      key={`${record.kind}:${record.id}`}
      label={shortened(recordTitle(row), 80)}
      subtitle={subtitle}
      value={value}
      time={row.time?.slice(0, 5) ?? "—"}
      icon={icon}
      action={`record-${index}`}
      payload={{ record }}
    />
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
  const facts = [
    `当日符合筛选 ${day.records} 条 · 全日汇总`,
    ...day.spending.map(({ currency, minor }) => `净支出 ${formatNativeAmount(minor, currency)}`),
    ...(health.length > 0 ? [health] : []),
  ];
  // The sticky caption has a bounded protocol field. Keep complete facts,
  // including uncommon multi-currency days, rather than truncating amounts.
  let count = facts.length;
  while (Array.from(facts.slice(0, count).join("\n")).length > 160) {
    count -= 1;
  }
  return (
    <timeline-day title={day.day} subtitle={facts.slice(0, count).join("\n")}>
      {facts.slice(count).map((fact) => (
        <text text={fact} />
      ))}
      {rows.map(({ row, index }) => (
        <TimelineRow row={row} index={index} />
      ))}
    </timeline-day>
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
  const children: Child[] = [
    filters.focus && <FocusNavigation index={index} filters={filters} />,
    <KindStrip filters={filters} />,
    drafts.total > 0 && <DraftPanel page={drafts} />,
    filters.filtersOpen ? (
      <FilterPanel filters={filters} />
    ) : (
      [
        !filters.focus && (filters.period !== 30 || filters.to !== filters.today) && (
          <text text={`${filters.from} — ${filters.to}`} />
        ),
        filters.search.trim().length > 0 && <text text={`搜索：${filters.search.trim()}`} />,
      ]
    ),
    <text text={`共 ${page.total} 条记录`} />,
    page.total === 0 ? (
      <text
        text={filters.focus ? "此日期没有符合筛选的记录。" : "所选区间与筛选条件下没有记录。"}
      />
    ) : (
      [
        <timeline>
          {index.days.map((day) => (
            <DayGroup day={day} rows={rows.filter(({ row }) => row.record.day === day.day)} />
          ))}
        </timeline>,
        <text
          text={`第 ${page.offset + 1}–${page.offset + page.items.length} / 共 ${page.total} 条记录`}
        />,
        (page.offset > 0 || page.offset + page.items.length < page.total) && (
          <row>
            {page.offset > 0 && (
              <action-button
                variant="ghost"
                label="上一页记录"
                action="records-prev"
                payload={{ offset: Math.max(0, page.offset - page.limit) }}
              />
            )}
            {page.offset + page.items.length < page.total && (
              <action-button
                variant="tonal"
                label="下一页记录"
                action="records-next"
                payload={{ offset: page.offset + page.limit }}
              />
            )}
          </row>
        ),
      ]
    ),
    index.garmin && <GarminPanel status={index.garmin} from={filters.from} to={filters.to} />,
  ];
  return filters.focus ? (
    <stack>{children}</stack>
  ) : (
    <page
      title="记录"
      toolbar={[
        { label: "记录筛选", icon: "search", action: "toggle-filters" },
        {
          label: "记录日历",
          icon: "calendar",
          action: "open-calendar",
          payload: { day: filters.to },
        },
        { label: "导入账单", icon: "receipt", action: "statement-import" },
        { label: "新增记录", icon: "add", action: "new-entry" },
      ]}
    >
      {children}
    </page>
  );
}
