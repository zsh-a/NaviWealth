import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-page-open",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "page",
        },
        storage: {},
      },
      expected: {
        views: [
          {
            slot: "extension-page",
            view: {
              type: "stack",
              children: [
                {
                  type: "card",
                  title: "AI 复盘笔记",
                  children: [
                    {
                      type: "text",
                      text: "写下今天的一件事、你的判断或遇到的困难，整理为简短的复盘与下一步。",
                    },
                    {
                      type: "control",
                      control: {
                        key: "reflection-text",
                        binding: "state",
                        label: "复盘原文",
                        value: "",
                        spec: {
                          type: "text",
                          max_chars: 160,
                          allow_empty: true,
                        },
                      },
                    },
                    {
                      type: "text",
                      text: "保存原文后生成建议；每次发送前均由你审查原文、模型及任务。",
                    },
                  ],
                },
              ],
            },
          },
        ],
        state: {},
      },
    },
  },
  {
    id: "view-page-reflection-form",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "page",
        },
        storage: {},
        state: {
          "reflection-text": "今天读书计划拖延了，睡前才开始。",
        },
      },
      expected: {
        views: [
          {
            slot: "extension-page",
            view: {
              type: "stack",
              children: [
                {
                  type: "card",
                  title: "AI 复盘笔记",
                  children: [
                    {
                      type: "text",
                      text: "写下今天的一件事、你的判断或遇到的困难，整理为简短的复盘与下一步。",
                    },
                    {
                      type: "control",
                      control: {
                        key: "reflection-text",
                        binding: "state",
                        label: "复盘原文",
                        value: "今天读书计划拖延了，睡前才开始。",
                        spec: {
                          type: "text",
                          max_chars: 160,
                          allow_empty: true,
                        },
                      },
                    },
                    {
                      type: "text",
                      text: "保存原文后生成建议；每次发送前均由你审查原文、模型及任务。",
                    },
                    {
                      type: "button",
                      label: "生成复盘建议",
                      action: "generate",
                    },
                  ],
                },
              ],
            },
          },
        ],
        state: {
          "reflection-text": "今天读书计划拖延了，睡前才开始。",
        },
      },
    },
  },
  {
    id: "view-page-generate",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "page",
        },
        storage: {},
        state: {
          "reflection-text": "今天读书计划拖延了，睡前才开始。",
        },
      },
      event: {
        type: "action",
        id: "generate",
      },
      expected: {
        effect: {
          type: "model",
          id: "reflection",
          task: "reflect",
          input: {
            text: "今天读书计划拖延了，睡前才开始。",
          },
        },
      },
    },
  },
  {
    id: "view-page-reflection-result",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "page",
        },
        storage: {},
        state: {
          "reflection-text": "今天读书计划拖延了，睡前才开始。",
        },
      },
      event: {
        type: "model-result",
        id: "reflection",
        task: "reflect",
        value: {
          title: "把读书安排提前",
          summary: "读书计划拖到睡前，实际开始时间偏晚。",
          "next-action": "明天晚饭后先读十分钟。",
        },
      },
      expected: {
        views: [
          {
            slot: "extension-page",
            view: {
              type: "stack",
              children: [
                {
                  type: "card",
                  title: "AI 复盘笔记",
                  children: [
                    {
                      type: "text",
                      text: "写下今天的一件事、你的判断或遇到的困难，整理为简短的复盘与下一步。",
                    },
                    {
                      type: "control",
                      control: {
                        key: "reflection-text",
                        binding: "state",
                        label: "复盘原文",
                        value: "今天读书计划拖延了，睡前才开始。",
                        spec: {
                          type: "text",
                          max_chars: 160,
                          allow_empty: true,
                        },
                      },
                    },
                    {
                      type: "text",
                      text: "保存原文后生成建议；每次发送前均由你审查原文、模型及任务。",
                    },
                    {
                      type: "button",
                      label: "生成复盘建议",
                      action: "generate",
                    },
                  ],
                },
                {
                  type: "card",
                  title: "AI 建议 · 待核对",
                  children: [
                    {
                      type: "metric",
                      value: "把读书安排提前",
                    },
                    {
                      type: "text",
                      text: "读书计划拖到睡前，实际开始时间偏晚。",
                    },
                    {
                      type: "text",
                      text: "下一步：明天晚饭后先读十分钟。",
                    },
                    {
                      type: "button",
                      label: "预览复盘笔记草稿",
                      action: "propose-note",
                    },
                  ],
                },
              ],
            },
          },
        ],
        state: {
          "reflection-text": "今天读书计划拖延了，睡前才开始。",
          "reflection-source": "今天读书计划拖延了，睡前才开始。",
          "reflection-result": {
            title: "把读书安排提前",
            summary: "读书计划拖到睡前，实际开始时间偏晚。",
            "next-action": "明天晚饭后先读十分钟。",
          },
        },
      },
    },
  },
  {
    id: "view-page-propose-note",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "page",
        },
        storage: {},
        state: {
          "reflection-text": "今天读书计划拖延了，睡前才开始。",
          "reflection-source": "今天读书计划拖延了，睡前才开始。",
          "reflection-result": {
            title: "把读书安排提前",
            summary: "读书计划拖到睡前，实际开始时间偏晚。",
            "next-action": "明天晚饭后先读十分钟。",
          },
        },
      },
      event: {
        type: "action",
        id: "propose-note",
      },
      expected: {
        effect: {
          type: "command",
          command: {
            type: "propose-records",
            records: [
              {
                kind: "note",
                day: "2026-12-05",
                note: "AI 复盘建议：把读书安排提前；读书计划拖到睡前，实际开始时间偏晚。；下一步：明天晚饭后先读十分钟。",
              },
            ],
          },
        },
      },
    },
  },
  {
    id: "view-page-clear-stale-reflection",
    type: "view",
    case: {
      slot: "extension-page",
      inputs: {
        today: "2026-12-05",
        scope: {
          type: "page",
        },
        storage: {},
        state: {
          "reflection-text": "今天学了十分钟。",
          "reflection-source": "今天读书计划拖延了，睡前才开始。",
          "reflection-result": {
            title: "把读书安排提前",
            summary: "读书计划拖到睡前，实际开始时间偏晚。",
            "next-action": "明天晚饭后先读十分钟。",
          },
        },
      },
      expected: {
        views: [
          {
            slot: "extension-page",
            view: {
              type: "stack",
              children: [
                {
                  type: "card",
                  title: "AI 复盘笔记",
                  children: [
                    {
                      type: "text",
                      text: "写下今天的一件事、你的判断或遇到的困难，整理为简短的复盘与下一步。",
                    },
                    {
                      type: "control",
                      control: {
                        key: "reflection-text",
                        binding: "state",
                        label: "复盘原文",
                        value: "今天学了十分钟。",
                        spec: {
                          type: "text",
                          max_chars: 160,
                          allow_empty: true,
                        },
                      },
                    },
                    {
                      type: "text",
                      text: "保存原文后生成建议；每次发送前均由你审查原文、模型及任务。",
                    },
                    {
                      type: "button",
                      label: "生成复盘建议",
                      action: "generate",
                    },
                  ],
                },
              ],
            },
          },
        ],
        state: {
          "reflection-text": "今天学了十分钟。",
        },
      },
    },
  },
]);
