import { expect, open, test } from "nsh/test";
import type { App } from "nsh/test";

async function reveal(app: App, selector: string, distance: number) {
  try {
    await app.scroll(selector, distance);
  } catch (error) {
    if (!String(error).includes("cannot scroll by")) throw error;
  }
}

// nsh test --target android tests/ui/subscription-scopes-native.test.ts
// Subscription contributions against actual synthetic ledger values.
for (const colorScheme of ["light", "dark"] as const) {
  test(`Subscription contributions and owner dismissal: ${colorScheme}`, async () => {
    const app = await open("../..", {
      locale: "en-US",
      colorScheme,
      reducedMotion: true,
      storage: { "fixture.finance": "plans" },
      network: {},
      host: { params: { testMode: true } },
    });
    const snap = (name: string) => app.screenshot(`.nsh/scoped-${colorScheme}-${name}.png`);
    await app.waitFor("text:Pending: 2");
    await reveal(app, "text:Recurring payments", colorScheme === "light" ? 380 : 620);
    await app.press("id:extension-action-subscription-page");
    await app.waitFor("text:Plans");
    await snap("pending");
    await app.press("text:Renewal service");
    await app.waitFor("id:extension-action-save-plan");
    await snap("confirm");
    const due = "id:extension-action-bill-date";
    await app.waitFor(due);
    const previous = app.accessibility(due)?.label;
    if (app.layout(due)?.clipped) await reveal(app, due, 240);
    await app.press(due);
    await app.waitFor("id:extension-action-confirm-bill-date");
    expect(app.shows("task-sheet")).toBe(false);
    expect(app.shows("id:plan-editor >> text:Yesterday")).toBe(false);
    await app.press("id:plan-editor >> text:Tomorrow");
    await app.back();
    await app.waitFor(due);
    expect(app.accessibility(due)?.label).toBe(previous);
    await app.press("id:extension-action-reserve-yes");
    app.onDialog((dialog) => {
      expect(dialog.title).toBe("Discard unsaved changes?");
      return "Keep editing";
    });
    await app.press("id:extension-action-close-plan-editor");
    await app.waitFor("id:plan-editor");
    await app.press("id:extension-action-save-plan");
    await app.waitFor("id:plan-editor", { state: "gone" });
    await app.waitFor("text:¥32.00");
    await app.press("id:extension-action-plans-pending");
    await app.press("text:Other subscription");
    await app.waitFor("id:extension-action-save-plan");
    await app.press("id:extension-action-save-plan");
    await app.waitFor("id:plan-editor", { state: "gone" });
    await app.waitFor("text:¥44.00");
    await app.back();
    await app.waitFor("id:extension-action-subscription-page", { state: "gone" });
    // The two prior charges and today's lunch leave -¥95.50 on this card.
    const shortage = "text:Renewal service · ¥127.50 short";
    await app.waitFor(shortage);
    expect(app.shows("text:Renewal service due in 2 days")).toBe(false);
    // Two purchases alone give Other card a negative movement, not a known balance.
    expect(app.shows("text:Other subscription due in 3 days")).toBe(false);
    await reveal(app, shortage, -620);
    await snap("suggestion");
    await app.press("id:today-attention-more");
    await app.waitFor("id:today-task-list >> text:Other subscription due in 3 days");
    expect(app.shows("text:/^Other subscription · .*short/")).toBe(false);
    await snap("tasks");
    await app.press("task-sheet >> " + shortage);
    await app.waitFor("id:payment-reminder");
    await app.waitFor("text:Renewal service");
    expect(app.shows("text:Other subscription")).toBe(false);
    await snap("reminder");
    await app.press("id:extension-action-subscription-page");
    await app.waitFor("text:Plans");
    await app.press("id:extension-toolbar-settings");
    await app.waitFor("id:payment-settings");
    await app.press("id:extension-action-pin-today");
    await app.back();
    await app.waitFor("id:payment-settings", { state: "gone" });
    await app.back();
    await app.waitFor("id:payment-reminder");
    await app.back();
    await app.waitFor("text:¥44.00");
    await app.waitFor(shortage);
    await app.press("id:today-attention-more");
    await app.waitFor("id:today-task-list");
    await app.press("task-sheet >> label:Dismiss >> nth=0");
    await app.waitFor(shortage, { state: "gone" });
    await app.back();
    await app.waitFor("task-sheet", { state: "gone" });
    await app.waitFor("text:Other subscription due in 3 days");
    expect(app.shows("text:Renewal service due in 2 days")).toBe(false);
    await app.press("id:extension-action-subscription-page");
    await app.waitFor("text:Plans");
    await snap("page");
    await app.press("id:extension-action-calendar");
    await app.waitFor("text:/^Next 7 days/");
    await app.press("id:extension-action-month");
    await app.waitFor("text:/^Next 30 days/");
    await app.waitFor("id:extension-heatmap");
    await snap("calendar");
    const charge = "label:/^20[0-9-]+ −¥32[.]00$/";
    await reveal(app, charge, 310);
    await app.press(charge);
    await app.waitFor("id:extension-action-clear-flow");
    expect(app.accessibility(charge)?.selected).toBe(true);
    expect(app.layout("id:extension-action-clear-flow")!.y).toBeLessThan(
      app.layout("id:extension-heatmap")!.y,
    );
    await snap("calendar-selected");
    await app.press(charge);
    await app.waitFor("id:extension-action-clear-flow", { state: "gone" });
    await app.press(charge);
    await app.waitFor("id:extension-action-clear-flow");
    await app.press("id:extension-action-clear-flow");
    await app.waitFor("id:extension-action-clear-flow", { state: "gone" });
    await reveal(app, "id:extension-action-calendar", -310);
    await app.press("id:extension-action-calendar");
    expect(app.shows("id:extension-action-subscription-page")).toBe(false);
    await app.waitFor("text:Renewal service");
    await app.waitFor("text:Other subscription");
    await app.press("id:extension-toolbar-settings");
    await app.waitFor("id:payment-settings");
    await app.press("id:extension-action-d7");
    await app.back();
    await app.waitFor("id:payment-settings", { state: "gone" });
    await app.press("label:Back");
    await app.press("label:Assets");
    await app.waitFor("id:extension-action-account-1 >> text:Renewal card");
    await app.waitFor("text:Estimated net worth");
    expect(app.shows("text:/Ledger change · Unchecked/")).toBe(false);
    expect(app.accessibility("id:extension-action-account-0")?.label).toContain(
      "Other card · Ledger change · Unchecked",
    );
    expect(app.accessibility("id:extension-action-account-1")?.label).toBe("Renewal card");
    await snap("balances");
    await reveal(app, "id:extension-action-account-1", 500);
    await app.press("id:extension-action-account-1");
    await app.waitFor("text:Recurring payments");
    await reveal(app, "text:Recurring payments", 360);
    await snap("account");
    await app.press("id:extension-action-account-plans");
    await app.waitFor("text:Renewal service");
    await snap("account-expanded");
    await app.press("label:Back");
    await app.press("label:Today");
    await app.press("label:Settings");
    await reveal(app, "text:Personal Agent", 530);
    await app.press("text:Extensions");
    await app.press("text:固定收付");
    await app.waitFor("text:Recurring payment settings");
    await reveal(app, "text:Recurring payment settings", colorScheme === "light" ? 630 : 930);
    await snap("settings");
  }, 180000);
}
