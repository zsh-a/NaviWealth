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
}, 120000);
