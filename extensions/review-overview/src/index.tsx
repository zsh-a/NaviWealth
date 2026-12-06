import { body } from "./body";
import { events } from "./events";
import { breakdown } from "./finance-breakdown";
import { breakdownAction, utilityTarget } from "./finance-target";
import { payload } from "./interaction";
import { notes } from "./notes";
import { reading } from "./reading";
import { changed, detail, MAX_BACK, matches, type Selection, selected } from "./selection";
import { ReviewDenied, ReviewPage } from "./views";

function query(selection: Selection, state: Readonly<NaviExtension.State>): NaviExtension.Output {
  return {
    effect: { type: "query", id: "review", query: { type: "review-summary", selection } },
    state: changed(selection, state),
  };
}

function command(command: NaviExtension.Command): NaviExtension.Output {
  return { effect: { type: "command", command } };
}

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page") {
    throw new Error("Unsupported invocation");
  }
  const { api, slot } = request;
  if (!api.can("read-review")) {
    return { views: [{ slot, view: ReviewDenied() }] };
  }
  const feature = detail(api.scope);
  if (feature?.route === "finance-breakdown") {
    return breakdown(api, slot, feature);
  }
  if (feature?.route === "body" || feature?.route === "body-trends") {
    return body(api, slot, feature.route, feature.selection);
  }
  if (feature?.route === "events") {
    return events(api, slot, { route: "events", selection: feature.selection });
  }
  if (feature?.route === "event-records" || feature?.route === "event-association") {
    return events(api, slot, feature);
  }
  if (feature?.route === "notes") {
    return notes(api, slot, feature.selection);
  }
  if (feature?.route === "reading") {
    return reading(api, slot, feature.selection);
  }
  const selection = selected(api.state, feature?.selection);
  const event = api.event;
  if (event?.type === "action") {
    if (event.id === "older" && selection.back < MAX_BACK) {
      return query({ ...selection, back: selection.back + 1 }, api.state);
    }
    if (event.id === "newer" && selection.back > 0) {
      return query({ ...selection, back: selection.back - 1 }, api.state);
    }
    if (
      ["open-finance", "open-body", "open-events", "open-notes", "open-reading"].includes(event.id)
    ) {
      return command({ type: "open-page", route: event.id.slice(5), params: selection });
    }
    const data = payload(event);
    if (
      event.id === "show-month-flow" &&
      feature?.route === "finance" &&
      typeof data.back === "number"
    ) {
      return query({ ...selection, period: "month", back: data.back }, api.state);
    }
    if (feature?.route === "finance") {
      const kind = breakdownAction(event.id);
      if (kind) {
        return command({
          type: "open-page",
          route: "finance-breakdown",
          params: { ...selection, kind },
        });
      }
      const target = utilityTarget(event.id);
      if (target) {
        return command({ type: "open-review-finance", selection, target });
      }
    }
  }
  if (event?.type === "query-result" && event.id === "review" && event.query === "review-summary") {
    if (!matches(selection, event.value.selection)) {
      throw new Error("Unexpected review selection");
    }
    return {
      views: [
        {
          slot,
          view: ReviewPage({
            summary: event.value,
            today: api.today,
            route: feature?.route ?? null,
          }),
        },
      ],
    };
  }
  return query(selection, api.state);
}
