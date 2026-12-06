import { parseStatement } from "./parser";

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type === "statement-import") {
    return parseStatement(request.file);
  }
  throw new Error("Unsupported invocation");
}
