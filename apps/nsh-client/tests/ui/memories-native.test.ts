import { expect, open, test } from "nsh/test";

for (const colorScheme of ["light", "dark"] as const) {
  test(`Saved memories in Chinese: ${colorScheme}`, async () => {
    const app = await open("../..", {
      locale: "zh-CN",
      colorScheme,
      reducedMotion: true,
      network: {},
      host: { params: { testMode: true } },
    });
    const snap = (name: string) => app.screenshot(`.nsh/memories-${colorScheme}-${name}.png`);
    await app.waitFor("label:设置");
    await app.press("label:设置");
    await app.waitFor("label:/^已保存的记忆/");
    await app.press("label:/^已保存的记忆/");
    await app.waitFor("text:记忆");
    await snap("empty");
    for (const fact of [
      "我住在杭州，工作日去滨江上班。",
      "每周三和周六游泳。",
      "早餐喝无糖咖啡。",
      "工资在每月 10 日到账。",
      "每月餐饮预算是 1800 元。",
      "回答时先说结论，再给出原因。",
    ]) {
      await app.press(app.shows("text:添加记忆") ? "text:添加记忆" : "label:添加记忆");
      await app.waitFor("label:记忆内容");
      await app.type("label:记忆内容", fact);
      await app.press("text:保存记忆");
      await app.waitFor("task-sheet", { state: "gone" });
      await app.waitFor("text:" + fact);
    }
    await app.press("text:回答时先说结论，再给出原因。");
    await app.waitFor("task-sheet >> text:个人偏好");
    await app.press("task-sheet >> text:个人偏好");
    await app.waitFor("task-sheet >> text:2 个版本");
    await app.press("task-header >> label:关闭");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.waitFor("text:个人偏好");
    await app.waitFor("text:财务");
    await app.waitFor("text:健康与生活");
    await snap("list");
    await app.press("label:搜索记忆");
    await app.type("id:memory-search", "早餐");
    await app.waitFor("text:早餐喝无糖咖啡。");
    expect(app.shows("text:工资在每月 10 日到账。")).toBe(false);
    await snap("search");
    await app.press("label:清空搜索");
    await app.press("label:返回");
    await app.waitFor("id:memory-search", { state: "gone" });
    await app.press("text:每月餐饮预算是 1800 元。");
    await app.waitFor("text:编辑记忆");
    await snap("detail");
    await app.press("text:编辑记忆");
    await app.waitFor("label:记忆内容");
    await snap("edit");
    await app.clear("label:记忆内容");
    await app.type("label:记忆内容", "每月餐饮预算是 2200 元。");
    await app.press("text:保存记忆");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.press("text:每月餐饮预算是 2200 元。");
    await app.waitFor("text:记忆历史");
    await app.press("text:记忆历史");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.waitFor("text:恢复此版本");
    await snap("history");
    await app.press("label:按日期查询");
    await app.waitFor("task-body-scroll >> text:今天");
    await app.press("task-body-scroll >> text:今天");
    await app.waitFor("task-actions >> text:/^选择 /");
    await app.press("task-actions >> text:/^选择 /");
    await app.waitFor("text:显示所有版本");
    expect(app.shows("text:恢复此版本")).toBe(false);
    await app.press("text:显示所有版本");
    await app.waitFor("text:恢复此版本");
  }, 120000);
}
