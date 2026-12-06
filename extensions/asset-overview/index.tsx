import { historyOutput, nativeCommand, portfolioOutput } from "./workflow";

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page") {
    throw new Error("Unsupported invocation");
  }
  const { api, slot } = request;
  const command = nativeCommand(api);
  if (command) {
    return { effect: { type: "command", command } };
  }
  if (api.scope.type === "feature") {
    if (api.scope.route !== "history") {
      throw new Error("Unsupported feature route");
    }
    return historyOutput(api, slot);
  }
  return portfolioOutput(api, slot);
}
