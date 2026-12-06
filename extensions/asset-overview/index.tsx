import { accountOutput } from "./account-workflow";
import { archiveOutput } from "./archive";
import { holdingOutput } from "./holding-workflow";
import { allocationOutput, nativeCommand, portfolioOutput } from "./workflow";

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
    if (api.scope.route === "archived-accounts" || api.scope.route === "closed-holdings") {
      return archiveOutput(api, slot, api.scope.route);
    }
    if (api.scope.route === "allocation") {
      return allocationOutput(api, slot);
    }
    throw new Error("Unsupported feature route");
  }
  return portfolioOutput(api, slot);
}
