import { type Reflection, ReflectionPage } from "./views";

const SOURCE_KEY = "reflection-text";
const RESULT_KEY = "reflection-result";
const TASK = "reflect";
const REQUEST = "reflection";

function reflection(value: NaviExtension.Json | undefined): Reflection | null {
  if (value === null || typeof value !== "object" || Array.isArray(value)) {
    return null;
  }
  if (
    typeof value.title !== "string" ||
    typeof value.summary !== "string" ||
    typeof value["next-action"] !== "string"
  ) {
    return null;
  }
  return { title: value.title, summary: value.summary, "next-action": value["next-action"] };
}

function note(result: Reflection): string {
  // The native review entry is a single line, at most 280 characters.
  // The three bounded output fields fit comfortably with these labels.
  return `AI 复盘建议：${result.title}；${result.summary}；下一步：${result["next-action"]}`.replace(
    /[\r\n]+/g,
    " ",
  );
}

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page") {
    throw new Error("Unsupported invocation");
  }
  const { api, slot } = request;
  const source = api.state[SOURCE_KEY];
  const text = typeof source === "string" ? source : "";
  const event = api.event;
  const allowed = api.can("model-tasks");
  const canPropose = api.can("propose-records");
  const state = { ...api.state };
  let result = state["reflection-source"] === text ? reflection(state[RESULT_KEY]) : null;

  if (event?.type === "action" && event.id === "generate" && allowed && text.trim()) {
    return { effect: { type: "model", id: REQUEST, task: TASK, input: { text } } };
  }
  if (event?.type === "model-result" && event.id === REQUEST && event.task === TASK) {
    result = reflection(event.value);
    if (!result) {
      throw new Error("Invalid reflection result");
    }
    state[RESULT_KEY] = result;
    state["reflection-source"] = text;
  }
  if (event?.type === "action" && event.id === "propose-note" && canPropose && result) {
    return {
      effect: {
        type: "command",
        command: {
          type: "propose-records",
          records: [{ kind: "note", day: api.today, note: note(result) }],
        },
      },
    };
  }
  if (!result) {
    delete state[RESULT_KEY];
    delete state["reflection-source"];
  }
  return { views: [{ slot, view: ReflectionPage({ text, allowed, canPropose, result }) }], state };
}
