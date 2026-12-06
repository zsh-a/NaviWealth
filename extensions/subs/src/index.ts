import { importCommitted } from "./import-hook";
import { account, page, settings, suggestions, today } from "./views";

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  switch (request.type) {
    case "view":
      switch (request.slot) {
        case "today-cards":
          return today(request.api);
        case "today-suggestions":
          return suggestions(request.api);
        case "account-details":
          return account(request.api);
        case "settings":
          return settings(request.api);
        case "extension-page":
          return page(request.api);
        default:
          break;
      }
      break;
    case "import-committed":
      return importCommitted(request.input);
    default:
      break;
  }
  throw new Error("Unsupported invocation");
}
