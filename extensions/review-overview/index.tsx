import { changed, MAX_BACK, matches, type Selection, selected } from "./selection";
import { ReviewDenied, ReviewPage } from "./views";

const AREAS: Record<string, NaviExtension.ReviewArea> = {
  "open-finance": "finance",
  "open-body": "body",
  "open-events": "events",
  "open-notes": "notes",
  "open-reading": "reading",
};

function query(selection: Selection, state: Readonly<NaviExtension.State>): NaviExtension.Output {
  return {
    effect: { type: "query", id: "review", query: { type: "review-summary", selection } },
    state: changed(selection, state),
  };
}

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page") {
    throw new Error("Unsupported invocation");
  }
  const { api, slot } = request;
  if (!api.can("read-review")) {
    return { views: [{ slot, view: ReviewDenied() }] };
  }
  const selection = selected(api.state);
  const event = api.event;
  if (event?.type === "action") {
    if (event.id === "older" && selection.back < MAX_BACK) {
      return query({ ...selection, back: selection.back + 1 }, api.state);
    }
    if (event.id === "newer" && selection.back > 0) {
      return query({ ...selection, back: selection.back - 1 }, api.state);
    }
    const area = AREAS[event.id];
    if (area) {
      return { effect: { type: "command", command: { type: "open-review", area, selection } } };
    }
  }
  if (event?.type === "query-result" && event.id === "review" && event.query === "review-summary") {
    if (!matches(selection, event.value.selection)) {
      throw new Error("Unexpected review selection");
    }
    return { views: [{ slot, view: ReviewPage({ summary: event.value }) }] };
  }
  return query(selection, api.state);
}
