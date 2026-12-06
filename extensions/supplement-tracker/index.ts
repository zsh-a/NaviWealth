function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  function today(api: NaviExtension.API): NaviExtension.Output {
    const kinds = new Set(
      api.query
        .events()
        .filter((e) => e.day === api.today)
        .map((e) => e.kind_id),
    );
    return {
      views: [
        {
          slot: "today-cards",
          view: {
            type: "card",
            title: "Supplements today",
            children: [
              {
                type: "progress",
                label: "Daily check-in",
                value: kinds.size,
                max: 2,
              },
            ],
          },
        },
      ],
    };
  }

  switch (request.type) {
    case "view":
      switch (request.slot) {
        case "today-cards": return today(request.api);
      }
      break;
  }
  throw new Error("Unsupported invocation");
}
