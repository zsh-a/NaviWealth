import { expect, open, test } from "nsh/test";

const time = Date.parse("2026-12-12T06:30:00Z");
const meals = [
  ["黑椒牛肉", 200, 247],
  ["香菇鸡肉", 220, 230],
  ["清蒸鲈鱼", 195, 160],
  ["番茄牛腩", 310, 250],
  ["照烧鸡腿", 240, 240],
  ["红烧排骨", 280, 310],
  ["香煎豆腐", 168, 210],
].map(([name, grams, kcal], i) => ({
  id: `meal-${i}`,
  day: new Date(time - i * 86400000).toISOString().slice(0, 10),
  logged_at_ms: time - i * 86400000 - 7200000,
  title: `${name}饭`,
  slot: "lunch",
  foods: [
    {
      id: 2 * i + 1,
      name: "米饭",
      grams: i === 5 ? 110 : 150,
      estimated_grams: 110,
      per_100g: { kcal: 100, protein: 2, carbs: 22, fat: 0.4 },
      source: { kind: "estimate" },
    },
    {
      id: 2 * i + 2,
      name,
      grams,
      per_100g: { kcal, protein: 15.5, carbs: 10, fat: 6 },
      source: { kind: "manual" },
    },
  ],
}));
const storage = {
  "fixture.finance": "personal",
  "fixture.meals": JSON.stringify({ version: 1, meals }),
};

test("个人目标与动态视图共用确认后的数据，离线切换周期并下钻", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "light",
    clock: { time },
    reducedMotion: true,
    network: {},
    storage,
    host: { params: { testMode: true } },
  });
  const tap = async (selector: string) => {
    await app.waitFor(selector);
    await app.press(selector);
  };
  await app.waitFor("id:today-goals");
  await app.screenshot(".nsh/personal-today.png");
  await tap("label:回顾");
  await tap("id:review-tools");
  await app.screenshot(".nsh/personal-review.png");
  await tap("id:review-goals");
  await app.waitFor("text:/还差 96 g/");
  await app.screenshot(".nsh/personal-goals.png");
  await tap("text:蛋白质");
  await tap("id:goal-edit");
  await app.waitFor("id:goal-value");
  await app.screenshot(".nsh/personal-editor.png");
  await app.clear("id:goal-value");
  await app.type("id:goal-value", "125");
  await tap("id:goal-save");
  await app.waitFor("text:/还差 91 g/");
  await app.screenshot(".nsh/personal-detail.png");
  await app.back();
  await app.back();
  await tap("id:review-tools");
  await tap("id:review-views");
  await tap("id:saved-view");
  await app.waitFor("id:view-progress >> text:/还差 91 g/");
  await app.screenshot(".nsh/personal-view.png");
  await tap("id:view-period");
  await tap("text:本月");
  await app.waitFor("id:save-live-view");
  expect(app.shows("id:view-trend")).toBe(true);
  await tap("id:view-day");
  await app.waitFor("text:黑椒牛肉饭");
}, 120000);

test("资产配置和个人目标共用一份权重", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "dark",
    reducedMotion: true,
    clock: { time },
    network: {},
    storage: { "fixture.finance": "investment-bars" },
    host: { params: { testMode: true } },
  });
  const tap = async (id: string) => {
    await app.waitFor(id);
    await app.press(id);
  };
  await tap("label:资产");
  await tap("id:extension-action-hero-full-history");
  await tap("id:extension-control-analysis-allocation");
  await tap("id:extension-action-history-more");
  await tap("id:extension-action-target-edit");
  await app.waitFor("id:target-cn_a");
  expect(app.accessibility("id:extension-action-target-save")?.disabled).toBe(true);
  await app.type("id:target-cn_a", "80");
  app.onDialog((dialog) => {
    expect(dialog.title).toBe("放弃未保存的修改？");
    return "继续编辑";
  });
  await tap("id:extension-action-close-targets");
  await app.waitFor("text:剩余可分配 20%");
  await app.type("id:target-us_stock", "20");
  await tap("id:extension-action-target-save");
  await app.waitFor("text:/目标 80%/");
  await app.back();
  await tap("label:回顾");
  await tap("id:review-tools");
  await tap("id:review-goals");
  await app.waitFor("text:/目标 80%/");
  await app.screenshot(".nsh/personal-dark.png");
  await tap("text:/A 股 · 资产占比/");
  await tap("id:goal-edit");
  await app.waitFor("id:goal-value");
  await app.screenshot(".nsh/personal-dark-editor.png");
  await app.clear("id:goal-value");
  await app.type("id:goal-value", "76.5");
  await tap("id:goal-save");
  await app.waitFor("text:/目标 76.5%/");
  await app.back();
  await app.back();
  await tap("label:资产");
  await tap("id:extension-action-hero-full-history");
  await tap("id:extension-control-analysis-allocation");
  await app.waitFor("text:/目标 76.5%/");
  await app.screenshot(".nsh/personal-assets.png");
  await tap("id:extension-action-history-more");
  await tap("id:extension-action-target-edit");
  await app.waitFor("id:target-cn_a");
  expect(app.accessibility("id:extension-action-target-save")?.disabled).toBe(true);
  await app.clear("id:target-cn_a");
  app.onDialog(() => "放弃");
  await app.back();
  await app.waitFor("id:targets", { state: "gone" });
  await app.waitFor("text:/目标 76.5%/");
}, 120000);

test("核对六次午餐修正，忽略建议不改动已记录的餐费", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "dark",
    clock: { time },
    reducedMotion: true,
    network: {},
    storage,
    host: { params: { testMode: true } },
  });
  const tap = async (selector: string) => {
    await app.waitFor(selector);
    await app.press(selector);
  };
  await app.waitFor("id:today-view");
  await app.waitFor("text:/60.00/");
  await app.screenshot(".nsh/personal-tour-today.png");
  await tap("label:记录");
  await app.waitFor("text:黑椒牛肉饭");
  await app.screenshot(".nsh/personal-tour-records.png");
  await tap("label:资产");
  await app.waitFor("id:extension-action-hero-full-history");
  await app.screenshot(".nsh/personal-tour-assets.png");
  await tap("label:回顾");
  await app.waitFor("id:review-presented-period");
  await tap("label:较近一期");
  await app.waitFor("text:/334.00/");
  await app.screenshot(".nsh/personal-tour-review.png");
  await tap("id:review-tools");
  await tap("id:review-insights");
  await app.waitFor("id:portion-suggestion");
  await app.screenshot(".nsh/personal-suggestion.png");
  await tap("id:review-portion");
  await app.waitFor("id:save-portion-memory");
  await app.screenshot(".nsh/personal-samples.png");
  await app.back();
  await tap("id:ignore-portion");
  await app.waitFor("id:portion-suggestion", { state: "gone" });
  await app.back();
  await tap("id:review-tools");
  await tap("id:review-goals");
  await app.waitFor("text:/155.00/");
}, 120000);

test("午餐草稿预览保存后的蛋白质，推断的账户仍需核对", async () => {
  const id = "0123456789abcdef0123456789abcdef";
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "dark",
    clock: { time },
    reducedMotion: true,
    network: {},
    storage: {
      "fixture.finance": "lunch-draft",
      "fixture.settings": JSON.stringify({
        active_model: id,
        models: [
          {
            id,
            name: "演示",
            account: {
              provider: "open_ai_compatible",
              base_url: "http://localhost:8080/v1",
              model: "demo",
            },
          },
        ],
      }),
    },
    host: { params: { testMode: true } },
  });
  await app.waitFor("label:使用此账户 · 日常钱包");
  await app.waitFor("text:/保存后.*32 g.*130 g/");
  if (app.shows("text:回到最新")) await app.press("text:回到最新");
  await app.waitFor("text:回到最新", { state: "gone" });
  await app.screenshot(".nsh/personal-tour-assistant.png");
  await app.press("label:使用此账户 · 日常钱包");
  await app.waitFor("text:/^确认保存/");
  await app.press("text:/^确认保存/");
  await app.waitFor("text:已保存 2 条记录");
  await app.back();
  await app.press("label:回顾");
  await app.waitFor("id:review-tools");
  await app.press("id:review-tools");
  await app.press("id:review-goals");
  await app.waitFor("text:/32 g · 还差 98 g/");
}, 90000);

test("从身体详情发起新增时，取消和保存都回到原周期", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "light",
    clock: { time },
    reducedMotion: true,
    network: {},
    storage: { "fixture.meals": storage["fixture.meals"] },
    host: { params: { testMode: true } },
  });
  const tap = async (id: string) => {
    await app.waitFor(id);
    await app.press(id);
  };
  await tap("label:回顾");
  await tap("label:较近一期");
  await tap("id:extension-action-open-intake");
  await tap("id:review-metric-goal");
  await app.waitFor("id:goal-save");
  expect(app.accessibility("id:goal-save")?.disabled).toBe(true);
  await tap("id:goal-metric");
  await app.waitFor("id:goal-measure-search");
  await app.type("id:goal-measure-search", "蛋白");
  await app.waitFor("task-sheet >> text:蛋白质");
  expect(app.shows("task-sheet >> text:资产占比")).toBe(false);
  await tap("task-sheet >> text:蛋白质");
  await app.waitFor("id:goal-value");
  expect(app.accessibility("id:goal-save")?.disabled).toBe(true);
  await app.back();
  await app.waitFor("id:goal-save", { state: "gone" });
  await app.waitFor("id:native-review-body");
  expect(app.shows("text:我的目标")).toBe(false);
  await tap("id:review-metric-goal");
  await app.waitFor("id:goal-value");
  await app.type("id:goal-value", "120");
  await tap("id:goal-save");
  await app.waitFor("id:goal-save", { state: "gone" });
  await app.waitFor("id:native-review-body");
  await tap("id:review-metric-goal");
  await app.waitFor("text:/还差 86 g/");
  await app.back();
  await app.waitFor("id:native-review-body");
  await app.waitFor("text:732 kcal/日");
}, 120000);
