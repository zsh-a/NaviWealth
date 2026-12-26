import { expect, open, test } from "nsh/test";
import { choosePeriod } from "./review-flow";

const time = Date.parse("2026-12-05T12:00:00Z");
const meals = ["午间牛肉面", "昨天的早餐"].map((title, i) => ({
  id: `dining-${i}`,
  day: i === 0 ? "2026-12-05" : "2026-12-04",
  logged_at_ms: time - i * 86400000,
  title,
  slot: i === 0 ? "lunch" : "breakfast",
  foods: [
    {
      id: i + 1,
      name: title,
      grams: i === 0 ? 300 : 150,
      per_100g: { kcal: 200, protein: 10, carbs: 30, fat: 4 },
      source: { kind: "manual" },
    },
  ],
}));

test("未关联时可集中核对，每一笔需要明确确认", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "light",
    reducedMotion: true,
    clock: { time },
    storage: {
      "fixture.meals": JSON.stringify({ version: 1, meals }),
      "fixture.finance": "meal-payment",
    },
    network: {},
    host: { params: { testMode: true } },
  });
  const tap = async (s: string) => {
    await app.waitFor(s);
    await app.press(s);
  };
  await app.waitFor("text:585 kcal");
  await app.back();
  await tap("label:回顾");
  await choosePeriod(app, "本周");
  await app.waitFor("text:1 餐待关联");
  expect(app.shows("text:我的餐费 · ¥0.00")).toBe(false);
  await tap("id:extension-action-review-dining");
  await app.waitFor("id:dining-review-queue");
  expect(app.shows("task-sheet >> text:昨天的早餐")).toBe(false);
  await tap("task-sheet >> text:午间牛肉面");
  await app.waitFor("task-sheet >> text:Coffee shop");
  await tap("task-sheet >> text:Company canteen");
  await tap("task-sheet >> text:取消");
  await tap("task-sheet >> text:午间牛肉面");
  await tap("task-sheet >> text:Company canteen");
  await tap("task-sheet >> text:确认关联");
  await app.waitFor("task-sheet >> text:暂无其他待核对的餐费");
  await tap("task-sheet >> label:关闭");
  await app.waitFor("text:已关联 1/2 餐 · 每餐 ¥18.00");
  expect(app.shows("id:extension-action-review-dining")).toBe(false);
}, 120000);

test("分摊付款不新增支出，按用餐日回顾并返回餐食解除关联", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "light",
    reducedMotion: true,
    clock: { time },
    storage: { "fixture.meals": JSON.stringify({ version: 1, meals }) },
    network: {},
    host: { params: { testMode: true } },
  });
  const tap = async (selector: string) => {
    await app.waitFor(selector);
    await app.press(selector);
  };
  const sheet = (title: string) => tap(`task-sheet >> text:${title}`);
  const close = async () => {
    await tap("task-sheet >> label:关闭");
    await app.waitFor("task-sheet", { state: "gone" });
  };
  await tap("id:extension-action-quick-expense");
  await app.waitFor("label:金额");
  await app.type("label:金额", "52.50");
  await sheet("保存账目");
  await app.waitFor("text:已记下支出");
  // The saved expense joins the list before a row is pressed.
  await app.waitFor("id:extension-action-previous-record");
  await tap("text:午间牛肉面");
  expect(app.shows("task-sheet >> text:确认全天已记全")).toBe(false);
  await app.waitFor("task-sheet >> text:营养构成");
  expect(app.shows("task-sheet >> text:删除这餐")).toBe(false);
  await app.screenshot(".nsh/meal-clean.png");
  await tap("id:record-more");
  await app.waitFor("task-sheet >> text:删除这餐");
  await app.screenshot(".nsh/meal-more.png");
  await sheet("关联付款");
  await tap("task-sheet >> label:前一天");
  await app.waitFor("task-sheet >> text:当天没有可关联的付款。");
  await tap("task-sheet >> label:后一天");
  await sheet("关联这笔付款");
  await tap("task-sheet >> label:增加一人");
  await sheet("这笔是外卖");
  await app.waitFor("task-sheet >> text:/.*本餐 ¥26.25/");
  await app.screenshot(".nsh/dining-split.png");
  await sheet("确认关联");
  await app.waitFor("task-sheet >> text:已关联付款");
  await app.waitFor("task-sheet >> text:外卖 · 2 人 · 本餐分摊 ¥26.25");
  await app.screenshot(".nsh/dining-linked.png");
  await close();
  await app.waitFor("text:1 笔支出");
  await tap("label:回顾");
  await choosePeriod(app, "本周");
  await tap("id:extension-action-show-intake");
  await app.waitFor("id:review-metric-intake >> text:450 kcal");
  await tap("id:extension-action-dining");
  await app.waitFor("text:已关联 1/2 餐 · 每餐 ¥26.25");
  await app.waitFor("text:其中：标为外卖");
  const day = "id:extension-action-dining-2026-12-05";
  await app.waitFor(day);
  const row = app.layout(day)!;
  const dock = app.layout("id:floating-dock-bar")!;
  if (row.y + row.height > dock.y) {
    await app.scroll("id:pane-review", row.y + row.height - dock.y + 90);
  }
  expect(app.layout(day)!.y + row.height).toBeLessThan(dock.y);
  await app.screenshot(".nsh/dining-review.png");
  await tap(day);
  await tap("text:午间牛肉面");
  await tap("id:record-more");
  await sheet("分摊或解除关联");
  await sheet("解除关联");
  await app.waitFor("task-sheet >> text:营养构成");
  expect(app.shows("task-sheet >> text:已关联付款")).toBe(false);
  await close();
  await app.back();
  await app.waitFor("id:extension-action-dining", { state: "gone" });
  await tap("id:extension-action-open-intake");
  await app.waitFor("text:三餐 0 天 · 部分 2 天 · 未记 4 天");
  await app.screenshot(".nsh/dining-coverage.png");
}, 120000);

test("补记餐食按发生时间展示，详情与时间线一致", async () => {
  const meal = { ...meals[0], logged_at_ms: time + 86400000, occurrence: { At: "12:35:00" } };
  const app = await open("../..", {
    locale: "zh-CN",
    reducedMotion: true,
    clock: { time },
    storage: { "fixture.meals": JSON.stringify({ version: 1, meals: [meal] }) },
    network: {},
    host: { params: { testMode: true } },
  });
  await app.waitFor("label:记录");
  await app.press("label:记录");
  await app.waitFor("text:12:35");
  await app.press("text:午间牛肉面");
  await app.waitFor("task-sheet >> text:/.*12:35.*/");
  await app.screenshot(".nsh/meal-occurrence.png");
});

test("记录多图按顺序浏览，编辑后刷新预览", async () => {
  const photos = {
    "dining-0": [
      [181, 104, 69],
      [79, 148, 120],
      [85, 117, 164],
      [182, 153, 81],
      [131, 91, 135],
    ],
  };
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "light",
    reducedMotion: true,
    clock: { time },
    storage: { "fixture.meals": JSON.stringify({ meals, photos }) },
    network: {},
    host: { params: { testMode: true } },
  });
  const tap = async (selector: string) => {
    await app.waitFor(selector);
    await app.press(selector);
  };
  await tap("label:记录");
  await app.waitFor("text:+2");
  await app.waitFor("id:extension-record-photo");
  await app.screenshot(".nsh/record-multi.png");
  await tap("label:照片 3/5");
  await app.waitFor("text:3 / 5");
  await tap("label:下一张");
  await app.waitFor("text:4 / 5");
  await app.screenshot(".nsh/record-viewer.png");
  await app.drag("id:record-viewer", { x: -135, y: 0 });
  await app.waitFor("text:5 / 5");
  await tap("id:record-viewer >> label:关闭");
  await tap("text:午间牛肉面");
  await app.waitFor("task-sheet >> label:照片 5/5");
  await tap("task-sheet >> label:编辑照片");
  await app.screenshot(".nsh/record-edit.png");
  const first = "task-sheet >> label:照片 1/5";
  let removeAt = 1;
  try {
    await app.drag(first, "task-sheet >> label:照片 2/5", { hold: 650 });
    await app.screenshot(".nsh/record-dragged.png");
  } catch (error) {
    // Linux lacks press-and-drag. Remove the same original cover without moving it.
    if (!String(error).includes("test agent does not support a custom hold")) throw error;
    removeAt = 0;
  }
  await tap(`task-sheet >> label:移除照片 >> nth=${removeAt}`);
  await tap("task-sheet >> text:保存");
  await app.waitFor("task-sheet >> label:照片 4/4");
  await tap("task-sheet >> label:关闭");
  await app.waitFor("text:+1");
  await app.screenshot(".nsh/record-reordered.png");
  await tap("text:昨天的早餐");
  await tap("id:record-more");
  await tap("id:record-menu >> text:添加照片");
  await tap("task-sheet >> label:图片库");
  await tap("label:照片 1");
  await tap("label:照片 2");
  await app.screenshot(".nsh/record-library.png");
  await tap("text:添加 (2)");
  await app.waitFor("task-sheet >> label:照片 2/2");
  await tap("task-sheet >> text:保存");
  await tap("task-sheet >> label:关闭");
  await app.waitFor("label:照片 2/2");
}, 120000);
