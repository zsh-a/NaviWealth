import { expect, open, test } from "nsh/test";

test("本机快捷支出：首次保存、同额提示、撤销和按日期补记", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    reducedMotion: true,
    clock: { time: Date.parse("2026-12-05T12:00:00Z") },
    storage: {},
    network: {},
    host: { params: { testMode: true } },
  });
  const quick = "id:extension-action-quick-expense";
  await app.waitFor(quick);
  await app.screenshot(".nsh/quick-first.png");
  await app.press(quick);
  await app.waitFor("label:金额");
  await app.type("label:金额", "36.50");
  await app.screenshot(".nsh/quick-form.png");
  await app.press("text:保存账目");
  await app.waitFor("text:已记下支出");
  await app.waitFor("id:today-spending");
  await app.screenshot(".nsh/quick-saved.png");
  await app.press(quick);
  await app.type("label:金额", "36.50");
  await app.press("text:保存账目");
  await app.waitFor("text:仍记为另一笔");
  await app.screenshot(".nsh/quick-duplicate.png");
  await app.press("text:仍记为另一笔");
  await app.waitFor("text:2 笔支出");
  await app.press("text:撤销");
  await app.waitFor("text:1 笔支出");
  await app.press("id:extension-action-all-today-records");
  await app.waitFor("id:record-day-navigation");
  await app.press("id:extension-action-open-calendar");
  await app.waitFor("id:date-2026-12-04");
  await app.press("id:date-2026-12-04");
  await app.waitFor(quick);
  await app.press(quick);
  await app.waitFor("task-sheet >> text:昨天");
  await app.type("label:金额", "18");
  await app.press("text:保存账目");
  await app.waitFor("id:extension-action-record-0");
  await app.screenshot(".nsh/quick-day.png");
  expect(app.shows("text:这一天还没有记录。")).toBe(false);
}, 120000);
