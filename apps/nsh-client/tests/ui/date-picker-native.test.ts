import { expect, open, test } from "nsh/test";

// NW_PREVIEW=meals,weights,finance NW_PREVIEW_ROUTE=records-jump nsh test --target linux tests/ui/date-picker-native.test.ts
test("Shared native calendar choice and profile date confirmation", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("../..", {
      locale: "zh-CN",
      clock: { time: Date.parse("2026-12-24T12:00:00Z") },
      width: colorScheme === "light" ? 390 : 360,
      height: colorScheme === "light" ? 844 : 640,
      colorScheme, reducedMotion: true, network: {},
      host: { params: { testMode: true } },
    });
    const snap = (scope: string) => app.screenshot(`.nsh/date-picker-${colorScheme}-${scope}.png`);
    await app.waitFor("text:跳到日期");
    expect(app.shows("text:/^选择 /")).toBe(false);
    await snap("records");
    await app.press("text:昨天");
    await app.waitFor("id:extension-action-clear-record-filters");
    await app.waitFor("id:native-records-overview");
    await snap("records-day");
    await app.press("id:extension-action-clear-record-filters");
    await app.press("text:Groceries");
    await app.press("id:record-edit");
    await app.press("task-sheet >> label:日期");
    await app.press("task-body-scroll >> text:昨天");
    await app.waitFor("task-actions >> text:/^选择 /");
    expect(app.layout("task-actions >> text:/^选择 /")?.clipped).toBe(false);
    await snap("finance");
    // Back pops one level at a time: date, editor, then the original receipt.
    await app.press("task-header >> label:返回");
    await app.waitFor("text:保存账目");
    await app.press("task-header >> label:返回");
    await app.waitFor("id:record-edit");
    await app.press("task-header >> label:关闭");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.press("label:今天");
    await app.press("label:设置");
    await app.press("label:/^身体资料与健康目标/");
    // The weights preview seeds an existing profile. Opening the picker
    // starts on that exact day, and closing it leaves the value intact.
    await app.waitFor("label:出生日期");
    const existing = app.value("label:出生日期");
    await app.press("label:选择出生日期");
    await app.waitFor(`id:date-${existing}`);
    expect(app.accessibility(`id:date-${existing}`)?.selected).toBe(true);
    await app.press("task-header >> label:关闭");
    await app.waitFor("task-sheet", { state: "gone" });
    expect(app.value("label:出生日期")).toBe(existing);
    // An empty birthday opens directly at the last eligible year.
    await app.clear("label:出生日期");
    await app.press("label:选择出生日期");
    await app.waitFor("id:year-2021");
    await app.press("id:year-2020");
    await app.waitFor("id:month-2020-02");
    await app.press("id:month-2020-02");
    const chosen = "2020-02-29";
    await app.press(`id:date-${chosen}`);
    const confirm = "task-actions >> text:选择 2020年2月29日";
    await app.waitFor(confirm);
    expect(app.layout(confirm)?.clipped).toBe(false);
    await snap("birth");
    await app.press(confirm);
    await app.waitFor("task-sheet", { state: "gone" });
    await app.waitFor("label:出生日期");
    expect(app.value("label:出生日期")).toBe(chosen);
  }
}, 120000);
