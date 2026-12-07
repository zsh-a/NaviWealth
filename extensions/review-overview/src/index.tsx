import { body } from "./body";
import { events } from "./events";
import { breakdown } from "./finance-breakdown";
import { breakdownAction, utilityTarget } from "./finance-target";
import { payload } from "./interaction";
import { notes } from "./notes";
import { reading } from "./reading";
import { READING_PAGE_SIZE } from "./reading-view";
import { changed, detail, MAX_BACK, matches, type Selection, selected } from "./selection";
import {
  type OverviewStage,
  overviewStage,
  ReviewDenied,
  ReviewDetail,
  ReviewOverview,
} from "./views";

const STAGE = "review-overview-stage";
function clean(state: Readonly<NaviExtension.State>): NaviExtension.State {
  const next = { ...state };
  delete next[STAGE];
  return next;
}

function query(selection: Selection, state: Readonly<NaviExtension.State>): NaviExtension.Output {
  return {
    effect: { type: "query", id: "review", query: { type: "review-summary", selection } },
    state: changed(selection, clean(state)),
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
    if (!feature) {
      const period = /^(?:period)-(week|month)-(0|[1-9]\d{0,2})$/.exec(event.id);
      if (period && Number(period[2]) <= MAX_BACK) {
        return query(
          {
            ...selection,
            period: period[1] === "week" ? "week" : "month",
            back: Number(period[2]),
          },
          api.state,
        );
      }
      const currency = event.id.slice(9).toUpperCase();
      if (
        event.id.startsWith("currency-") &&
        (currency === "CNY" || currency === "HKD" || currency === "USD")
      ) {
        return query({ ...selection, currency }, api.state);
      }
      switch (event.id) {
        case "generate-reading":
          return command({ type: "review-reading", selection, target: { type: "generate" } });
        case "stop-reading":
          return command({ type: "review-reading", selection, target: { type: "stop" } });
        case "reading-model-settings":
          return command({ type: "review-reading", selection, target: { type: "model-settings" } });
      }
      if (event.id.startsWith("reading-suggestion-") && typeof data.question === "string") {
        return command({
          type: "review-reading",
          selection,
          target: { type: "ask", question: data.question },
        });
      }
    }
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
    if (feature?.route === "finance") {
      return { views: [{ slot, view: ReviewDetail({ summary: event.value, today: api.today }) }] };
    }
    return {
      effect: {
        type: "query",
        id: "overview-reading",
        query: { type: "review-reading", selection, page: { offset: 0, limit: READING_PAGE_SIZE } },
      },
      state: { ...api.state, [STAGE]: overviewStage(event.value) as unknown as NaviExtension.Json },
    };
  }
  if (
    event?.type === "query-result" &&
    event.id === "overview-reading" &&
    event.query === "review-reading"
  ) {
    if (!matches(selection, event.value.selection)) {
      throw new Error("Unexpected AI reading selection");
    }
    // Only the immediately preceding validated summary writes this private
    // stage. The host carries it unchanged, and no control can edit it.
    const stage = api.state[STAGE];
    if (
      typeof stage !== "object" ||
      stage === null ||
      Array.isArray(stage) ||
      !stage.period ||
      !stage.figures ||
      !stage.topics ||
      !stage.controls
    ) {
      throw new Error("Missing current review overview");
    }
    return {
      views: [
        {
          slot,
          view: ReviewOverview({
            stage: stage as unknown as OverviewStage,
            reading: event.value,
            isTab: api.scope.type === "tab",
          }),
        },
      ],
      state: clean(api.state),
    };
  }
  return query(selection, api.state);
}
