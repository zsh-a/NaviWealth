function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  // Reads only the declared, granted coffee kind from the General events package.
  // The two configurable numbers are owner-selected estimates, not medical advice.
  type CaffeineSettings = { limitMg: number | null; mgPerCup: number | null };

  function configuration(api: NaviExtension.AssistantAPI): CaffeineSettings {
    const value = (
      key: string,
      initial: number,
      min: number,
      max: number,
      step: number,
    ) => {
      const stored = api.storage.get(key);
      if (stored === null) return initial;
      return typeof stored === "number" &&
        Number.isSafeInteger(stored) &&
        stored >= min &&
        stored <= max &&
        (stored - min) % step === 0
        ? stored
        : null;
    };
    return {
      limitMg: value("limitMg", 250, 50, 1000, 25),
      mgPerCup: value("mgPerCup", 95, 5, 500, 5),
    };
  }
  function controlCard(settings: CaffeineSettings): NaviExtension.View {
    if (settings.limitMg === null || settings.mgPerCup === null)
      return {
        type: "card",
        title: "估算设置",
        children: [{ type: "text", text: "保存的设置值无效，请检查扩展数据。" }],
      };
    const stepper = (
      key: string,
      label: string,
      value: number,
      min: number,
      max: number,
      step: number,
      unit: string,
    ): NaviExtension.View => ({
      type: "control",
      control: {
        key,
        label,
        value,
        spec: { type: "stepper", min, max, step, unit },
      },
    });
    return {
      type: "card",
      title: "估算设置",
      children: [
        stepper("limitMg", "每日个人上限", settings.limitMg, 50, 1000, 25, "mg"),
        stepper("mgPerCup", "每杯咖啡因", settings.mgPerCup, 5, 500, 5, "mg"),
        { type: "text", text: "这些是你自行设定的估算参数，不是医疗建议。" },
      ],
    };
  }
  type Estimate = {
    cups: number;
    mg: number;
    kind: NaviExtension.RecordKind;
    limitMg: number;
    mgPerCup: number;
  };

  function readEstimate(
    api: NaviExtension.AssistantAPI,
    settings: CaffeineSettings,
  ): Estimate | { error: string } {
    const unavailable = (error: string) => ({ error });
    if (settings.limitMg === null || settings.mgPerCup === null)
      return unavailable("保存的设置值无效。");
    const kind = api.query.sharedKind("events", "coffee");
    if (
      !kind ||
      kind.id !== "coffee" ||
      kind.value.type !== "quantity" ||
      kind.value.unit !== "杯" ||
      kind.value.step !== 1
    )
      return unavailable("咖啡事件的计量单位不匹配，无法估算。");
    const events = api.query.sharedEvents("events", "coffee");
    let cups = 0;
    for (const e of events) {
      if (
        e.extension_id !== "events" ||
        e.kind_id !== "coffee" ||
        e.day !== api.today ||
        e.value.type !== "quantity" ||
        !Number.isSafeInteger(e.value.value) ||
        e.value.value < 1
      )
        return unavailable("今天的咖啡记录无法核对。");
      cups += e.value.value;
      if (!Number.isSafeInteger(cups) || cups > 10000)
        return unavailable("今日杯数超出估算范围。");
    }
    return {
      cups,
      mg: cups * settings.mgPerCup,
      kind,
      limitMg: settings.limitMg,
      mgPerCup: settings.mgPerCup,
    };
  }
  function estimate(
    api: NaviExtension.AssistantAPI,
    settings: CaffeineSettings,
  ): NaviExtension.View {
    const result = readEstimate(api, settings);
    if ("error" in result)
      return {
        type: "card",
        title: "今日咖啡因",
        children: [{ type: "text", text: result.error }],
      };
    const { mg, cups, kind, limitMg, mgPerCup } = result;
    const children: NaviExtension.View[] = [
      {
        type: "metric",
        value: `${mg} mg`,
        caption: `今日记录 ${cups} 杯 · 估算`,
      },
      {
        type: "progress",
        label: "个人上限（mg）",
        value: mg,
        max: limitMg,
        over: mg > limitMg,
      },
      {
        type: "text",
        text: `按每杯 ${mgPerCup} mg 估算 · 来源：今日「${kind.name}」事件`,
      },
    ];
    if (mg > limitMg)
      children.push({ type: "text", text: "已超过你设定的个人上限。" });
    return { type: "card", title: "今日咖啡因", children };
  }
  function today(api: NaviExtension.API): NaviExtension.Output {
    return {
      views: [{ slot: "today-cards", view: estimate(api, configuration(api)) }],
    };
  }
  function settings(api: NaviExtension.API): NaviExtension.Output {
    return {
      views: [{ slot: "settings", view: controlCard(configuration(api)) }],
    };
  }
  function page(api: NaviExtension.API): NaviExtension.Output {
    const config = configuration(api);
    return {
      views: [
        {
          slot: "extension-page",
          view: {
            type: "stack",
            children: [estimate(api, config), controlCard(config)],
          },
        },
      ],
    };
  }
  function assistantTool(
    api: NaviExtension.AssistantAPI,
    toolId: string,
  ): NaviExtension.ToolOutput {
    if (toolId !== "today-estimate") throw new Error("Unknown tool");
    const result = readEstimate(api, configuration(api));
    if ("error" in result) return { text: result.error, facts: [] };
    const { mg, cups, limitMg, mgPerCup } = result;
    return {
      text: "Derived from today’s recorded events/coffee and owner-set estimates. This is not measured caffeine or medical advice.",
      facts: [
        {
          id: "coffee-cups",
          label: "今日记录咖啡（杯）",
          value: cups,
          unit: "count",
        },
        {
          id: "estimated-caffeine",
          label: "今日咖啡因估算",
          value: mg,
          unit: "milligrams",
        },
        {
          id: "personal-limit",
          label: "个人设定每日上限",
          value: limitMg,
          unit: "milligrams",
        },
        {
          id: "caffeine-per-cup",
          label: "每杯咖啡因估算",
          value: mgPerCup,
          unit: "milligrams_per_cup",
        },
      ],
    };
  }

  switch (request.type) {
    case "view":
      switch (request.slot) {
        case "today-cards": return today(request.api);
        case "settings": return settings(request.api);
        case "extension-page": return page(request.api);
      }
      break;
    case "assistant-tool": return assistantTool(request.api, request.id);
  }
  throw new Error("Unsupported invocation");
}
