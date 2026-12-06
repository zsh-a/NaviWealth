import { proposal } from "./activity";
import { journalOutput } from "./workflow";

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type === "foreground-event") {
    return proposal(request.event);
  }
  if (request.type === "view" && request.slot === "extension-page") {
    return journalOutput(request.api, request.slot);
  }
  throw new Error("Unsupported invocation");
}
