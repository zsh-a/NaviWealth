function review(api: NaviExtension.API): NaviExtension.Output {
  if (api.scope.type !== "review" || !api.can("read-finance")) {
    return {};
  }

  const count = api.query.transactions().length;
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
              value: String(count),
              caption: "CNY income and expense records",
            },
            { type: "text", text: `${api.scope.from} → ${api.scope.to}` },
          ],
        },
      },
    ],
    facts: api.can("publish-facts")
      ? [{ id: "period-rows", label: "Selected period records", value: count }]
      : [],
  };
}

function holding(api: NaviExtension.API): NaviExtension.Output {
  let position: NaviExtension.Holding;
  try {
    position = api.query.holding();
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
            { type: "text", text: position.name },
            {
              type: "text",
              text: `Quantity (millionths): ${position.quantity_scaled}`,
            },
            {
              type: "text",
              text: `Cost (minor units): ${position.cost_minor} ${position.currency}`,
            },
          ],
        },
      },
    ],
  };
}

function record(api: NaviExtension.API): NaviExtension.Output {
  if (!api.can("read-finance")) {
    return {};
  }

  const [transaction] = api.query.transactions();
  if (!transaction) {
    return {};
  }

  return {
    views: [
      {
        slot: "record-details",
        view: {
          type: "card",
          title: "Confirmed expense",
          children: [
            { type: "text", text: transaction.payee },
            { type: "text", text: `CNY minor units: ${transaction.minor}` },
          ],
        },
      },
    ],
  };
}

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type === "view") {
    switch (request.slot) {
      case "review-sections":
        return review(request.api);
      case "holding-details":
        return holding(request.api);
      case "record-details":
        return record(request.api);
    }
  }

  throw new Error("Unsupported invocation");
}
