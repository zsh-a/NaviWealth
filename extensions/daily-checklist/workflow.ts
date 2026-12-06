import {
  DATE_MAX,
  DATE_MIN,
  dayInput,
  type Filters,
  newTask,
  PAGE_SIZE,
  payloadRow,
  type Status,
  TABLE,
  taskFrom,
  titleInput,
} from "./tasks";
import { Checklist, CreateTask, MissingTask, TaskDetail } from "./views";

type FeatureScope = Extract<NaviExtension.Scope, { type: "feature" }>;

function offset(value: unknown): number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : 0;
}

function signature(day: string, status: Status): string {
  return `${day}/${status}`;
}

function filters(today: string, state: Readonly<NaviExtension.State>): Filters {
  const day = dayInput(state.day, today);
  const status: Status =
    state.status === "pending" || state.status === "done" ? state.status : "all";
  return {
    day,
    status,
    today,
    offset: state["query-key"] === signature(day, status) ? offset(state.offset) : 0,
  };
}

function queryDay(
  input: Filters,
  state: Readonly<NaviExtension.State>,
  pageOffset = input.offset,
): NaviExtension.Output {
  const equals: Record<string, NaviExtension.Json> = { day: input.day };
  if (input.status !== "all") {
    equals.done = input.status === "done";
  }
  return {
    effect: {
      type: "query",
      id: "tasks",
      query: {
        type: "private-rows",
        table: TABLE,
        index: "by-day",
        equals,
        page: { offset: pageOffset, limit: PAGE_SIZE },
        descending: false,
      },
    },
    state: {
      ...state,
      day: input.day,
      status: input.status,
      "query-key": signature(input.day, input.status),
      offset: pageOffset,
    },
  };
}

function queryKey(id: string): NaviExtension.Effect {
  return {
    type: "query",
    id: "task",
    query: {
      type: "private-rows",
      table: TABLE,
      index: "by-key",
      equals: { key: id },
      page: { offset: 0, limit: 1 },
      descending: false,
    },
  };
}

function transaction(operations: NaviExtension.PrivateOperation[]): NaviExtension.Output {
  return { effect: { type: "command", command: { type: "private-transaction", operations } } };
}

function actionFields(
  event: NaviExtension.Interaction | null,
): Record<string, NaviExtension.Json> | null {
  if (
    event?.type !== "action" ||
    event.payload === null ||
    typeof event.payload !== "object" ||
    Array.isArray(event.payload)
  ) {
    return null;
  }
  return event.payload;
}

function resultRow(
  event: NaviExtension.Interaction | null,
): NaviExtension.PrivateRowsResult | null {
  return event?.type === "query-result" && event.query === "private-rows" && event.id === "task"
    ? event.value
    : null;
}

export function checklistOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
): NaviExtension.Output {
  const current = filters(api.today, api.state);
  const event = api.event;
  if (event?.type === "action") {
    const fields = actionFields(event);
    if (event.id === "open-create") {
      return {
        effect: {
          type: "command",
          command: { type: "open-page", route: "create-task", params: { day: current.day } },
        },
      };
    }
    if (/^task-detail-\d+$/.test(event.id) && typeof fields?.id === "string") {
      return {
        effect: {
          type: "command",
          command: { type: "open-page", route: "task-detail", params: { id: fields.id } },
        },
      };
    }
    if (/^task-toggle-\d+$/.test(event.id)) {
      const row = payloadRow(fields?.row);
      if (row) {
        return transaction([{ type: "update", table: TABLE, row }]);
      }
    }
    if (event.id === "day-prev" || event.id === "day-next" || event.id === "day-today") {
      const day = event.id === "day-today" ? api.today : dayInput(fields?.day, current.day);
      const state = { ...api.state, day, offset: 0 };
      return queryDay(filters(api.today, state), state, 0);
    }
    if (event.id === "tasks-prev" || event.id === "tasks-next") {
      return queryDay(current, api.state, offset(fields?.offset));
    }
  }
  if (event?.type === "query-result" && event.query === "private-rows" && event.id === "tasks") {
    const page = event.value.page;
    const last = Math.max(0, Math.floor((page.total - 1) / page.limit) * page.limit);
    if (page.offset > last) {
      return queryDay(current, api.state, last);
    }
    return {
      views: [
        { slot, view: Checklist({ filters: current, page, tasks: page.items.map(taskFrom) }) },
      ],
    };
  }
  return queryDay(current, api.state);
}

function createOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
  day: string,
): NaviExtension.Output {
  if (day < DATE_MIN || day > DATE_MAX) {
    throw new Error("Invalid checklist date");
  }
  const input = titleInput(api.state["new-title"]);
  const candidate = newTask(day, input);
  const event = api.event;
  if (event?.type === "action" && event.id === "task-add" && candidate) {
    const row = payloadRow(actionFields(event)?.row);
    if (row?.id === candidate.id) {
      return transaction([{ type: "insert", table: TABLE, row }]);
    }
  }
  if (!candidate) {
    return { views: [{ slot, view: CreateTask({ day, input, candidate: null, existing: null }) }] };
  }
  const result = resultRow(event);
  if (result) {
    const existing = result.page.items.length ? taskFrom(result.page.items[0]) : null;
    return { views: [{ slot, view: CreateTask({ day, input, candidate, existing }) }] };
  }
  return { effect: queryKey(candidate.id) };
}

function detailOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
  id: string,
): NaviExtension.Output {
  const event = api.event;
  if (event?.type === "action") {
    const fields = actionFields(event);
    if (event.id === "detail-toggle") {
      const row = payloadRow(fields?.row);
      if (row?.id === id) {
        return transaction([{ type: "update", table: TABLE, row }]);
      }
    }
    if (event.id === "task-save") {
      const row = payloadRow(fields?.row);
      if (fields?.previousId === id && row && row.id !== id) {
        // The key follows the unique per-day title. A conflicting insertion
        // rolls the entire rename back instead of losing the prior row.
        return transaction([
          { type: "delete", table: TABLE, id },
          { type: "insert", table: TABLE, row },
        ]);
      }
    }
    if (
      event.id === "task-confirm-delete" &&
      api.state["confirm-delete"] === true &&
      fields?.id === id
    ) {
      return transaction([{ type: "delete", table: TABLE, id }]);
    }
    if (event.id === "task-delete" || event.id === "task-cancel-delete") {
      return {
        effect: queryKey(id),
        state: { ...api.state, "confirm-delete": event.id === "task-delete" },
      };
    }
  }
  const result = resultRow(event);
  if (result) {
    if (!result.page.items.length) {
      return { views: [{ slot, view: MissingTask() }] };
    }
    const task = taskFrom(result.page.items[0]);
    const input =
      api.state["edit-title"] === undefined ? task.title : titleInput(api.state["edit-title"]);
    const renamed = newTask(task.day, input, task.done);
    return {
      views: [
        {
          slot,
          view: TaskDetail({
            task,
            input,
            renamed,
            confirmDelete: api.state["confirm-delete"] === true,
          }),
        },
      ],
    };
  }
  return { effect: queryKey(id) };
}

export function featureOutput(
  api: NaviExtension.API,
  scope: FeatureScope,
  slot: NaviExtension.Slot,
): NaviExtension.Output {
  if (scope.route === "create-task" && typeof scope.params.day === "string") {
    return createOutput(api, slot, scope.params.day);
  }
  if (scope.route === "task-detail" && typeof scope.params.id === "string") {
    return detailOutput(api, slot, scope.params.id);
  }
  throw new Error("Unsupported checklist route");
}
