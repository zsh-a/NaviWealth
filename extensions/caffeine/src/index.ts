import {
  type CaffeineSettings,
  configuration,
  type Estimate,
  readEstimate,
  SETTINGS,
  type SettingKey,
} from "./estimate";

function stepper(key: SettingKey, label: string, value: number): NaviExtension.View {
  const { min, max, step } = SETTINGS[key];
  return {
    type: "control",
    control: { key, label, value, spec: { type: "stepper", min, max, step, unit: "mg" } },
  };
}

function controlCard(settings: CaffeineSettings): NaviExtension.View {
  if (settings.limitMg === null || settings.mgPerCup === null) {
    return {
      type: "card",
      title: "估算设置",
      children: [{ type: "text", text: "保存的设置值无效，请检查扩展数据。" }],
    };
  }
  return {
    type: "card",
    title: "估算设置",
    children: [
      stepper("limitMg", "每日个人上限", settings.limitMg),
      stepper("mgPerCup", "每杯咖啡因", settings.mgPerCup),
      { type: "text", text: "这些是你自行设定的估算参数，不是医疗建议。" },
    ],
  };
}

function estimateCard(result: Estimate | { error: string }): NaviExtension.View {
  if ("error" in result) {
    return {
      type: "card",
      title: "今日咖啡因",
      children: [{ type: "text", text: result.error }],
    };
  }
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
  if (mg > limitMg) {
    children.push({ type: "text", text: "已超过你设定的个人上限。" });
  }
  return { type: "card", title: "今日咖啡因", children };
}
type CaffeineInputs = Pick<NaviExtension.AssistantAPI, "storage" | "query" | "today">;

function today(api: CaffeineInputs): NaviExtension.Output {
  return {
    views: [
      { slot: "today-cards", view: estimateCard(readEstimate(api, configuration(api.storage))) },
    ],
  };
}
function settings(storage: NaviExtension.AssistantAPI["storage"]): NaviExtension.Output {
  return {
    views: [{ slot: "settings", view: controlCard(configuration(storage)) }],
  };
}
function page(api: CaffeineInputs): NaviExtension.Output {
  const config = configuration(api.storage);
  return {
    views: [
      {
        slot: "extension-page",
        view: {
          type: "stack",
          children: [estimateCard(readEstimate(api, config)), controlCard(config)],
        },
      },
    ],
  };
}
function assistantTool(api: NaviExtension.AssistantAPI, toolId: string): NaviExtension.ToolOutput {
  if (toolId !== "today-estimate") {
    throw new Error("Unknown tool");
  }
  const result = readEstimate(api, configuration(api.storage));
  if ("error" in result) {
    return { text: result.error, facts: [] };
  }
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

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  switch (request.type) {
    case "view":
      switch (request.slot) {
        case "today-cards":
          return today(request.api);
        case "settings":
          return settings(request.api.storage);
        case "extension-page":
          return page(request.api);
        default:
          break;
      }
      break;
    case "assistant-tool":
      return assistantTool(request.api, request.id);
    default:
      break;
  }
  throw new Error("Unsupported invocation");
}
