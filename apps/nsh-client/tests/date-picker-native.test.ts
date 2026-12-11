import { expect, open, test } from "nsh/test";

// NW_PREVIEW=meals,weights,finance NW_PREVIEW_ROUTE=records-jump nsh test --target linux tests/date-picker-native.test.ts
test("Shared native calendar choice and profile date confirmation", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("..", {
      locale: "zh-CN",
      width: colorScheme === "light" ? 390 : 360,
      height: colorScheme === "light" ? 844 : 640,
      colorScheme, reducedMotion: true, network: {},
      host: { params: { testMode: true } },
    });
    const snap = (scope: string) => app.screenshot(`.nsh/v5-date-picker-${colorScheme}-${scope}.png`);
    await app.waitFor("text:跳到日期");
    await app.press("text:昨天");
    await app.waitFor("text:/^选择 /");
    expect(app.shows("text:跳到日期")).toBe(true);
    expect(app.layout("task-actions >> text:/^选择 /")?.clipped).toBe(false);
    await snap("records");
    await app.press("text:/^选择 /");
    await app.waitFor("id:extension-action-clear-record-filters");
    await app.waitFor("id:native-records-overview");
    await snap("records-day");
    await app.press("id:extension-action-clear-record-filters");
    await app.press("text:Groceries");
    await app.press("task-sheet >> text:编辑");
    await app.press("task-sheet >> label:日期");
    await app.press("task-body-scroll >> text:昨天");
    await app.waitFor("task-actions >> text:/^选择 /");
    expect(app.layout("task-actions >> text:/^选择 /")?.clipped).toBe(false);
    await snap("finance");
    await app.press("task-header >> label:取消");
    await app.waitFor("text:保存账目");
    await app.press("task-header >> label:取消");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.press("label:今天");
    await app.press("label:设置");
    await app.press("label:/^身体资料与健康目标/");
    await app.press("label:选择出生日期");
    await app.waitFor("label:上一年");
    await app.press("label:上一年");
    const month = app.texts().find(t => /^\d{4}年\d+月$/.test(t));
    if (!month) throw new Error("Birth month was not shown");
    const [, year, number] = month.match(/^(\d{4})年(\d+)月$/)!;
    const chosen = `${year}-${number.padStart(2, "0")}-01`;
    await app.press(`id:date-${chosen}`);
    const confirm = `task-actions >> text:选择 ${year}年${number}月1日`;
    await app.waitFor(confirm);
    expect(app.layout(confirm)?.clipped).toBe(false);
    await snap("birth");
    await app.press(confirm);
    await app.waitFor("label:出生日期");
    expect(app.value("label:出生日期")).toBe(chosen);
  }
}, 120000);
