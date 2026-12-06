function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  function review(api: NaviExtension.API): NaviExtension.Output {
    if (api.scope.type !== "review" || !api.can("read-finance")) return {};
    const n = api.query.transactions().length;
    return {
      views: [
        {
          slot: "review-sections",
          view: {
            type: "card",
            title: "Selected period",
            children: [
              {
                type: "metric",
                value: String(n),
                caption: "CNY income and expense records",
              },
              { type: "text", text: api.scope.from + " → " + api.scope.to },
            ],
          },
        },
      ],
      facts: api.can("publish-facts")
        ? [{ id: "period-rows", label: "Selected period records", value: n }]
        : [],
    };
  }
  function holding(api: NaviExtension.API): NaviExtension.Output {
    let h: NaviExtension.Holding;
    try {
      h = api.query.holding();
    } catch {
      return {};
    }
    return {
      views: [
        {
          slot: "holding-details",
          view: {
            type: "card",
            title: "Position snapshot",
            children: [
              { type: "text", text: h.name },
              {
                type: "text",
                text: "Quantity (millionths): " + h.quantity_scaled,
              },
              {
                type: "text",
                text: "Cost (minor units): " + h.cost_minor + " " + h.currency,
              },
            ],
          },
        },
      ],
    };
  }
  function record(api: NaviExtension.API): NaviExtension.Output {
    if (!api.can("read-finance")) return {};
    const rows = api.query.transactions();
    if (!rows.length) return {};
    const t = rows[0];
    return {
      views: [
        {
          slot: "record-details",
          view: {
            type: "card",
            title: "Confirmed expense",
            children: [
              { type: "text", text: t.payee },
              { type: "text", text: "CNY minor units: " + t.minor },
            ],
          },
        },
      ],
    };
  }

  switch (request.type) {
    case "view":
      switch (request.slot) {
        case "review-sections": return review(request.api);
        case "holding-details": return holding(request.api);
        case "record-details": return record(request.api);
      }
      break;
  }
  throw new Error("Unsupported invocation");
}
