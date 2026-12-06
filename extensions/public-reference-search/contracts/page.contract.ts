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
                  title: "公开资料查阅",
                  children: [
                    {
                      type: "text",
                      text: "输入想了解的问题或关键词，查阅公开网页线索。仅发送你在此处输入的关键词。",
                    },
                    {
                      type: "control",
                      control: {
                        key: "search-query",
                        binding: "state",
                        label: "搜索关键词",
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
                      text: "保存关键词后发起查阅；每次搜索前均由你审核发送内容。",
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
    id: "view-page-search-form",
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
          "search-query": "  daily review & reflection  ",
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
                  title: "公开资料查阅",
                  children: [
                    {
                      type: "text",
                      text: "输入想了解的问题或关键词，查阅公开网页线索。仅发送你在此处输入的关键词。",
                    },
                    {
                      type: "control",
                      control: {
                        key: "search-query",
                        binding: "state",
                        label: "搜索关键词",
                        value: "  daily review & reflection  ",
                        spec: {
                          type: "text",
                          max_chars: 160,
                          allow_empty: true,
                        },
                      },
                    },
                    {
                      type: "text",
                      text: "保存关键词后发起查阅；每次搜索前均由你审核发送内容。",
                    },
                    {
                      type: "button",
                      label: "查阅公开资料",
                      action: "search",
                    },
                  ],
                },
              ],
            },
          },
        ],
        state: {
          "search-query": "  daily review & reflection  ",
        },
      },
    },
  },
  {
    id: "view-page-request-search",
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
          "search-query": "  daily review & reflection  ",
        },
      },
      event: {
        type: "action",
        id: "search",
      },
      expected: {
        effect: {
          type: "source",
          id: "public-search",
          task: "lookup",
          input: {
            query: "daily review & reflection",
          },
        },
      },
    },
  },
  {
    id: "view-page-search-result",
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
          "search-query": "  daily review & reflection  ",
        },
      },
      event: {
        type: "source-result",
        id: "public-search",
        task: "lookup",
        value: {
          query: "daily review & reflection",
          results: [
            {
              title: "Reflection guide",
              url: "https://example.org/guide",
              snippet: "A short public reference for reflective writing.",
            },
            {
              title: "",
              url: "https://example.org/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/",
              snippet: "",
            },
          ],
          truncated: true,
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
                  title: "公开资料查阅",
                  children: [
                    {
                      type: "text",
                      text: "输入想了解的问题或关键词，查阅公开网页线索。仅发送你在此处输入的关键词。",
                    },
                    {
                      type: "control",
                      control: {
                        key: "search-query",
                        binding: "state",
                        label: "搜索关键词",
                        value: "  daily review & reflection  ",
                        spec: {
                          type: "text",
                          max_chars: 160,
                          allow_empty: true,
                        },
                      },
                    },
                    {
                      type: "text",
                      text: "保存关键词后发起查阅；每次搜索前均由你审核发送内容。",
                    },
                    {
                      type: "button",
                      label: "查阅公开资料",
                      action: "search",
                    },
                  ],
                },
                {
                  type: "card",
                  title: "公开资料线索 · 未核验",
                  children: [
                    {
                      type: "text",
                      text: "daily review & reflection",
                    },
                    {
                      type: "text",
                      text: "2 条结果 · 部分线索或文本已限量",
                    },
                    {
                      type: "text",
                      text: "摘要来自搜索服务，不代表已核验的事实；未打开这些网页。",
                    },
                  ],
                },
                {
                  type: "card",
                  title: "Reflection guide",
                  children: [
                    {
                      type: "text",
                      text: "A short public reference for reflective writing.",
                    },
                    {
                      type: "text",
                      text: "来源地址",
                    },
                    {
                      type: "text",
                      text: "https://example.org/guide",
                    },
                  ],
                },
                {
                  type: "card",
                  title: "无标题",
                  children: [
                    {
                      type: "text",
                      text: "无摘要",
                    },
                    {
                      type: "text",
                      text: "来源地址（前 140 字符）",
                    },
                    {
                      type: "text",
                      text: "https://example.org/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/",
                    },
                  ],
                },
              ],
            },
          },
        ],
        state: {
          "search-query": "  daily review & reflection  ",
          "search-result": {
            query: "daily review & reflection",
            results: [
              {
                title: "Reflection guide",
                snippet: "A short public reference for reflective writing.",
                address: "https://example.org/guide",
                addressTruncated: false,
              },
              {
                title: "",
                snippet: "",
                address:
                  "https://example.org/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/",
                addressTruncated: true,
              },
            ],
            truncated: true,
          },
          "search-source": "  daily review & reflection  ",
        },
      },
    },
  },
  {
    id: "view-page-clear-stale-result",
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
          "search-query": "new topic",
          "search-result": {
            query: "daily review & reflection",
            results: [
              {
                title: "Reflection guide",
                snippet: "A short public reference for reflective writing.",
                address: "https://example.org/guide",
                addressTruncated: false,
              },
              {
                title: "",
                snippet: "",
                address:
                  "https://example.org/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/path/",
                addressTruncated: true,
              },
            ],
            truncated: true,
          },
          "search-source": "  daily review & reflection  ",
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
                  title: "公开资料查阅",
                  children: [
                    {
                      type: "text",
                      text: "输入想了解的问题或关键词，查阅公开网页线索。仅发送你在此处输入的关键词。",
                    },
                    {
                      type: "control",
                      control: {
                        key: "search-query",
                        binding: "state",
                        label: "搜索关键词",
                        value: "new topic",
                        spec: {
                          type: "text",
                          max_chars: 160,
                          allow_empty: true,
                        },
                      },
                    },
                    {
                      type: "text",
                      text: "保存关键词后发起查阅；每次搜索前均由你审核发送内容。",
                    },
                    {
                      type: "button",
                      label: "查阅公开资料",
                      action: "search",
                    },
                  ],
                },
              ],
            },
          },
        ],
        state: {
          "search-query": "new topic",
        },
      },
    },
  },
  {
    id: "view-page-search-empty",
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
          "search-query": "  daily review & reflection  ",
        },
      },
      event: {
        type: "source-result",
        id: "public-search",
        task: "lookup",
        value: {
          query: "daily review & reflection",
          results: [],
          truncated: false,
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
                  title: "公开资料查阅",
                  children: [
                    {
                      type: "text",
                      text: "输入想了解的问题或关键词，查阅公开网页线索。仅发送你在此处输入的关键词。",
                    },
                    {
                      type: "control",
                      control: {
                        key: "search-query",
                        binding: "state",
                        label: "搜索关键词",
                        value: "  daily review & reflection  ",
                        spec: {
                          type: "text",
                          max_chars: 160,
                          allow_empty: true,
                        },
                      },
                    },
                    {
                      type: "text",
                      text: "保存关键词后发起查阅；每次搜索前均由你审核发送内容。",
                    },
                    {
                      type: "button",
                      label: "查阅公开资料",
                      action: "search",
                    },
                  ],
                },
                {
                  type: "card",
                  title: "公开资料线索 · 未核验",
                  children: [
                    {
                      type: "text",
                      text: "daily review & reflection",
                    },
                    {
                      type: "text",
                      text: "0 条结果",
                    },
                    {
                      type: "text",
                      text: "摘要来自搜索服务，不代表已核验的事实；未打开这些网页。",
                    },
                    {
                      type: "text",
                      text: "没有返回公开资料线索。",
                    },
                  ],
                },
              ],
            },
          },
        ],
        state: {
          "search-query": "  daily review & reflection  ",
          "search-result": {
            query: "daily review & reflection",
            results: [],
            truncated: false,
          },
          "search-source": "  daily review & reflection  ",
        },
      },
    },
  },
]);
