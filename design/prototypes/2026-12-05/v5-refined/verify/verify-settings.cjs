// Verify the reorganized Settings and management flows of the V5 prototype, per theme.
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
  const T = '#phone-today', A = '#phone-assets', V = '#phone-review', R = '#phone-records';
  const top = (p) => `${p} .sub-page:last-of-type`;
  await page.goto(`file://${dir}/index.html?mode=overview&theme=${theme}`); await wait(500);

  // Settings is a page with status first
  await page.click(`${T} [data-action="settings"]`); await wait(450);
  flow('settings opens as a full page (dock hidden)', await page.locator(`${T} .sub-page`).count() === 1 && await page.locator(`${T}.paged`).count() === 1);
  flow('status summary shows 1 项需要处理', /1 项需要处理/.test(await text(`${T} .status-card`)));
  flow('attention row names the Garmin problem', /Garmin 密钥已过期/.test(await text(`${T} .attention-row`)));
  flow('groups: 你 / 连接 / AI 与扩展 / 通用', (await page.locator(`${T} .set-group-title`).allInnerTexts()).join('|') === '你|连接|AI 与扩展|通用');
  await page.locator(T).screenshot({ path: shot('settings-root.png') });
  await page.click(`${T} .attention-row`); await wait(450);
  flow('fixing opens Garmin reconnect sheet', /重新连接/.test(await text(`${T} .detail-sheet`)));
  await page.locator(T).screenshot({ path: shot('settings-garmin-fix.png') });
  await page.click(`${T} [data-set="garmin-reconnect"]`); await wait(1200);
  flow('after reconnect: 一切正常 and no attention row', /一切正常/.test(await text(`${T} .status-card`)) && await page.locator(`${T} .attention-row`).count() === 0);
  await page.locator(`${T} .sub-body`).evaluate((b) => { b.scrollTop = 0; });
  await page.locator(T).screenshot({ path: shot('settings-ok.png') });

  // Ask-before-send switch, memories
  await page.click(`${T} [data-set="ask"]`); await wait(200);
  flow('ask-before-send switch toggles', await page.locator(`${T} [data-set="ask"][aria-checked="false"]`).count() === 1);
  await page.click(`${T} [data-set="ask"]`); await wait(200);
  await page.click(`${T} [data-page="memories"]`); await wait(450);
  flow('memories page lists 4', await page.locator(`${top(T)} .set-row`).count() === 4);
  await page.click(`${top(T)} [data-i="-1"]`); await wait(450);
  await page.click(`${T} [data-set="mem-save"]`); await wait(150);
  flow('empty memory is rejected inline', /请填写记忆内容/.test(await text(`${T} .detail-sheet`)));
  await page.fill(`${T} #mem-text`, '周末通常不记账，周一补记'); await page.click(`${T} [data-set="mem-save"]`); await wait(500);
  flow('saved memory appears (5)', await page.locator(`${top(T)} .set-row`).count() === 5);
  await page.click(`${top(T)} [data-set="back"]`); await wait(400);
  flow('settings row updates to 5 条', /5 条/.test(await text(`${top(T)} [data-page="memories"]`)));

  // Data flow
  await page.click(`${T} [data-page="dataflow"]`); await wait(450);
  flow('data flow shows hub and 6 connections', await page.locator(`${top(T)} .flow-hub`).count() === 1 && await page.locator(`${top(T)} .flow-card`).count() === 6);
  flow('extensions card states no network permission', /没有扩展拥有网络权限/.test(await text(`${top(T)} .flow-card:last-child`)));
  await page.locator(T).screenshot({ path: shot('settings-dataflow.png') });
  await page.click(`${top(T)} [data-set="back"]`); await wait(400);

  // You page: auto-save field, invalid input, reflected in Today
  await page.click(`${T} [data-page="you"]`); await wait(450);
  await page.click(`${top(T)} [data-key="goal"]`); await wait(450);
  await page.fill(`${T} [data-field="goal"]`, '30'); await wait(150);
  flow('invalid goal shows inline error and is not saved', /500–10000/.test(await text(`${T} .field-status`)) && /2,000 kcal/.test(await text(`${top(T)} [data-key="goal"]`)));
  await page.fill(`${T} [data-field="goal"]`, '1800'); await wait(200);
  flow('valid goal auto-saves', /已自动保存/.test(await text(`${T} .field-status`)));
  await page.locator(T).screenshot({ path: shot('settings-field.png') });
  await page.click(`${T} [data-action="close-sheet"]`); await wait(350);
  flow('you page shows 1,800 kcal', /1,800 kcal/.test(await text(`${top(T)} [data-key="goal"]`)));
  await page.locator(T).screenshot({ path: shot('settings-you.png') });
  await page.click(`${top(T)} [data-set="back"]`); await page.click(`${top(T)} [data-set="back"]`); await wait(450);
  flow('back closes pages and restores dock', await page.locator(`${T} .sub-page`).count() === 0 && await page.locator(`${T}.paged`).count() === 0);
  flow('Today reflects goal 1,800 and 还余 320', /目标 1,800 kcal/.test(await text(`${T} .goal-labels`)) && /还余 320/.test(await text(`${T} .goal-labels`)));

  // Contextual edit on Today and Review
  await page.click(`${T} .inline-edit[data-set="goal"]`); await wait(450);
  flow('Today goal opens the same field in context', await page.locator(`${T} [data-field="goal"]`).count() === 1);
  await page.locator(T).screenshot({ path: shot('context-goal.png') });
  await page.fill(`${T} [data-field="goal"]`, '2000'); await wait(150); await page.click(`${T} [data-action="close-sheet"]`); await wait(350);
  if (!(await page.locator(`${V} .rv-domain.open [data-rv-domain="finance"]`).count())) { await page.click(`${V} [data-rv-domain="finance"]`); await wait(300); }
  await page.locator(`${V} .budget-line`).evaluate((el) => el.scrollIntoView({ block: 'center' }));
  await page.click(`${V} .inline-edit[data-set="budget"]`); await wait(450);
  await page.fill(`${V} [data-field="budget"]`, '6000.555'); await wait(150);
  flow('budget rejects more than 2 decimals', /两位小数/.test(await text(`${V} .field-status`)));
  await page.fill(`${V} [data-field="budget"]`, '6000'); await wait(200);
  await page.click(`${V} [data-action="close-sheet"]`); await wait(350);
  flow('week budget re-derives to ¥1,400.00 · 按月折算 (92%)', /预算 ¥1,400\.00 · 按月折算[\s\S]*已用 92%/.test(await text(`${V} .budget-line`)));

  // Assets: + leads with the AI entry; foot links
  flow('Assets header has + and no 管理', await page.locator(`${A} [data-set="add"]`).count() === 1 && await page.locator(`${A} .text-button`).count() === 0);
  await page.click(`${A} [data-set="add"]`); await wait(450);
  flow('add sheet offers the AI entry and statement import', await page.locator(`${A} .detail-sheet .set-row`).count() === 2 && /告诉 AI 要添加什么/.test(await text(`${A} .detail-sheet`)));
  await page.locator(A).screenshot({ path: shot('assets-add.png') });
  await page.click(`${A} [data-action="close-sheet"]`); await wait(400);
  await page.locator(`${A} .asset-links`).last().evaluate((el) => el.scrollIntoView({ block: 'center' })); await wait(200);
  flow('quiet links under their lists: 已停用 under accounts, valuation source and 已清仓 under holdings', /已停用 1 个/.test(await page.locator(`${A} .asset-group`).first().innerText()) && /12月5日收盘 · 美元 7\.1820 · 港元 0\.9210[\s\S]*已清仓 2 个/.test(await page.locator(`${A} .asset-group`).nth(1).innerText()) && await page.locator(`${A} .asset-link`).count() === 3);
  flow('group headers carry count and total; holdings show unrealized P&L', /^账户\s*\d+\s*−?¥[\d,]+\.\d\d\n/.test(await page.locator(`${A} .asset-group`).first().innerText()) && /^持仓\s*\d+\s*¥[\d,]+\.\d\d\s*[+−]¥[\d,]+\.\d\d · [+−][\d.]+%/.test(await page.locator(`${A} .asset-group`).nth(1).innerText()));
  flow('holding rows show market badges, rows carry no chevrons', await page.locator(`${A} .market-badge`).count() === 2 && await page.locator(`${A} .asset-row .chevron`).count() === 0);
  await page.locator(A).screenshot({ path: shot('assets-foot.png') });
  await page.click(`${A} [data-page="rates"]`); await wait(450);
  flow('rates page opens', /1 美元[\s\S]*7\.1820/.test(await text(top(A))));
  await page.click(`${top(A)} [data-set="back"]`); await wait(400);
  flow('phone frames never scroll', await page.evaluate(() => [...document.querySelectorAll('.phone')].every((p) => p.scrollTop === 0)));

  // Type floor and targets on the new surfaces
  await page.click(`${T} [data-action="settings"]`); await wait(450);
  await page.click(`${A} [data-set="add"]`); await wait(450);
  const metrics = await page.evaluate(() => {
    let min = 99, minText = ''; const small = [];
    document.querySelectorAll('.sub-page, .detail-sheet, .asset-links, .inline-edit').forEach((root) => {
      [root, ...root.querySelectorAll('*')].forEach((el) => { if (![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())) return; const f = parseFloat(getComputedStyle(el).fontSize); if (f < min) { min = f; minText = el.textContent.trim().slice(0, 16); } });
      [root, ...root.querySelectorAll('button')].filter((b) => b.tagName === 'BUTTON').forEach((b) => { const r = b.getBoundingClientRect(); if (!r.width) return; const a = getComputedStyle(b, '::after'); let h = r.height, w = r.width; if (a.content !== 'none' && a.position === 'absolute') { h -= (parseFloat(a.top) || 0) + (parseFloat(a.bottom) || 0); w -= (parseFloat(a.left) || 0) + (parseFloat(a.right) || 0); } if (h < 43.5 || w < 43.5) small.push(`${(b.textContent.trim() || b.getAttribute('aria-label') || '').slice(0, 12)} ${Math.round(w)}x${Math.round(h)}`); });
    });
    return { minFont: min, minText, small };
  });
  await browser.close();
  fs.writeFileSync(path.join(dir, `verification-settings-${theme}.json`), JSON.stringify({ theme, errors, flows, metrics }, null, 2) + '\n');
  console.log(JSON.stringify({ errors, failed: flows.filter((f) => !f.passed), passed: flows.filter((f) => f.passed).length, metrics }, null, 1));
})();
