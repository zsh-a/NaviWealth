import { expect, open, test } from "nsh/test";

test("A meal draft can reuse one of two same-amount purchases", async () => {
  const app = await open("../..", {
    locale: "en-US",
    colorScheme: "light",
    reducedMotion: true,
    network: {},
    storage: { "fixture.finance": "meal-payment" },
    host: { params: { testMode: true } },
  });
  const choose = "text:Link a payment · 1 diner";
  await app.waitFor(choose);
  await app.waitFor("text:585 kcal");
  await app.press("text:Portion calculation");
  await app.waitFor("text:Use original estimate");
  await app.screenshot(".nsh/portion-basis.png");
  await app.press("text:Use original estimate");
  await app.waitFor("text:195 kcal");
  expect(app.shows("text:Portion calculation")).toBe(false);
  expect(app.shows("text:Prepared 1 record")).toBe(false);
  await app.press("id:draft-options");
  await app.waitFor("id:draft-edit");
  await app.waitFor("id:draft-discard");
  await app.screenshot(".nsh/draft-options.png");
  // These menus are popovers. Back pops the screen on desktop.
  await app.press("id:draft-options");
  await app.waitFor("id:draft-discard", { state: "gone" });
  await app.waitFor(choose);
  expect(app.shows("text:Remove payment link")).toBe(false);
  await app.press(choose);
  await app.waitFor("text:/Company canteen/");
  await app.screenshot(".nsh/meal-payment-options.png");
  await app.press("text:/Company canteen/");
  await app.waitFor("text:Remove payment link");
  await app.screenshot(".nsh/meal-payment-linked.png");
  await app.press("text:Remove payment link");
  await app.waitFor(choose);
  await app.press(choose);
  await app.press("text:/Coffee shop/");
  await app.waitFor("text:Remove payment link");
  await app.press("text:Confirm and save");
  await app.waitFor("Saved 1 record");
  await app.back();
  await app.waitFor("label:Records");
  await app.press("label:Records");
  await app.waitFor("text:Rice");
  await app.waitFor("text:Company canteen");
  await app.waitFor("text:Coffee shop", { state: "gone" });
  expect(app.shows("text:195 kcal")).toBe(true);
  await app.screenshot(".nsh/records-linked.png");
  await app.press("label:Record type: Transaction");
  await app.waitFor("text:Coffee shop");
  expect(app.shows("text:Rice")).toBe(false);
  await app.press("label:Record type: Meal");
  await app.waitFor("text:Rice");
  expect(app.shows("text:Coffee shop")).toBe(false);
  await app.press("id:extension-action-toggle-filters");
  await app.press("id:extension-action-toggle-record-period");
  await app.waitFor("id:extension-action-period-7");
  await app.screenshot(".nsh/records-filters-compact.png");
  await app.press("id:extension-action-period-7");
  await app.press("id:extension-action-apply-filters");
  await app.waitFor("text:Rice");
  await app.press("id:extension-action-clear-record-filters");
  await app.press("label:Record type: All");
  await app.press("id:extension-action-record-tools");
  await app.waitFor("id:extension-action-log-weight");
  await app.screenshot(".nsh/records-tools.png");
  await app.press("id:extension-action-record-tools");
  await app.waitFor("id:extension-action-log-weight", { state: "gone" });
  await app.press("id:extension-action-toggle-filters");
  await app.waitFor("id:extension-action-toggle-record-period");
  await app.press("id:extension-action-toggle-record-period");
  await app.waitFor("id:filter-account");
  await app.type("id:filter-account", "wallet");
  await app.type("id:filter-min", "18.01");
  await app.type("id:filter-max", "18");
  await app.waitFor("text:/^Use up to two decimal/");
  await app.clear("id:filter-min");
  await app.type("id:filter-min", "18");
  await app.waitFor("text:Show records (2)");
  await app.screenshot(".nsh/records-filters.png");
  await app.press("id:extension-action-apply-filters");
  await app.waitFor("text:Coffee shop");
  await app.waitFor("text:Company canteen");
  await app.waitFor("id:extension-action-clear-record-filters");
  await app.waitFor("text:CNY 18.00");
  await app.screenshot(".nsh/records-filtered.png");
  await app.press("id:extension-action-remove-account");
  await app.waitFor("text:Account · wallet", { state: "gone" });
  await app.press("id:extension-action-clear-record-filters");
  await app.press("label:Record type: All");
  await app.waitFor("text:Rice");
  await app.waitFor("text:Coffee shop", { state: "gone" });
}, 120000);
