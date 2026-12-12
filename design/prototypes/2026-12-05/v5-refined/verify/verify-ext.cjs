// Verify the extension platform flows of the V5 prototype and capture screenshots, per theme.
const { chromium, protoDir } = require('./lib.cjs');
const fs = require('fs'), path = require('path');
const dir = require('./lib.cjs').dirArg(), theme = process.argv[3] || 'dark';
const shot = (n) => path.join(dir, theme === 'dark' ? n : n.replace(/\.png$/, '-light.png'));

(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1760, height: 1115 } });
  const errors = [], flows = [];
  page.on('pageerror', (e) => errors.push(String(e))); page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  const flow = (name, ok, detail = '') => flows.push({ name, passed: !!ok, detail });
  const text = async (sel) => (await page.locator(sel).first().innerText()).replace(/\s+/g, ' ');
  const wait = (ms) => page.waitForTimeout(ms);
  await page.goto(`file://${dir}/index.html?mode=overview&theme=${theme}`); await wait(500);
  const T = '#phone-today', R = '#phone-records', V = '#phone-review';

  // Today mounts
  flow('today quick log shows pinned kinds (咖啡, 头疼)', await page.locator(`${T} .quick-chip`).count() === 2);
  flow('caffeine card renders 约 190 mg from 2 cups', /约 190\s*mg/.test(await text(`${T} .ext-card`)));
  flow('extension card carries attribution badge', /咖啡因估算/.test(await text(`${T} .ext-card .ext-badge`)));
  await page.locator(`${T} .screen`).evaluate((s) => { s.scrollTop = 420; }); await wait(200);
  await page.locator(T).screenshot({ path: shot('ext-today.png') });
  await page.locator(`${T} .screen`).evaluate((s) => { s.scrollTop = 0; }); await wait(100);

  // Quick log + undo
  const evBefore = await page.locator(`${R} .day-group:first-of-type .timeline-item`).count();
  await page.click(`${T} .quick-chip[data-kind="coffee"]`); await wait(200);
  flow('quick log coffee shows toast with undo', await page.locator(`${T} .toast .toast-action`).count() === 1);
  flow('caffeine updates to 约 285 mg', /约 285\s*mg/.test(await text(`${T} .ext-card`)));
  flow('records phone shows the new event today', await page.locator(`${R} .day-group:first-of-type .timeline-item`).count() === evBefore + 1);
  await page.locator(T).screenshot({ path: shot('ext-quicklog-toast.png') });
  await page.click(`${T} .toast-action`); await wait(200);
  flow('undo removes the event (back to 190 mg)', /约 190\s*mg/.test(await text(`${T} .ext-card`)) && await page.locator(`${R} .day-group:first-of-type .timeline-item`).count() === evBefore);

  // Scale kind
  await page.click(`${T} .quick-chip[data-kind="headache"]`); await wait(500);
  flow('scale kind opens 1–5 picker', await page.locator(`${T} .ext-scale button`).count() === 5);
  await page.click(`${T} .ext-scale button[data-value="4"]`); await wait(500);
  flow('headache 4/5 lands in records timeline', /头疼[\s\S]*4\/5/.test(await text(`${R} .day-group:first-of-type`)));

  // Records filter and event detail with AI review
  await page.click(`${R} [data-filter="event"]`); await wait(200);
  const kinds = await page.locator(`${R} .timeline-item .row-sub`).allInnerTexts();
  flow('事件 filter shows only extension events', kinds.length >= 6 && kinds.every((t) => /通用事件/.test(t)), `${kinds.length} items`);
  await page.locator(`${R} .records-scroll`).evaluate((el) => el.scrollIntoView());
  await page.click(`${R} [data-record="ev-3"]`); await wait(500);
  flow('event detail offers AI 复盘 from the extension', await page.locator(`${R} .ext-action[data-ext="ai-review"]`).count() === 1);
  await page.locator(R).screenshot({ path: shot('ext-event-detail.png') });
  await page.click(`${R} .ext-action[data-ext="ai-review"]`); await wait(700);
  flow('AI 复盘 opens conversation with computed facts', /7小时05分[\s\S]*2 杯咖啡/.test(await text(`${R} .chat-messages`)));
  await page.click(`${R} [data-action="back-chat"]`); await page.click(`${R} [data-filter="all"]`); await wait(200);

  // Review section
  await page.click(`${V} [data-rv-domain="events"]`); await wait(300);
  flow('review mounts 事件 · 本周 with deterministic observation', /事件 · 本周[\s\S]*头疼的 2 天，前一晚平均睡眠 6小时21分，比其余日子少 1小时28分/.test(await text(`${V} .ext-mounted`)));
  await page.locator(`${V} .ext-mounted`).first().evaluate((el) => el.scrollIntoView({ block: 'center' })); await wait(250);
  await page.locator(V).screenshot({ path: shot('ext-review.png') });

  // Management: list, toggle, permission
  await page.click(`${T} [data-action="settings"]`); await wait(500);
  await page.click(`${T} [data-ext="manage"]`); await wait(500);
  flow('settings → 扩展 opens as a page listing 4 extensions (incl. 订阅追踪, 建设银行导入)', await page.locator(`${T} .sub-page[data-page-id="extensions"] .ext-row`).count() === 4);
  await page.locator(T).screenshot({ path: shot('ext-manage.png') });
  await page.click(`${T} .switch[data-id="caffeine"]`); await wait(300);
  flow('disabling 咖啡因估算 removes its Today card (sheet stays open)', await page.locator(`${T} .ext-card`).count() === 0 && await page.locator(`${T} .ext-row`).count() === 4);
  await page.click(`${T} .switch[data-id="caffeine"]`); await wait(300);
  flow('re-enabling restores the card', await page.locator(`${T} .ext-card`).count() === 1);
  await page.click(`${T} .ext-row-main[data-id="events"]`); await wait(500);
  flow('detail page on the template: mounts, permissions (required always on), versions, audit', await page.locator(`${T} .ext-tag`).count() === 5 && await page.locator(`${T} .sub-page:last-of-type .ext-perm .switch`).count() === 2 && /始终开启/.test(await text(`${T} .sub-page:last-of-type`)) && await page.locator(`${T} .sub-page:last-of-type .dt-hero`).count() === 1 && await page.locator(`${T} .ext-log`).count() >= 1);
  await page.locator(T).screenshot({ path: shot('ext-detail.png') });
  await page.click(`${T} .switch[data-perm="ai"]`); await wait(300);
  await page.click(`${R} [data-record="ev-3"]`); await wait(500);
  flow('revoking 调用模型 hides AI 复盘', await page.locator(`${R} .ext-action`).count() === 0);
  await page.click(`${R} [data-action="close-sheet"]`); await wait(300);
  for (let i = 0; i < 3; i++) { await page.click(`${T} .sub-page:last-of-type [data-set="back"]`); await wait(320); }

  // AI-authored extension: proposal → permission confirm → installed mounts
  await page.click(`${V} .conversation-button`); await wait(400);
  await page.fill(`${V} .composer textarea`, '帮我做一个补剂打卡扩展：每天记录维生素D和鱼油，每周看漏吃了几次'); await page.click(`${V} .send`); await wait(450);
  await page.click(`${V} [data-chat="consent-send"]`); await wait(1300);
  flow('AI drafts an extension proposal card', await page.locator(`${V} .ext-proposal`).count() === 1 && /补剂打卡/.test(await text(`${V} .ext-proposal`)));
  await page.locator(`${V} .chat-messages`).evaluate((m) => { m.scrollTop = 0; });
  await page.locator(V).screenshot({ path: shot('ext-proposal.png') });
  await page.click(`${V} .ext-code summary`); await wait(100);
  flow('proposal exposes manifest and code', /"permissions": \["storage", "write-events"\]/.test(await text(`${V} .ext-code`)));
  await page.click(`${V} [data-ext="proposal-install"]`); await wait(500);
  flow('install asks for permission confirmation first', /安装「补剂打卡」/.test(await text(`${V} .detail-sheet`)));
  await page.locator(V).screenshot({ path: shot('ext-install-confirm.png') });
  await page.click(`${V} [data-ext="proposal-confirm"]`); await wait(700);
  flow('installed: proposal card shows 已安装', /已安装/.test(await text(`${V} .ext-proposal`)));
  flow('installed: Today quick log gains 维生素D and 鱼油', await page.locator(`${T} .quick-chip`).count() === 4);
  await page.click(`${V} [data-action="back-chat"]`); await wait(200);
  flow('installed: Review mounts 补剂 · 本周 honestly empty', /补剂 · 本周[\s\S]*12月5日安装/.test(await text(`${V}`)));

  // Uninstall keeping data
  await page.click(`${T} [data-action="settings"]`); await wait(450); await page.click(`${T} [data-ext="manage"]`); await wait(450);
  await page.click(`${T} .ext-row-main[data-id="supplements"]`); await wait(450);
  await page.click(`${T} [data-ext="uninstall"]`); await wait(450);
  await page.click(`${T} [data-ext="uninstall-keep"]`); await wait(800);
  flow('uninstall removes its mounts and returns to the list (4)', await page.locator(`${T} .quick-chip`).count() === 2 && await page.locator(`${T} .sub-page:last-of-type .ext-row`).count() === 4 && await page.locator(`${T} .sub-page`).count() === 2);
  for (let i = 0; i < 2; i++) { await page.click(`${T} .sub-page:last-of-type [data-set="back"]`); await wait(320); }
  flow('phone frames never scroll', await page.evaluate(() => [...document.querySelectorAll('.phone')].every((p) => p.scrollTop === 0)));

  // Type floor and targets on extension surfaces
  const metrics = await page.evaluate(() => {
    let min = 99, minText = ''; const small = [];
    document.querySelectorAll('.ext-quick, .ext-card, .ext-mounted, .detail-sheet, .ext-proposal').forEach((root) => {
      root.querySelectorAll('*').forEach((el) => { if (!el.childNodes.length || ![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())) return; const f = parseFloat(getComputedStyle(el).fontSize); if (f < min && !el.closest('pre')) { min = f; minText = el.textContent.trim().slice(0, 16); } });
      root.querySelectorAll('button').forEach((b) => { const r = b.getBoundingClientRect(); if (!r.width) return; const a = getComputedStyle(b, '::after'); let h = r.height, w = r.width; if (a.content !== 'none' && a.position === 'absolute') { h -= (parseFloat(a.top) || 0) + (parseFloat(a.bottom) || 0); w -= (parseFloat(a.left) || 0) + (parseFloat(a.right) || 0); } if (h < 43.5 || w < 43.5) small.push(`${b.textContent.trim().slice(0, 10)} ${Math.round(w)}x${Math.round(h)}`); });
    });
    return { minFont: min, minText, small };
  });
  await browser.close();
  const out = { theme, errors, flows, metrics };
  fs.writeFileSync(path.join(dir, `verification-ext-${theme}.json`), JSON.stringify(out, null, 2) + '\n');
  console.log(JSON.stringify({ errors, failed: flows.filter((f) => !f.passed), passed: flows.filter((f) => f.passed).length, metrics }, null, 1));
})();
