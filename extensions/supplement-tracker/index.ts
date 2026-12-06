export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "today-cards") {
    throw new Error("Unsupported invocation");
  }

  const { api } = request;
  const loggedKinds = new Set(
    api.query
      .events()
      .filter((event) => event.day === api.today)
      .map((event) => event.kind_id),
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
              value: loggedKinds.size,
              max: 2,
            },
          ],
        },
      },
    ],
  };
}
