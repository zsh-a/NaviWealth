export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "statement-enrichment") {
    throw new Error("Unsupported invocation");
  }

  if (!/^FRESH MARKET(?: #\d+)?$/i.test(request.input.row.payee ?? "")) {
    return { suggestions: [] };
  }

  return {
    suggestions: [
      {
        payee: "Fresh Market",
        category_hint: "groceries",
        reason: "Recognized merchant",
      },
    ],
  };
}
