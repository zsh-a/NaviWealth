import { expect, open, test } from "nsh/test";

// python3 tests/fixtures/assistant-sse.py nsh test --target linux tests/ui/assistant-tasks-native.test.ts

test("Personal Agent task directory shows actual completed task and exact source", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("../..", {
      locale: "en-US",
      width: colorScheme === "light" ? 390 : 360,
      height: colorScheme === "light" ? 844 : 640,
      colorScheme,
      reducedMotion: true,
      network: {},
      host: { params: { testMode: true } },
    });
    await app.waitFor("label:Personal Agent");
    await app.press("label:Personal Agent");
    await app.type("label:Message", "Help me plan tomorrow");
    app.onDialog((dialog) => dialog.title === "Send to your configured model?" ? "Agree and send" : "Send");
    await app.press("label:Send message");
    await app.waitFor("Plan a quiet evening and prepare tomorrow's lunch.");
    await app.waitFor("text:Stop", { state: "gone" });
    await app.press("label:Threads");
    await app.press("text:Tasks");
    await app.waitFor("text:Completed");
    await app.screenshot(`.nsh/assistant-${colorScheme}-task-list.png`);
    await app.press("id:assistant-task-0");
    await app.waitFor("text:Outputs and actions");
    await app.screenshot(`.nsh/assistant-${colorScheme}-task-details.png`);
    await app.press("text:View in thread");
    await app.waitFor("Plan a quiet evening and prepare tomorrow's lunch.");
    expect(app.shows("label:Message")).toBe(true);
  }
}, 120000);
