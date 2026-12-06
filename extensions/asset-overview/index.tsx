import { accountOutput } from "./account-workflow";
import { holdingOutput } from "./holding-workflow";
import { allocationOutput, historyOutput, nativeCommand, portfolioOutput } from "./workflow";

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
    if (api.scope.route === "account") {
      return accountOutput(api, slot, api.scope);
    }
    if (api.scope.route === "holding") {
      return holdingOutput(api, slot, api.scope);
    }
    if (api.scope.route === "history") {
      return historyOutput(api, slot);
    }
    if (api.scope.route === "allocation") {
      return allocationOutput(api, slot);
    }
    throw new Error("Unsupported feature route");
  }
  return portfolioOutput(api, slot);
}
