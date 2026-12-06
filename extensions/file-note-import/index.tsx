import { readSelection, select } from "./selection";
import { ImportPage } from "./views";

const TASK = "read-note";
const REQUEST = "note-file";
const SELECTION = "selection";

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page") {
    throw new Error("Unsupported invocation");
  }
  const { api, slot } = request;
  const allowed = api.can("file-tasks");
  const canPropose = api.can("propose-records");
  const state = { ...api.state };
  const event = api.event;
  let selection = readSelection(state[SELECTION]);

  if (event?.type === "action" && event.id === "pick-file" && allowed) {
    return { effect: { type: "file", id: REQUEST, task: TASK } };
  }
  if (event?.type === "file-result" && event.id === REQUEST && event.task === TASK) {
    selection = select(event.file);
    state[SELECTION] = selection;
  }
  if (
    event?.type === "action" &&
    event.id === "propose-note" &&
    canPropose &&
    selection !== null &&
    selection.note !== null
  ) {
    return {
      effect: {
        type: "command",
        command: {
          type: "propose-records",
          records: [{ kind: "note", day: api.today, note: selection.note }],
        },
      },
    };
  }
  return { views: [{ slot, view: ImportPage({ allowed, canPropose, selection }) }], state };
}
