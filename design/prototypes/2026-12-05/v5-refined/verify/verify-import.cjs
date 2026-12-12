// Verify statement import review: row states, payment-method mapping (asked once, remembered),
// duplicates unselected with an explicit override, ambiguous movements resolved explicitly, the draft
// surviving navigation, confirmation, exact balances after commit, undo and discard, per theme.
const { chromium } = require('./lib.cjs');
const fs = require('fs'), path = require('path');
const dir = require('./lib.cjs').dirArg(), theme = process.argv[3] || 'dark';
const shot = (n) => path.join(dir, theme === 'dark' ? n : n.replace(/\.png$/, '-light.png'));
(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1760, height: 1115 } });
  const errors = [], flows = [];
  page.on('pageerror', (e) => errors.push(String(e))); page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  const flow = (name, ok, detail = '') => flows.push({ name, passed: !!ok, detail });
  const wait = (ms) => page.waitForTimeout(ms);
  const text = async (sel) => (await page.locator(sel).first().innerText()).replace(/\s+/g, ' ');
  const A = '#phone-assets', R = '#phone-records', P = `${A} .sub-page:last-of-type`, S = `${A} .detail-sheet`;
  const net = async () => text(`${A} .net-worth`);
  const bar = async () => text(`${P} .imp-bar`);
  await page.goto(`file://${dir}/index.html?mode=overview&theme=${theme}`); await wait(500);

  await page.click(`${A} [data-set="add"]`); await wait(450); await page.click(`${A} [data-imp="start"]`); await wait(450);
  flow('import starts from Assets "+" with three built-in sources and one extension importer', await page.locator(`${S} .set-row`).count() === 4 && await page.locator(`${S} [data-src="ext-ccb"]`).count() === 1 && /PDF 不解析/.test(await text(S)));
  await page.click(`${A} [data-imp="pick"]`); await wait(800);
  flow('review page: 15 rows, 4 possible duplicates, 3 pending, 3 skipped', /全部 15[\s\S]*待处理 3[\s\S]*疑似重复 4[\s\S]*跳过 3/.test(await text(`${P} .imp-filters`)));
  flow('remembered methods shown; 花呗 asks to be mapped', /余额 已记住 → 支付宝/.test(await text(P)) && /花呗[\s\S]*待映射/.test(await text(`${P} .imp-map`)));
  flow('defaults: new rows selected, duplicates and ambiguous not; totals', /已选 7 条/.test(await bar()) && /支出 ¥322\.10 · 收入 ¥3\.21/.test(await bar()) && await page.locator(`${P} .imp-row.dup .imp-check[aria-checked="true"]`).count() === 0);
  flow('import blocked until 花呗 is mapped, with the reason', (await page.getAttribute(`${P} [data-imp="confirm"]`, 'aria-disabled')) === 'true' && /先映射付款方式「花呗」/.test(await bar()));
  await page.locator(A).screenshot({ path: shot('import-review.png') });

  // Duplicate: explicit override, then revert
  await page.click(`${P} [data-imp="toggle"][data-id="r1"]`); await wait(450);
  flow('selecting a duplicate first shows the matching existing record', /已有的记录[\s\S]*地铁通勤/.test(await text(S)));
  await page.locator(A).screenshot({ path: shot('import-dup.png') });
  await page.click(`${A} [data-imp="import-anyway"]`); await wait(400);
  flow('"仍然导入" selects it (8)', /已选 8 条/.test(await bar()));
  await page.click(`${P} [data-imp="row"][data-id="r1"]`); await wait(450); await page.click(`${A} [data-imp="keep-skip"]`); await wait(400);
  flow('"保持不导入" deselects it (7)', /已选 7 条/.test(await bar()));

  // Category edit, mapping, ambiguous movement
  await page.click(`${P} [data-imp="row"][data-id="r8"]`); await wait(450); await page.click(`${A} [data-imp="cat"][data-v="其他"]`); await wait(150); await page.click(`${A} [data-action="close-sheet"]`); await wait(350);
  flow('category change shows on the row', /电影票[\s\S]*余额 → 支付宝 · 其他/.test(await text(`${P} .imp-row:has([data-id="r8"])`)));
  await page.click(`${P} [data-imp="map-new"]`); await wait(400);
  flow('mapping 花呗 creates a liability account and unblocks import', /花呗 已映射 → 花呗/.test(await text(P)) && (await page.getAttribute(`${P} [data-imp="confirm"]`, 'aria-disabled')) === null);
  await page.locator(A).screenshot({ path: shot('import-ready.png') });
  await page.click(`${P} [data-imp="filter"][data-v="pending"]`); await wait(200);
  flow('pending filter now shows only the ambiguous transfer', await page.locator(`${P} .imp-row`).count() === 1 && /转账-房租/.test(await text(`${P} .imp-list`)));
  await page.click(`${P} [data-imp="row"][data-id="r11"]`); await wait(450);
  flow('ambiguous movement asks spending or own-account transfer', /这笔是[\s\S]*支出 · 住房[\s\S]*转账到自己的账户/.test(await text(S)));
  await page.click(`${A} [data-imp="type"][data-v="transfer"]`); await wait(400);
  flow('a transfer is skipped (recorded from the receiving account)', /跳过 4/.test(await text(`${P} .imp-filters`)));

  // Draft survives navigation; Records pins it
  await page.click(`${P} [data-set="back"]`); await wait(400);
  await page.click(`${R} [data-page="records"]`).catch(() => {}); await wait(200);
  await page.evaluate(() => window.__nv.render(document.getElementById('phone-records'), 'records'));
  flow('Records pins the unfinished import draft', /导入草稿[\s\S]*已选 7 条/.test(await text(`${R} .imp-pinned`)));
  await page.locator(R).screenshot({ path: shot('records-import-draft.png') });
  await page.click(`${A} [data-set="add"]`); await wait(450); await page.click(`${A} [data-imp="start"]`); await wait(450); await page.click(`${A} [data-imp="pick"]`); await wait(800);
  flow('reopening keeps the draft (selection and mapping)', /已选 7 条/.test(await bar()) && /跳过 4/.test(await text(`${P} .imp-filters`)));

  // Confirm (with the outside-filter notice) and commit
  await page.click(`${P} [data-imp="filter"][data-v="dup"]`); await wait(200);
  await page.click(`${P} [data-imp="confirm"]`); await wait(450);
  flow('confirmation lists totals, accounts and selections outside the filter', /支出 ¥322\.10[\s\S]*收入 ¥3\.21[\s\S]*包括当前筛选以外的 7 条/.test(await text(S)));
  await page.locator(A).screenshot({ path: shot('import-confirm.png') });
  await page.click(`${A} [data-imp="commit"]`); await wait(700);
  flow('commit writes 7 rows; net worth −¥318.89 (¥628,131.11)', /7 条已写入/.test(await text(P)) && /¥628,131\.11/.test(await net()));
  await page.locator(A).screenshot({ path: shot('import-done.png') });
  const list = await text(`${A} .assets-foreground`);
  flow('balances: 招商银行 ¥118,163.70, 支付宝 ¥41,571.21, 花呗 −¥53.80', /招商银行[\s\S]*¥118,163\.70/.test(list) && /支付宝[\s\S]*¥41,571\.21/.test(list) && /花呗[\s\S]*−¥53\.80/.test(list));
  flow('Records gains 12月2日 and 12月1日 with imported rows', /12月2日[\s\S]*电影票[\s\S]*12月1日[\s\S]*余额宝收益/.test(await text(`${R} .records-scroll`)));
  await page.click(`${P} [data-imp="undo"]`); await wait(700);
  flow('undo removes the batch and restores net worth', /¥628,450\.00/.test(await net()) && !/余额宝收益/.test(await text(`${R} .records-scroll`)));

  // Discard
  await page.click(`${A} [data-set="add"]`); await wait(450); await page.click(`${A} [data-imp="start"]`); await wait(450); await page.click(`${A} [data-imp="pick"]`); await wait(800);
  flow('mapping is remembered in a new import (no prompt for 花呗)', await page.locator(`${P} .imp-map`).count() === 0);
  await page.click(`${P} [data-imp="discard"]`); await wait(450); await page.click(`${A} [data-imp="discard-ok"]`); await wait(700);
  await page.evaluate(() => window.__nv.render(document.getElementById('phone-records'), 'records'));
  flow('discard closes the review and removes the pinned draft', await page.locator(`${A} .sub-page`).count() === 0 && await page.locator(`${R} .imp-pinned`).count() === 0);
  // WeChat: a new wallet method, a duplicate, a self-transfer and a refund
  const pick = async (src) => { await page.click(`${A} [data-set="add"]`); await wait(450); await page.click(`${A} [data-imp="start"]`); await wait(450); await page.click(`${A} [data-imp="pick"][data-src="${src}"]`); await wait(800); };
  await pick('wechat');
  flow('WeChat: 6 rows, 1 duplicate, 4 pending (3 unmapped 零钱 + 1 cash-out), 1 skipped', /全部 6[\s\S]*待处理 4[\s\S]*疑似重复 1[\s\S]*跳过 1/.test(await text(`${P} .imp-filters`)) && /零钱[\s\S]*待映射[\s\S]*新建「微信零钱」/.test(await text(`${P} .imp-map`)));
  flow('WeChat: the 12月4日 supermarket purchase is a possible duplicate', /超市[\s\S]*疑似重复[\s\S]*与已有「超市」/.test(await text(`${P} .imp-row.dup`)));
  await page.locator(A).screenshot({ path: shot('import-wechat.png') });
  await page.click(`${P} [data-imp="map-new"]`); await wait(400);
  await page.click(`${P} [data-imp="row"][data-id="w5"]`); await wait(450); await page.click(`${A} [data-imp="type"][data-v="transfer"]`); await wait(400);
  flow('WeChat: ready with 3 rows, spend ¥40.50, income ¥200.00', /已选 3 条/.test(await bar()) && /支出 ¥40\.50 · 收入 ¥200\.00/.test(await bar()) && (await page.getAttribute(`${P} [data-imp="confirm"]`, 'aria-disabled')) === null);
  await page.click(`${P} [data-imp="confirm"]`); await wait(450); await page.click(`${A} [data-imp="commit"]`); await wait(700);
  flow('WeChat: 微信零钱 ¥159.50; net worth ¥628,609.50', await page.evaluate(() => NW.accounts.find((a) => a.name === '微信零钱').minor === 15950) && /¥628,609\.50/.test(await net()));
  await page.click(`${P} [data-imp="undo"]`); await wait(700);
  // CMB credit card: liability account, a USD purchase at the statement rate, repayment skipped
  await pick('cmb');
  flow('CMB card: remembered card mapping; USD row converted; repayment skipped as a transfer', /招行信用卡\(8899\) 已记住 → 招行信用卡/.test(await text(P)) && /AMAZON\.COM[\s\S]*US\$15\.99 · 账单汇率 7\.1820[\s\S]*−¥114\.84/.test(await text(`${P} .imp-list`)) && /还款是转账/.test(await text(`${P} .imp-list`)));
  await page.locator(A).screenshot({ path: shot('import-cmb.png') });
  await page.click(`${P} [data-imp="confirm"]`); await wait(450); await page.click(`${A} [data-imp="commit"]`); await wait(700);
  flow('CMB card: owes ¥18,463.84 (spend ¥463.84 added to the liability)', await page.evaluate(() => NW.accounts.find((a) => a.id === 'card').minor === -1846384) && /¥627,986\.16/.test(await net()));
  await page.click(`${P} [data-imp="undo"]`); await wait(700);
  await pick('alipay'); await page.click(`${P} [data-set="back"]`); await wait(400);
  await page.click(`${A} [data-set="add"]`); await wait(450); await page.click(`${A} [data-imp="start"]`); await wait(450); await page.click(`${A} [data-imp="pick"][data-src="wechat"]`); await wait(700);
  flow('one import at a time: another source asks to finish the open draft', /先完成或放弃当前的导入/.test(await page.locator(`${A} .toast`).innerText().catch(() => '')));
  await page.evaluate(() => { const ph = document.getElementById('phone-assets'); ph.querySelectorAll('.sub-page').forEach((x) => x.remove()); });
  flow('phone frames never scroll', await page.evaluate(() => [...document.querySelectorAll('.phone')].every((p) => p.scrollTop === 0)));

  await page.click(`${A} [data-set="add"]`); await wait(450); await page.click(`${A} [data-imp="start"]`); await wait(450); await page.click(`${A} [data-imp="pick"]`); await wait(800);
  const metrics = await page.evaluate(() => {
    let min = 99, minText = ''; const small = [];
    document.querySelectorAll('#phone-assets .sub-page, #phone-assets .detail-sheet').forEach((root) => {
      root.querySelectorAll('*').forEach((el) => { if (![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())) return; const f = parseFloat(getComputedStyle(el).fontSize); if (f < min) { min = f; minText = el.textContent.trim().slice(0, 16); } });
      root.querySelectorAll('button:not([aria-disabled="true"])').forEach((b) => { const r = b.getBoundingClientRect(); if (!r.width) return; const a = getComputedStyle(b, '::after'); let h = r.height, w = r.width; if (a.content !== 'none' && a.position === 'absolute') { h -= (parseFloat(a.top) || 0) + (parseFloat(a.bottom) || 0); w -= (parseFloat(a.left) || 0) + (parseFloat(a.right) || 0); } if (h < 43.5 || w < 43.5) small.push(`${(b.textContent.trim() || b.getAttribute('aria-label') || '').slice(0, 12)} ${Math.round(w)}x${Math.round(h)}`); });
    });
    return { minFont: min, minText, small };
  });
  await browser.close();
  fs.writeFileSync(path.join(dir, `verification-import-${theme}.json`), JSON.stringify({ theme, errors, flows, metrics }, null, 2) + '\n');
  console.log(JSON.stringify({ errors, failed: flows.filter((f) => !f.passed), passed: flows.filter((f) => f.passed).length, metrics }, null, 1));
})();
