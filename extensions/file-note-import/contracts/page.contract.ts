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
                  title: "文件笔记导入",
                  children: [
                    {
                      type: "text",
                      text: "选择一份 TXT 或 Markdown 文本（最多 8 KiB），将简短的单行原文导入今天的复盘笔记。",
                    },
                    {
                      type: "button",
                      label: "选择笔记文件",
                      action: "pick-file",
                    },
                    {
                      type: "text",
                      text: "原文不会自动截断、修改或保存。",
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
    id: "view-page-pick-file",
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
      event: {
        type: "action",
        id: "pick-file",
      },
      expected: {
        effect: {
          type: "file",
          id: "note-file",
          task: "read-note",
        },
      },
    },
  },
  {
    id: "view-page-file-read",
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
      event: {
        type: "file-result",
        id: "note-file",
        task: "read-note",
        file: {
          name: "day.txt",
          text: "晚饭后散步十分钟，心情平静。",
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
                  title: "文件笔记导入",
                  children: [
                    {
                      type: "text",
                      text: "选择一份 TXT 或 Markdown 文本（最多 8 KiB），将简短的单行原文导入今天的复盘笔记。",
                    },
                    {
                      type: "button",
                      label: "选择另一份文件",
                      action: "pick-file",
                    },
                    {
                      type: "text",
                      text: "原文不会自动截断、修改或保存。",
                    },
                  ],
                },
                {
                  type: "card",
                  title: "文件预览",
                  children: [
                    {
                      type: "text",
                      text: "day.txt",
                    },
                    {
                      type: "text",
                      text: "14 字符",
                    },
                    {
                      type: "text",
                      text: "晚饭后散步十分钟，心情平静。",
                    },
                    {
                      type: "button",
                      label: "预览原文笔记草稿",
                      action: "propose-note",
                    },
                  ],
                },
              ],
            },
          },
        ],
        state: {
          selection: {
            name: "day.txt",
            characters: 14,
            preview: "晚饭后散步十分钟，心情平静。",
            issue: null,
            note: "晚饭后散步十分钟，心情平静。",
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
          selection: {
            name: "day.txt",
            characters: 14,
            preview: "晚饭后散步十分钟，心情平静。",
            issue: null,
            note: "晚饭后散步十分钟，心情平静。",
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
                note: "晚饭后散步十分钟，心情平静。",
              },
            ],
          },
        },
      },
    },
  },
  {
    id: "view-page-reject-multiline",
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
          selection: {
            name: "day.txt",
            characters: 14,
            preview: "晚饭后散步十分钟，心情平静。",
            issue: null,
            note: "晚饭后散步十分钟，心情平静。",
          },
        },
      },
      event: {
        type: "file-result",
        id: "note-file",
        task: "read-note",
        file: {
          name: "multi.md",
          text: "第一行\n第二行",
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
                  title: "文件笔记导入",
                  children: [
                    {
                      type: "text",
                      text: "选择一份 TXT 或 Markdown 文本（最多 8 KiB），将简短的单行原文导入今天的复盘笔记。",
                    },
                    {
                      type: "button",
                      label: "选择另一份文件",
                      action: "pick-file",
                    },
                    {
                      type: "text",
                      text: "原文不会自动截断、修改或保存。",
                    },
                  ],
                },
                {
                  type: "card",
                  title: "文件预览",
                  children: [
                    {
                      type: "text",
                      text: "multi.md",
                    },
                    {
                      type: "text",
                      text: "7 字符",
                    },
                    {
                      type: "text",
                      text: "第一行\n第二行",
                    },
                    {
                      type: "text",
                      text: "复盘笔记只能是单行；文件含换行，不能原样导入。",
                    },
                  ],
                },
              ],
            },
          },
        ],
        state: {
          selection: {
            name: "multi.md",
            characters: 7,
            preview: "第一行\n第二行",
            issue: "复盘笔记只能是单行；文件含换行，不能原样导入。",
            note: null,
          },
        },
      },
    },
  },
  {
    id: "view-page-reject-overlong",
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
      event: {
        type: "file-result",
        id: "note-file",
        task: "read-note",
        file: {
          name: "overlong.txt",
          text: "原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原",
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
                  title: "文件笔记导入",
                  children: [
                    {
                      type: "text",
                      text: "选择一份 TXT 或 Markdown 文本（最多 8 KiB），将简短的单行原文导入今天的复盘笔记。",
                    },
                    {
                      type: "button",
                      label: "选择另一份文件",
                      action: "pick-file",
                    },
                    {
                      type: "text",
                      text: "原文不会自动截断、修改或保存。",
                    },
                  ],
                },
                {
                  type: "card",
                  title: "文件预览",
                  children: [
                    {
                      type: "text",
                      text: "overlong.txt",
                    },
                    {
                      type: "text",
                      text: "281 字符 · 显示前 140 字符",
                    },
                    {
                      type: "text",
                      text: "原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原",
                    },
                    {
                      type: "text",
                      text: "原文超过 280 字符，不能原样导入为复盘笔记。",
                    },
                  ],
                },
              ],
            },
          },
        ],
        state: {
          selection: {
            name: "overlong.txt",
            characters: 281,
            preview:
              "原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原原",
            issue: "原文超过 280 字符，不能原样导入为复盘笔记。",
            note: null,
          },
        },
      },
    },
  },
  {
    id: "view-page-reject-whitespace",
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
      event: {
        type: "file-result",
        id: "note-file",
        task: "read-note",
        file: {
          name: "space.txt",
          text: " 尝试了一件小事。",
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
                  title: "文件笔记导入",
                  children: [
                    {
                      type: "text",
                      text: "选择一份 TXT 或 Markdown 文本（最多 8 KiB），将简短的单行原文导入今天的复盘笔记。",
                    },
                    {
                      type: "button",
                      label: "选择另一份文件",
                      action: "pick-file",
                    },
                    {
                      type: "text",
                      text: "原文不会自动截断、修改或保存。",
                    },
                  ],
                },
                {
                  type: "card",
                  title: "文件预览",
                  children: [
                    {
                      type: "text",
                      text: "space.txt",
                    },
                    {
                      type: "text",
                      text: "9 字符",
                    },
                    {
                      type: "text",
                      text: " 尝试了一件小事。",
                    },
                    {
                      type: "text",
                      text: "原文首尾含空白，不能原样导入；请先在文件中清理。",
                    },
                  ],
                },
              ],
            },
          },
        ],
        state: {
          selection: {
            name: "space.txt",
            characters: 9,
            preview: " 尝试了一件小事。",
            issue: "原文首尾含空白，不能原样导入；请先在文件中清理。",
            note: null,
          },
        },
      },
    },
  },
]);
