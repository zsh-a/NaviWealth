import { sameEvent } from "./event-format";
import { AssociationPage, EventKindsPage, EventRecordsPage } from "./event-views";
import { payload } from "./interaction";
import {
  changed,
  type Feature,
  MAX_BACK,
  matches,
  periodKey,
  type Selection,
  selected,
} from "./selection";

type EventFeature =
  | { route: "events"; selection: Selection }
  | Extract<Feature, { route: "event-records" | "event-association" }>;
type State = Readonly<NaviExtension.State>;
const PAGE_SIZE = 8;

function pageOffset(state: State): number {
  const offset = state.offset;
  return typeof offset === "number" && Number.isInteger(offset) && offset >= 0 ? offset : 0;
}

function query(feature: EventFeature, selection: Selection, state: State): NaviExtension.Output {
  const next = changed(selection, state);
  if (feature.route === "events") {
    const key = `${periodKey(selection)}:${selection.currency}`;
    if (next["event-page-selection"] !== key) {
      next.offset = 0;
      next["event-page-selection"] = key;
    }
  }
  const page = { offset: pageOffset(next), limit: PAGE_SIZE };
  const detail: NaviExtension.ReviewEventRequest =
    feature.route === "events"
      ? { type: "kinds", page }
      : feature.route === "event-records"
        ? { type: "records", event: feature.event, day: feature.day, page }
        : { type: "sleep-association", event: feature.event };
  return {
    effect: {
      type: "query",
      id: "event-detail",
      query: { type: "review-event-detail", selection, detail },
    },
    state: next,
  };
}
function command(command: NaviExtension.Command): NaviExtension.Output {
  return { effect: { type: "command", command } };
}

function identity(event: Record<string, NaviExtension.Json>): NaviExtension.ReviewEventRef | null {
  return typeof event.owner === "string" && typeof event.kind === "string"
    ? { owner: event.owner, kind: event.kind }
    : null;
}

export function events(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
  feature: EventFeature,
): NaviExtension.Output {
  const selection =
    feature.route === "events" ? selected(api.state, feature.selection) : feature.selection;
  const interaction = api.event;
  if (interaction?.type === "action") {
    const data = payload(interaction);
    const id = interaction.id;
    if (feature.route === "events") {
      if (id === "older" && selection.back < MAX_BACK) {
        return query(
          feature,
          { ...selection, back: selection.back + 1 },
          { ...api.state, offset: 0 },
        );
      }
      if (id === "newer" && selection.back > 0) {
        return query(
          feature,
          { ...selection, back: selection.back - 1 },
          { ...api.state, offset: 0 },
        );
      }
      if (
        (id === "event-page-prev" || id === "event-page-next") &&
        typeof data.offset === "number"
      ) {
        const state: NaviExtension.State = { ...api.state, offset: data.offset };
        delete state["event-owner"];
        delete state["event-kind"];
        return query(feature, selection, state);
      }
      const event = identity(data);
      if (event) {
        if (id.startsWith("event-select-")) {
          return query(feature, selection, {
            ...api.state,
            "event-owner": event.owner,
            "event-kind": event.kind,
          });
        }
        if (
          id === "open-event-records" ||
          (id.startsWith("event-day-") && typeof data.day === "string")
        ) {
          return command({
            type: "open-page",
            route: "event-records",
            params: {
              ...selection,
              ...event,
              day: id === "open-event-records" ? "" : typeof data.day === "string" ? data.day : "",
            },
          });
        }
        if (id === "open-event-association") {
          return command({
            type: "open-page",
            route: "event-association",
            params: { ...selection, ...event },
          });
        }
      }
    }
    if (feature.route === "event-records") {
      if ((id === "records-prev" || id === "records-next") && typeof data.offset === "number") {
        return query(feature, selection, { ...api.state, offset: data.offset });
      }
      if (
        id.startsWith("open-event-record-") &&
        typeof data.id === "string" &&
        typeof data.day === "string"
      ) {
        return command({
          type: "open-review-event",
          selection,
          event: feature.event,
          id: data.id,
          day: data.day,
        });
      }
    }
  }
  if (
    interaction?.type === "query-result" &&
    interaction.id === "event-detail" &&
    interaction.query === "review-event-detail"
  ) {
    const result = interaction.value;
    if (!matches(selection, result.selection)) {
      throw new Error("Unexpected event detail selection");
    }
    const detail = result.detail;
    if (detail.type === "kinds" && feature.route === "events") {
      if (detail.page.offset !== pageOffset(api.state) || detail.page.limit !== PAGE_SIZE) {
        throw new Error("Unexpected event kind page");
      }
      if (detail.page.offset > 0 && detail.page.offset >= detail.page.total) {
        return query(feature, selection, {
          ...api.state,
          offset: Math.max(0, Math.floor((detail.page.total - 1) / PAGE_SIZE) * PAGE_SIZE),
        });
      }
      return {
        views: [
          { slot, view: EventKindsPage({ summary: result, value: detail, state: api.state }) },
        ],
      };
    }
    if (
      detail.type === "records" &&
      feature.route === "event-records" &&
      sameEvent(feature.event, detail.event) &&
      feature.day === detail.day
    ) {
      if (detail.page.offset !== pageOffset(api.state) || detail.page.limit !== PAGE_SIZE) {
        throw new Error("Unexpected event records page");
      }
      if (detail.page.offset > 0 && detail.page.offset >= detail.page.total) {
        return query(feature, selection, {
          ...api.state,
          offset: Math.max(0, Math.floor((detail.page.total - 1) / PAGE_SIZE) * PAGE_SIZE),
        });
      }
      return { views: [{ slot, view: EventRecordsPage({ summary: result, value: detail }) }] };
    }
    if (
      detail.type === "sleep-association" &&
      feature.route === "event-association" &&
      sameEvent(feature.event, detail.event)
    ) {
      return { views: [{ slot, view: AssociationPage({ summary: result, value: detail }) }] };
    }
    throw new Error("Unexpected event detail reply");
  }
  // Editing the native period control resets stale page/selection only on
  // explicit period change; a native record Back retains the page offset.
  return query(feature, selection, api.state);
}
