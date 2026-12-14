import { expect, open, test } from "nsh/test";

for (const colorScheme of ["light", "dark"] as const) {
  test(`Assistant native visual: ${colorScheme}`, async () => {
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
    await app.waitFor("What can I help with?");
    await app.waitFor("text:Personal Agent");
    await app.waitFor("text:Set up model");
    await app.waitFor("label:New topic");
    await app.screenshot(`.nsh/assistant-${colorScheme}-chat.png`);
    await app.press("label:Threads");
    await app.waitFor("text:Personal Agent");
    await app.screenshot(`.nsh/assistant-${colorScheme}-threads.png`);
    await app.press("text:Tasks");
    await app.waitFor("No tasks yet.");
    await app.screenshot(`.nsh/assistant-${colorScheme}-tasks.png`);
    await app.press("label:Back");
    await app.press("text:Drafts & approvals");
    await app.waitFor("Nothing waiting for review.");
    await app.screenshot(`.nsh/assistant-${colorScheme}-pending.png`);
    await app.press("label:Back");
    await app.type("label:Search messages", "A message that has not been sent");
    await app.press("label:Search");
    await app.waitFor("No matching messages.");
    await app.press("label:Clear search");
    await app.press("text:New topic");
    await app.waitFor("label:Message");
    await app.screenshot(`.nsh/assistant-${colorScheme}-topic.png`);
    await app.press("label:Threads");
    await app.press("text:Personal Agent");
    await app.waitFor("text:Personal Agent");
    await app.press("label:Threads");
    await app.press("text:Saved memories");
    await app.press("text:Add memory");
    await app.type("label:Memory text", "Prefer walking for trips under 2 km.");
    await app.press("text:Save memory");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.waitFor("Prefer walking for trips under 2 km.");
    expect(app.shows("Saved memories")).toBe(true);
    await app.screenshot(`.nsh/assistant-${colorScheme}-memory.png`);
    await app.press("text:Prefer walking for trips under 2 km.");
    await app.waitFor("text:Edit memory");
    await app.screenshot(`.nsh/assistant-${colorScheme}-memory-detail.png`);
    await app.press("text:Edit memory");
    app.onDialog((dialog) =>
      dialog.title === "When does this change apply?" ? "Correct original" : null,
    );
    await app.press("text:Effective date");
    await app.waitFor("text:Correct original");
    await app.clear("label:Memory text");
    await app.type("label:Memory text", "Prefer walking for trips under 3 km.");
    await app.press("text:Save memory");
    await app.waitFor("task-sheet", { state: "gone" });
    await app.waitFor("Prefer walking for trips under 3 km.");
    await app.press("text:Prefer walking for trips under 3 km.");
    await app.press("text:History");
    await app.waitFor("text:Memory history");
    await app.waitFor("text:Current · Corrected");
    await app.waitFor("text:Restore version");
    expect(app.shows("Prefer walking for trips under 2 km.")).toBe(true);
    await app.screenshot(`.nsh/assistant-${colorScheme}-versions.png`);
  });
}
