import { display, readDisplay } from "./results";
import { SearchPage } from "./views";

const TASK = "lookup";
const REQUEST = "public-search";
const CONTROL = "search-query";
const DISPLAY = "search-result";

function searchQuery(text: string): string | null {
  const query = text.trim();
  // The native owner field and host query contract both use character limits.
  if (query === "" || [...query].length > 160 || /\p{Cc}/u.test(query)) {
    return null;
  }
  return query;
}

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page") {
    throw new Error("Unsupported invocation");
  }
  const { api, slot } = request;
  const state = { ...api.state };
  const input = state[CONTROL];
  const text = typeof input === "string" ? input : "";
  const query = searchQuery(text);
  const allowed = api.can("source-tasks");
  const event = api.event;
  let result = state["search-source"] === text ? readDisplay(state[DISPLAY]) : null;

  if (event?.type === "action" && event.id === "search" && allowed && query) {
    return { effect: { type: "source", id: REQUEST, task: TASK, input: { query } } };
  }
  if (event?.type === "source-result" && event.id === REQUEST && event.task === TASK) {
    if (event.value.query !== query) {
      throw new Error("Unexpected public search reply");
    }
    result = display(event.value);
    state[DISPLAY] = result;
    state["search-source"] = text;
  }
  if (!result) {
    delete state[DISPLAY];
    delete state["search-source"];
  }
  return { views: [{ slot, view: SearchPage({ text, allowed, query, result }) }], state };
}
