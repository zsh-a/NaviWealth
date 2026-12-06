import { dailyStatus } from "./service";
import { checklistOutput, featureOutput } from "./workflow";

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type === "service") {
    return dailyStatus(request);
  }
  if (request.type !== "view" || request.slot !== "extension-page") {
    throw new Error("Unsupported invocation");
  }
  const { api, slot } = request;
  return api.scope.type === "feature"
    ? featureOutput(api, api.scope, slot)
    : checklistOutput(api, slot);
}
