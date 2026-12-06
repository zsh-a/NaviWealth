import { payload } from "./interaction";
import { NOTE_DAY, NOTES_PAGE_SIZE, NotesPage } from "./notes-view";
import { changed, MAX_BACK, matches, periodKey, type Selection, selected } from "./selection";

type State = Readonly<NaviExtension.State>;

function query(selection: Selection, state: State): NaviExtension.Output {
  const next = changed(selection, state);
  const key = periodKey(selection);
  if (next["notes-period"] !== key) {
    next["notes-period"] = key;
    next.offset = 0;
    delete next[NOTE_DAY];
  }
  return {
    effect: { type: "query", id: "notes", query: { type: "review-summary", selection } },
    state: next,
  };
}
function offset(state: State): number {
  return typeof state.offset === "number" && Number.isInteger(state.offset) && state.offset >= 0
    ? state.offset
    : 0;
}

export function notes(
  api: NaviExtension.API,
  slot: NaviExtension.Slot,
  fallback: Selection,
): NaviExtension.Output {
  const selection = selected(api.state, fallback);
  const event = api.event;
  if (event?.type === "action") {
    const data = payload(event);
    if (event.id === "older" && selection.back < MAX_BACK) {
      return query({ ...selection, back: selection.back + 1 }, api.state);
    }
    if (event.id === "newer" && selection.back > 0) {
      return query({ ...selection, back: selection.back - 1 }, api.state);
    }
    if (
      (event.id === "notes-next" || event.id === "notes-prev") &&
      typeof data.offset === "number"
    ) {
      return query(selection, { ...api.state, offset: data.offset });
    }
    if (
      (event.id === "edit-note" || event.id.startsWith("edit-note-")) &&
      typeof data.day === "string"
    ) {
      return {
        effect: {
          type: "command",
          command: { type: "open-review-note", selection, day: data.day },
        },
      };
    }
  }
  if (event?.type === "query-result" && event.id === "notes" && event.query === "review-summary") {
    const summary = event.value;
    if (!matches(selection, summary.selection) || summary.notes === null) {
      throw new Error("Unexpected notes summary");
    }
    const items = summary.notes.items;
    const latest = items.at(-1)?.day ?? summary.current.to;
    const prior = api.state[NOTE_DAY];
    const day =
      typeof prior === "string" && prior >= summary.current.from && prior <= summary.current.to
        ? prior
        : latest;
    const start = Math.min(
      offset(api.state),
      Math.max(0, Math.floor((items.length - 1) / NOTES_PAGE_SIZE) * NOTES_PAGE_SIZE),
    );
    return {
      views: [{ slot, view: NotesPage({ summary, day, offset: start }) }],
      state: { ...api.state, [NOTE_DAY]: day, offset: start },
    };
  }
  return query(selection, api.state);
}
