import { activityFrom, type Category, PAGE_SIZE, TABLE } from "./activity";
import { Journal } from "./views";

type Filters = { category: Category; offset: number; deleting: string | null };

function offset(value: unknown): number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : 0;
}

function filters(state: Readonly<NaviExtension.State>): Filters {
  const category: Category =
    state.category === "record-confirmed" || state.category === "import-committed"
      ? state.category
      : "all";
  const same = state["query-key"] === category;
  return {
    category,
    offset: same ? offset(state.offset) : 0,
    deleting: same && typeof state["delete-id"] === "string" ? state["delete-id"] : null,
  };
}

function query(input: Filters, state: Readonly<NaviExtension.State>): NaviExtension.Output {
  const equals: Record<string, NaviExtension.Json> =
    input.category === "all" ? {} : { kind: input.category };
  return {
    effect: {
      type: "query",
      id: "journal",
      query: {
        type: "private-rows",
        table: TABLE,
        index: input.category === "all" ? "by-day" : "by-kind",
        equals,
        page: { offset: input.offset, limit: PAGE_SIZE },
        descending: true,
      },
    },
    state: {
      ...state,
      category: input.category,
      "query-key": input.category,
      offset: input.offset,
      "delete-id": input.deleting,
    },
  };
}

function fields(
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

export function journalOutput(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
): NaviExtension.Output {
  const current = filters(api.state);
  const event = api.event;
  if (event?.type === "action") {
    const payload = fields(event);
    if (event.id === "journal-prev" || event.id === "journal-next") {
      return query({ ...current, offset: offset(payload?.offset), deleting: null }, api.state);
    }
    if (/^ask-delete-\d+$/.test(event.id) && typeof payload?.id === "string") {
      return query({ ...current, deleting: payload.id }, api.state);
    }
    if (event.id === "cancel-delete") {
      return query({ ...current, deleting: null }, api.state);
    }
    if (
      event.id === "confirm-delete" &&
      typeof payload?.id === "string" &&
      payload.id === current.deleting
    ) {
      return {
        effect: {
          type: "command",
          command: {
            type: "private-transaction",
            operations: [{ type: "delete", table: TABLE, id: payload.id }],
          },
        },
      };
    }
  }
  if (event?.type === "query-result" && event.query === "private-rows" && event.id === "journal") {
    const page = event.value.page;
    const last = Math.max(0, Math.floor((page.total - 1) / page.limit) * page.limit);
    if (page.offset > last) {
      return query({ ...current, offset: last, deleting: null }, api.state);
    }
    const activities = page.items.map(activityFrom);
    const deleting = activities.some((activity) => activity.id === current.deleting)
      ? current.deleting
      : null;
    const view = Journal({
      category: current.category,
      page,
      activities,
      deleting,
      observing: api.can("observe-events"),
    });
    return {
      views: [{ slot, view }],
      ...(deleting !== current.deleting ? { state: { ...api.state, "delete-id": null } } : {}),
    };
  }
  return query(current, api.state);
}
