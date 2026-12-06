import { payload } from "./interaction";
import { ASK_KEY, askError, READING_PAGE_SIZE, ReadingPage } from "./reading-view";
import { changed, MAX_BACK, matches, periodKey, type Selection, selected } from "./selection";

type State = Readonly<NaviExtension.State>;
function pageOffset(state: State): number {
  return typeof state.offset === "number" && Number.isInteger(state.offset) && state.offset >= 0
    ? state.offset
    : 0;
}
function question(state: State): string {
  return typeof state[ASK_KEY] === "string" ? state[ASK_KEY] : "";
}
function query(selection: Selection, state: State): NaviExtension.Output {
  const next = changed(selection, state);
  const key = `${periodKey(selection)}:${selection.currency}`;
  if (next["reading-selection"] !== key) {
    next["reading-selection"] = key;
    next.offset = 0;
  }
  return {
    effect: {
      type: "query",
      id: "reading",
      query: {
        type: "review-reading",
        selection,
        page: { offset: pageOffset(next), limit: READING_PAGE_SIZE },
      },
    },
    state: next,
  };
}
function command(
  selection: Selection,
  target: NaviExtension.ReviewReadingTarget,
): NaviExtension.Output {
  return { effect: { type: "command", command: { type: "review-reading", selection, target } } };
}
export function reading(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
  fallback: Selection,
): NaviExtension.Output {
  const selection = selected(api.state, fallback);
  const event = api.event;
  if (event?.type === "action") {
    const data = payload(event);
    const id = event.id;
    if (id === "older" && selection.back < MAX_BACK) {
      return query({ ...selection, back: selection.back + 1 }, api.state);
    }
    if (id === "newer" && selection.back > 0) {
      return query({ ...selection, back: selection.back - 1 }, api.state);
    }
    if ((id === "reading-prev" || id === "reading-next") && typeof data.offset === "number") {
      return query(selection, { ...api.state, offset: data.offset });
    }
    if (id === "generate-reading") {
      return command(selection, { type: "generate" });
    }
    if (id === "stop-reading") {
      return command(selection, { type: "stop" });
    }
    if (id === "reading-model-settings") {
      return command(selection, { type: "model-settings" });
    }
    if (id.startsWith("reading-fact-") && typeof data.id === "string") {
      return command(selection, { type: "fact", id: data.id });
    }
    if (
      id.startsWith("reading-follow-up-") &&
      (data.kind === "highlight" || data.kind === "question") &&
      typeof data.index === "number"
    ) {
      return command(selection, { type: "follow-up", kind: data.kind, index: data.index });
    }
    if (id === "reading-ask") {
      const text = question(api.state).trim();
      if (text && !askError(text)) {
        return command(selection, { type: "ask", question: text });
      }
    }
    if (id.startsWith("reading-suggestion-") && typeof data.question === "string") {
      return command(selection, { type: "ask", question: data.question });
    }
  }
  if (
    event?.type === "query-result" &&
    event.id === "reading" &&
    event.query === "review-reading"
  ) {
    const summary = event.value;
    if (!matches(selection, summary.selection)) {
      throw new Error("Unexpected AI reading selection");
    }
    const status = summary.status;
    if (status.status === "done") {
      if (status.page.offset !== pageOffset(api.state) || status.page.limit !== READING_PAGE_SIZE) {
        throw new Error("Unexpected AI reading page");
      }
      if (status.page.offset > 0 && status.page.offset >= status.page.total) {
        return query(selection, {
          ...api.state,
          offset: Math.max(
            0,
            Math.floor((status.page.total - 1) / READING_PAGE_SIZE) * READING_PAGE_SIZE,
          ),
        });
      }
    }
    return {
      views: [{ slot, view: ReadingPage({ summary, question: question(api.state) }) }],
      ...(status.status !== "done" && pageOffset(api.state) > 0
        ? { state: { ...api.state, offset: 0 } }
        : {}),
    };
  }
  return query(selection, api.state);
}
