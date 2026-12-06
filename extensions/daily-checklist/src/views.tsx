import { shiftDay } from "../../sdk/dates";
// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { DATE_MAX, DATE_MIN, type Filters, rowFor, type Task, TITLE_LIMIT } from "./tasks";

function statusText(task: Task): string {
  return task.done ? "已完成" : "待完成";
}

function ToggleTask({ task, action }: { task: Task; action: string }): JSX.Element {
  return (
    <button
      label={task.done ? "重新打开" : "标记完成"}
      action={action}
      payload={{ row: rowFor({ ...task, done: !task.done }) }}
    />
  );
}

function FilterPanel({ filters }: { filters: Filters }): JSX.Element {
  return (
    <card title="每日清单">
      <metric value={filters.day} caption={filters.day === filters.today ? "今天" : "所选日期"} />
      <control
        control={{
          key: "day",
          binding: "state",
          label: "清单日期",
          value: filters.day,
          spec: { type: "date", min: DATE_MIN, max: DATE_MAX },
        }}
      />
      {filters.day > DATE_MIN && (
        <button label="前一天" action="day-prev" payload={{ day: shiftDay(filters.day, -1) }} />
      )}
      {filters.day < DATE_MAX && (
        <button label="后一天" action="day-next" payload={{ day: shiftDay(filters.day, 1) }} />
      )}
      {filters.day !== filters.today && <button label="回到今天" action="day-today" />}
      <control
        control={{
          key: "status",
          binding: "state",
          label: "状态筛选",
          value: filters.status,
          spec: {
            type: "chips",
            options: [
              { value: "all", label: "全部" },
              { value: "pending", label: "待完成" },
              { value: "done", label: "已完成" },
            ],
          },
        }}
      />
      <button label="添加事项" action="open-create" payload={{ day: filters.day }} />
    </card>
  );
}

function TaskRow({ task, index }: { task: Task; index: number }): JSX.Element {
  return (
    <stack>
      <button label={task.title} action={`task-detail-${index}`} payload={{ id: task.id }} />
      <text text={statusText(task)} />
      <ToggleTask task={task} action={`task-toggle-${index}`} />
    </stack>
  );
}

export function Checklist({
  filters,
  page,
  tasks,
}: {
  filters: Filters;
  page: NaviExtension.Page<NaviExtension.PrivateRow>;
  tasks: Task[];
}): JSX.Element {
  return (
    <stack>
      <FilterPanel filters={filters} />
      <card title="事项">
        <text text={`共 ${page.total} 项`} />
        {page.total === 0 ? (
          <text text="所选日期和状态下没有事项。" />
        ) : (
          [
            tasks.map((task, index) => <TaskRow task={task} index={index} />),
            <text
              text={`第 ${page.offset + 1}–${page.offset + page.items.length} 项 / 共 ${page.total} 项`}
            />,
            page.offset > 0 && (
              <button
                label="上一页事项"
                action="tasks-prev"
                payload={{ offset: Math.max(0, page.offset - page.limit) }}
              />
            ),
            page.offset + page.items.length < page.total && (
              <button
                label="下一页事项"
                action="tasks-next"
                payload={{ offset: page.offset + page.limit }}
              />
            ),
          ]
        )}
      </card>
    </stack>
  );
}

export function CreateTask({
  day,
  input,
  candidate,
  existing,
}: {
  day: string;
  input: string;
  candidate: Task | null;
  existing: Task | null;
}): JSX.Element {
  return (
    <card title="添加事项">
      <text text={day} />
      <control
        control={{
          key: "new-title",
          binding: "state",
          label: "事项名称",
          value: input,
          spec: { type: "text", max_chars: TITLE_LIMIT, allow_empty: true },
        }}
      />
      {existing ? (
        [
          <text text="该事项已在当天清单中。" />,
          <text text={`${existing.title} · ${statusText(existing)}`} />,
        ]
      ) : candidate ? (
        <button label="添加到清单" action="task-add" payload={{ row: rowFor(candidate) }} />
      ) : (
        <text text="输入事项名称并保存输入。" />
      )}
      <text text="同一天的事项名称不重复，可返回清单查看。" />
    </card>
  );
}

export function MissingTask(): JSX.Element {
  return (
    <card title="事项已不存在">
      <text text="事项可能已删除或更名，返回清单查看。" />
    </card>
  );
}

export function TaskDetail({
  task,
  input,
  renamed,
  confirmDelete,
}: {
  task: Task;
  input: string;
  renamed: Task | null;
  confirmDelete: boolean;
}): JSX.Element {
  return (
    <stack>
      <card title="事项详情">
        <metric value={task.title} caption={`${task.day} · ${statusText(task)}`} />
        {!confirmDelete && <ToggleTask task={task} action="detail-toggle" />}
      </card>
      {confirmDelete ? (
        <card title="确认删除">
          <text text={`删除「${task.title}」将移除这项清单记录。`} />
          <button label="确认删除事项" action="task-confirm-delete" payload={{ id: task.id }} />
          <button label="取消删除" action="task-cancel-delete" />
        </card>
      ) : (
        <card title="修改事项">
          <control
            control={{
              key: "edit-title",
              binding: "state",
              label: "事项名称",
              value: input,
              spec: { type: "text", max_chars: TITLE_LIMIT, allow_empty: true },
            }}
          />
          {renamed && renamed.id !== task.id && (
            <button
              label="保存新名称"
              action="task-save"
              payload={{ previousId: task.id, row: rowFor(renamed) }}
            />
          )}
          <text text="同一天名称不重复；重名时保留原事项。" />
          <button label="删除事项" action="task-delete" />
        </card>
      )}
    </stack>
  );
}
