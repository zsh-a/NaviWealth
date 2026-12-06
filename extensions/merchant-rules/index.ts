function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  function enrichStatement(
    input: NaviExtension.EnrichmentInput,
  ): NaviExtension.EnrichmentOutput {
    if (/^FRESH MARKET(?: #\d+)?$/i.test(input.row.payee || ""))
      return {
        suggestions: [
          {
            payee: "Fresh Market",
            category_hint: "groceries",
            reason: "Recognized merchant",
          },
        ],
      };
    return { suggestions: [] };
  }

  switch (request.type) {
    case "statement-enrichment": return enrichStatement(request.input);
  }
  throw new Error("Unsupported invocation");
}
