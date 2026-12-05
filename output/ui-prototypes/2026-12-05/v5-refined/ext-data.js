// Extension platform fixtures: registry, extension-owned data and the AI-drafted proposal.
// In the product an extension is a package (manifest + sandboxed JS + declarative views); the prototype
// models the manifest as data and the sandboxed script as a pure function over host-provided inputs.
const NXData = (() => {
  'use strict';
  const permission = (id, label, detail, opts = {}) => ({ id, label, detail, granted: true, required: false, ...opts });

  const extensions = [
    {
      id: 'events', name: '通用事件', icon: 'puzzle', version: '1.0.0', publisher: 'NaviWealth 官方', source: '内置',
      enabled: true, description: '自定义事件类型，一点即记；在记录里按时间回看，在回顾里看频率与关联。',
      mounts: ['记录类型', '今日快捷记录', '回顾区块', '记录详情操作', 'AI 工具'],
      permissions: [
        permission('storage', '自有数据空间', '事件类型与事件 · 约 3 KB', { required: true }),
        permission('read-health', '读取健康摘要', '睡眠与 Garmin · 限定近 30 天'),
        permission('ai', '调用模型', '通过你的模型账户 · 计入任务预算 · 仅在你点击时')
      ],
      versions: [{ v: '1.0.0', date: '12月1日', note: '首个版本' }],
      storageKb: 3
    },
    {
      id: 'caffeine', name: '咖啡因估算', icon: 'coffee', version: '1.2.0', publisher: '由 AI 生成', source: 'AI 生成 · 12月3日',
      enabled: true, description: '按「咖啡」事件估算今日咖啡因，接近你设定的上限时提醒（只在打开今日时计算）。',
      mounts: ['今日卡片', 'AI 工具'], requires: 'events',
      permissions: [
        permission('storage', '自有数据空间', '每日上限设置 · <1 KB', { required: true }),
        permission('read-events', '读取「咖啡」事件', '仅今日，来自「通用事件」')
      ],
      settings: { limitMg: 250, mgPerCup: 95 },
      versions: [
        { v: '1.2.0', date: '12月4日', note: '对话修改：上限从 300 mg 改为 250 mg' },
        { v: '1.1.0', date: '12月3日', note: '对话修改：下午 4 点后给出提示' },
        { v: '1.0.0', date: '12月3日', note: 'AI 生成' }
      ],
      storageKb: 1
    }
  ];

  // Event kinds owned by the "events" extension. Value types are deliberately few.
  const kinds = [
    { id: 'coffee', ext: 'events', name: '咖啡', icon: 'coffee', value: { type: 'quantity', unit: '杯', step: 1 }, pinned: true },
    { id: 'headache', ext: 'events', name: '头疼', icon: 'pulse', value: { type: 'scale', max: 5 }, pinned: true },
    { id: 'haircut', ext: 'events', name: '理发', icon: 'scissors', value: { type: 'none' }, pinned: false }
  ];

  const events = [
    { id: 'ev-1', kind: 'coffee', day: '2026-12-05', time: '14:10', value: 1 },
    { id: 'ev-2', kind: 'coffee', day: '2026-12-05', time: '09:20', value: 1 },
    { id: 'ev-3', kind: 'headache', day: '2026-12-04', time: '16:30', value: 3, note: '下午盯屏幕时间长' },
    { id: 'ev-4', kind: 'coffee', day: '2026-12-04', time: '08:40', value: 2 },
    { id: 'ev-5', kind: 'haircut', day: '2026-12-03', time: '18:30' },
    { id: 'ev-6', kind: 'coffee', day: '2026-12-03', time: '09:00', value: 1 }
  ];

  // Review fixtures (week 11/23–29 and November). Sleep is the night before each day, in minutes.
  const reviewWeek = {
    days: ['一', '二', '三', '四', '五', '六', '日'],
    counts: { coffee: [2, 1, 2, 1, 1, 0, 2], headache: [0, 1, 0, 0, 1, 0, 0] },
    prev: { coffee: 12, headache: 3 },
    sleepBefore: [452, 381, 470, 455, 380, 505, 462]
  };
  const reviewMonth = { counts: { coffee: 41, headache: 6, haircut: 1 }, prev: { coffee: 47, headache: 7, haircut: 0 } };

  const audit = [
    { time: '12月5日 14:10', ext: 'events', text: '记录事件 · 咖啡 +1 杯（今日快捷记录）' },
    { time: '12月5日 09:20', ext: 'events', text: '记录事件 · 咖啡 +1 杯（今日快捷记录）' },
    { time: '12月5日 09:20', ext: 'caffeine', text: '读取今日「咖啡」事件 · 1 条' },
    { time: '12月4日 21:05', ext: 'events', text: 'AI 复盘 · 读取睡眠摘要 3 天 · 1 次模型请求' }
  ];

  // What the assistant drafts for "帮我做一个补剂打卡扩展…". Shown as code in the proposal card.
  const proposal = {
    id: 'supplements', name: '补剂打卡', icon: 'pill', version: '1.0.0', publisher: '由 AI 生成', source: 'AI 生成 · 今天',
    description: '每天勾选维生素 D 与鱼油，回顾里看本周漏吃了几次。',
    mounts: ['记录类型', '今日快捷记录', '回顾区块'],
    permissions: [
      permission('storage', '自有数据空间', '补剂类型与打卡记录', { required: true }),
      permission('write-events', '写入打卡记录', '一点即记，可撤销；不触及账本与健康数据', { required: true })
    ],
    noAccess: ['财务数据', '健康数据', '网络', '模型调用'],
    kinds: [
      { id: 'vitd', ext: 'supplements', name: '维生素D', icon: 'pill', value: { type: 'none' }, pinned: true },
      { id: 'fishoil', ext: 'supplements', name: '鱼油', icon: 'pill', value: { type: 'none' }, pinned: true }
    ],
    sample: { vitd: [1, 1, 1, 0, 1, 1, 1], fishoil: [1, 0, 1, 1, 0, 1, 1] },
    manifest: `{
  "id": "supplements",
  "name": "补剂打卡",
  "version": "1.0.0",
  "permissions": ["storage", "write-events"],
  "contributes": {
    "recordKinds": [
      { "id": "vitd", "name": "维生素D", "value": "none" },
      { "id": "fishoil", "name": "鱼油", "value": "none" }
    ],
    "todayQuickLog": ["vitd", "fishoil"],
    "reviewSection": "weeklyAdherence"
  }
}`,
    script: `export function weeklyAdherence({ events, week }) {
  const kinds = ["vitd", "fishoil"];
  return {
    type: "card", title: "补剂 · 本周",
    children: kinds.map((k) => ({
      type: "dots", label: name(k),
      values: week.days.map((d) => events.some((e) => e.kind === k && e.day === d)),
      summary: \`\${taken(k)}/7\`
    }))
  };
}`,
    installed: false
  };

  return { extensions, kinds, events, reviewWeek, reviewMonth, audit, proposal };
})();
