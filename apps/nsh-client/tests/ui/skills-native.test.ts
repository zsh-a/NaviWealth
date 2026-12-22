import { expect, open, test } from "nsh/test";

test("Create and open a pinned skill without sending it", async () => {
  const app = await open("../..", {
    locale: "en-US",
    colorScheme: "light",
    reducedMotion: true,
    network: {},
    host: { params: { testMode: true } },
  });
  const tap = async (target: string) => {
    await app.waitFor(target);
    await app.press(target);
  };
  await tap("label:Personal Agent");
  await tap("label:Threads");
  await tap("text:Local analysis & plans");
  await tap("text:Plans");
  await tap("text:New skill");
  await app.type("id:skill-name", "Lunch review");
  await app.type("id:skill-prompt", "Check lunch against my records before drafting a meal.");
  await app.screenshot(".nsh/skills-editor.png");
  await tap("id:skill-save");
  await tap("text:Pin to Today");
  await app.waitFor("text:Unpin from Today");
  await app.screenshot(".nsh/skills-saved.png");
  await tap("label:Back");
  await tap("label:Back");
  await app.waitFor("id:today-skill");
  await app.screenshot(".nsh/skills-today.png");
  await tap("id:today-skill");
  await app.waitFor("id:active-skill");
  expect(app.shows("text:Lunch review")).toBe(true);
  await app.screenshot(".nsh/skills-compose.png");

  // Opening the directory counts the unsent skill as one draft. Clearing it
  // must remove the shortcut without reopening the directory to refresh it.
  await tap("label:Threads");
  await app.waitFor("text:Drafts & approvals");
  await tap("label:Close");
  await app.clear("label:Message");
  await app.waitFor("What can I help with?");
  expect(app.shows("text:Drafts & approvals")).toBe(false);
  await tap("label:Back");
  await app.waitFor("id:today-skill");
});
