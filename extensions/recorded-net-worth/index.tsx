import { snapshotOutput } from "./workflow";

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page") {
    throw new Error("Unsupported invocation");
  }
  return snapshotOutput(request.api, request.slot);
}
