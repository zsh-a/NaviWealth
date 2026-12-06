import { TrendsPage } from "./body-trends";
import { BodyPage } from "./body-views";
import { payload } from "./interaction";
import { changed, MAX_BACK, matches, type Selection, selected } from "./selection";

type Route = "body" | "body-trends";
type State = Readonly<NaviExtension.State>;

function daysOf(route: Route, state: State): 30 | 90 {
  return route === "body-trends" && state["trend-days"] === "days-90" ? 90 : 30;
}

function query(selection: Selection, route: Route, state: State): NaviExtension.Output {
  const days = daysOf(route, state);
  return {
    effect: {
      type: "query",
      id: "body-detail",
      query: { type: "review-body-detail", selection, days },
    },
    state: changed(selection, state),
  };
}

function command(command: NaviExtension.Command): NaviExtension.Output {
  return { effect: { type: "command", command } };
}

function utility(
  selection: Selection,
  target: NaviExtension.ReviewBodyTarget,
): NaviExtension.Output {
  return command({ type: "open-review-body", selection, target });
}

export function body(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
  route: Route,
  inherited: Selection,
): NaviExtension.Output {
  const selection = route === "body-trends" ? inherited : selected(api.state, inherited);
  const event = api.event;
  if (event?.type === "action") {
    if (route === "body") {
      if (event.id === "older" && selection.back < MAX_BACK) {
        return query({ ...selection, back: selection.back + 1 }, route, api.state);
      }
      if (event.id === "newer" && selection.back > 0) {
        return query({ ...selection, back: selection.back - 1 }, route, api.state);
      }
      if (event.id === "open-body-trends") {
        return command({ type: "open-page", route: "body-trends", params: selection });
      }
    }
    const data = payload(event);
    switch (event.id) {
      case "sync-garmin":
        return utility(selection, { type: "sync-garmin" });
      case "open-garmin-settings":
        return utility(selection, { type: "garmin-settings" });
      case "open-calorie-goal":
        return utility(selection, { type: "calorie-goal" });
      case "open-body-profile":
        return utility(selection, { type: "body-profile" });
    }
    if (route === "body" && event.id.startsWith("day-") && typeof data.day === "string") {
      return command({ type: "open-review-day", selection, day: data.day });
    }
    if (route === "body-trends") {
      if (
        (event.id === "open-latest-weight" || event.id.startsWith("weight-day-")) &&
        typeof data.day === "string"
      ) {
        return utility(selection, { type: "weight-day", day: data.day });
      }
      if (
        (event.id === "fat-prev" || event.id === "fat-next") &&
        typeof data.algorithm === "number"
      ) {
        return query(selection, route, { ...api.state, "fat-algorithm": data.algorithm });
      }
      if (
        (event.id === "weight-prev" || event.id === "weight-next") &&
        typeof data.offset === "number"
      ) {
        return query(selection, route, { ...api.state, "weight-offset": data.offset });
      }
    }
  }
  if (
    event?.type === "query-result" &&
    event.id === "body-detail" &&
    event.query === "review-body-detail"
  ) {
    const result = event.value;
    if (!matches(selection, result.selection) || result.days !== daysOf(route, api.state)) {
      throw new Error("Unexpected Body detail reply");
    }
    return {
      views: [
        {
          slot,
          view:
            route === "body-trends"
              ? TrendsPage({ summary: result, state: api.state })
              : BodyPage({ summary: result }),
        },
      ],
    };
  }
  return query(selection, route, api.state);
}
