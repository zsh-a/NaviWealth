import { expect, open, test } from "nsh/test";

test("Create and open a pinned command without sending it", async () => {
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
  await tap("label:Add to conversation");
  await app.screenshot(".nsh/commands-menu.png");
  await tap("text:Saved commands");
  await tap("text:New command");
  await app.type("id:skill-name", "Lunch review");
  await app.type("id:skill-prompt", "Check lunch against my records before drafting a meal.");
  await app.screenshot(".nsh/skills-editor.png");
  await tap("id:skill-save");
  await tap("text:Pin to Today");
  await app.waitFor("text:Unpin from Today");
  await app.screenshot(".nsh/skills-saved.png");
  await tap("id:command-more");
  await app.waitFor("text:Edit command");
  await app.wait(250);
  await app.screenshot(".nsh/commands-manage.png");
  await app.keyboard.press("escape");
  await app.waitFor("text:Edit command", { state: "gone" });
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

test("常用指令与本地分析分开，切换复盘不会丢掉未保存的提问", async () => {
  const app = await open("../..", {
    locale: "zh-CN",
    colorScheme: "dark",
    width: 360,
    height: 640,
    reducedMotion: true,
    network: {},
    host: { params: { testMode: true } },
  });
  const tap = async (target: string) => {
    await app.waitFor(target);
    await app.press(target);
  };
  await tap("label:个人助理");
  await tap("label:添加到对话");
  await app.waitFor("text:常用指令");
  await app.screenshot(".nsh/commands-menu-zh.png");
  await tap("text:常用指令");
  await tap("text:新建指令");
  await app.type("id:skill-name", "每周午餐");
  await tap("text:分步复盘");
  await app.waitFor("text:制定复盘计划");
  await tap("text:常用提问");
  await app.waitFor("id:skill-name");
  await app.type("id:skill-prompt", "比较最近两周的午餐支出。");
  await tap("id:skill-save");
  await app.waitFor("text:每周午餐");
  await app.waitFor("id:open-skill");
  await app.screenshot(".nsh/commands-saved-zh.png");
  await tap("id:open-skill");
  await app.waitFor("id:active-skill");
  expect(app.requests().length).toBe(0);
});
