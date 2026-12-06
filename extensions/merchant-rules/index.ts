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
