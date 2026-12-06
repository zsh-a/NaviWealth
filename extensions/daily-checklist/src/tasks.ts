export const DATE_MIN = "1900-01-01";
export const DATE_MAX = "2100-12-31";
export const TITLE_LIMIT = 40;
export const PAGE_SIZE = 8;
export const TABLE = "tasks";

export type Task = { id: string; day: string; title: string; done: boolean };
export type Status = "all" | "pending" | "done";
export type Filters = { day: string; status: Status; offset: number; today: string };

export function titleInput(value: unknown): string {
  return typeof value === "string" && Array.from(value).length <= TITLE_LIMIT ? value : "";
}

export function dayInput(value: unknown, fallback: string): string {
  if (
    typeof value !== "string" ||
    value < DATE_MIN ||
    value > DATE_MAX ||
    !/^\d{4}-\d{2}-\d{2}$/.test(value)
  ) {
    return fallback;
  }
  const date = new Date(`${value}T00:00:00Z`);
  return Number.isFinite(date.getTime()) && date.toISOString().slice(0, 10) === value
    ? value
    : fallback;
}

/** A day's titles are unique. The exact civil day and trimmed title fit the
 * host identity bound (40 Unicode code points + 11-byte date prefix). */
export function newTask(day: string, input: string, done = false): Task | null {
  const title = input.trim();
  if (!title || Array.from(title).length > TITLE_LIMIT || dayInput(day, "") !== day) {
    return null;
  }
  return { id: `${day}:${title}`, day, title, done };
}

export function rowFor(task: Task): NaviExtension.PrivateRow {
  return {
    id: task.id,
    values: { key: task.id, day: task.day, title: task.title, done: task.done },
  };
}

/** The host checks the typed schema. This adds the checklist's key invariant. */
export function taskFrom(row: NaviExtension.PrivateRow): Task {
  const { key, day, title, done } = row.values;
  if (typeof day !== "string" || typeof title !== "string" || typeof done !== "boolean") {
    throw new Error("Invalid checklist row");
  }
  const task = newTask(day, title, done);
  if (!task || task.title !== title || task.id !== row.id || key !== row.id) {
    throw new Error("Invalid checklist identity");
  }
  return task;
}

export function payloadRow(value: unknown): NaviExtension.PrivateRow | null {
  if (
    typeof value !== "object" ||
    value === null ||
    Array.isArray(value) ||
    !("id" in value) ||
    !("values" in value)
  ) {
    return null;
  }
  const values = value.values;
  if (
    typeof value.id !== "string" ||
    typeof values !== "object" ||
    values === null ||
    Array.isArray(values) ||
    !("key" in values) ||
    !("day" in values) ||
    !("title" in values) ||
    !("done" in values) ||
    typeof values.key !== "string" ||
    typeof values.day !== "string" ||
    typeof values.title !== "string" ||
    typeof values.done !== "boolean"
  ) {
    return null;
  }
  const task = newTask(values.day, values.title, values.done);
  return task && task.id === value.id && values.key === task.id && task.title === values.title
    ? rowFor(task)
    : null;
}
