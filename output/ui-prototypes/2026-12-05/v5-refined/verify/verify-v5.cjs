// Verify the V5 prototype in Chromium: per-page metrics, flows, arithmetic, screenshots.
const { chromium, protoDir } = require('./lib.cjs');
const fs = require('fs'), path = require('path');
const dir = require('./lib.cjs').dirArg();
const theme = process.argv[3] || 'dark';
const shotName = (n) => theme === 'dark' ? n : n.replace(/\.png$/, '-light.png');
const url = 'file://' + path.join(dir, 'index.html');
const pages = ['today', 'records', 'assets', 'review'];

const metricsFn = (phoneSel) => {
  const phone = document.querySelector(phoneSel), screen = phone.querySelector('.screen');
  const pr = phone.getBoundingClientRect();
  let minFont = 99, minFontText = '';
  const walker = document.createTreeWalker(phone, NodeFilter.SHOW_TEXT);
  while (walker.nextNode()) {
    const n = walker.currentNode; if (!n.textContent.trim()) continue;
    const el = n.parentElement, cs = getComputedStyle(el); if (cs.display === 'none' || cs.visibility === 'hidden') continue;
    if (el.closest('.status')) continue; // simulated system status bar
    const fs = parseFloat(cs.fontSize); if (fs < minFont) { minFont = fs; minFontText = n.textContent.trim().slice(0, 24); }
  }
  const small = [];
  phone.querySelectorAll('button, textarea, [tabindex="0"]').forEach((b) => {
    const r = b.getBoundingClientRect(); if (!r.width || getComputedStyle(b).display === 'none') return;
    if (r.bottom < pr.top || r.top > pr.bottom) return;
    const a = getComputedStyle(b, '::after'); let w = r.width, h = r.height;
    if (a.content !== 'none' && a.position === 'absolute') { w -= (parseFloat(a.left) || 0) + (parseFloat(a.right) || 0); h -= (parseFloat(a.top) || 0) + (parseFloat(a.bottom) || 0); }
    if (b.matches('.dev-col')) h = r.height; // tall column
    if (w < 43.5 || h < 43.5) small.push(`${(b.textContent.trim() || b.getAttribute('aria-label') || b.className).slice(0, 14)} ${Math.round(w)}x${Math.round(h)}`);
  });
  return { width: screen.clientWidth, scrollWidth: screen.scrollWidth, minFont, minFontText, smallTargets: small };
};

(async () => {
  const browser = await chromium.launch();
  const errors = [];
  const ctx = await browser.newContext({ viewport: { width: 1760, height: 1115 }, deviceScaleFactor: 1 });
  const page = await ctx.newPage();
  page.on('pageerror', (e) => errors.push(String(e))); page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  await page.goto(url + '?theme=' + theme + '&mode=overview'); await page.waitForTimeout(400);
  await page.screenshot({ path: path.join(dir, shotName('overview.png')) });
  for (const p of pages) await page.locator('#phone-' + p).screenshot({ path: path.join(dir, shotName(`${p}.png`)) });

  const result = { theme, browser: 'Chromium ' + browser.version(), generatedAt: new Date().toISOString(), desktopViewport: [1760, 1115], pages: {}, arithmetic: {}, errors };
  for (const p of pages) result.pages[p] = { desktop: await page.evaluate(metricsFn, '#phone-' + p), flows: [] };
  const flow = (p, name, ok, detail = '') => result.pages[p].flows.push({ name, passed: !!ok, detail });
  const text = (sel) => page.locator(sel).first().innerText();

  // Today: drafts banner -> review -> confirm updates totals here and in Records.
  flow('today', 'draft banner shows 2 pending', /2 条待确认/.test(await text('#phone-today .draft-banner')));
  flow('today', 'initial spend ¥136.50 / intake 1,480', (await text('#phone-today .spend-number')).replace(/\s/g, '') === '¥136.50' && (await text('#phone-today .intake-number')).startsWith('1,480'));
  await page.click('#phone-today .draft-banner'); await page.click('#phone-today .sheet-draft[data-draft-review="coffee"]');
  flow('today', 'draft review sheet lists account as needing confirmation', /待确认/.test(await text('#phone-today .detail-sheet')));
  flow('today', 'sheet fields grouped in inset card', await page.locator('#phone-today .detail-sheet .detail-group .detail-row').count() === 5);
  await page.click('#phone-today [data-draft-confirm="coffee"]');
  flow('today', 'confirm button shows saved state before closing', /已保存/.test(await text('#phone-today .solid-button.done')));
  flow('today', 'totals unchanged until sheet settles', (await text('#phone-today .spend-number')).replace(/\s/g, '') === '¥136.50');
  await page.waitForTimeout(800);
  const spendAfter = (await text('#phone-today .spend-number')).replace(/\s/g, '');
  flow('today', 'confirm coffee -> spend ¥154.50 and toast', spendAfter === '¥154.50' && await page.locator('#phone-today .toast').count() === 1, spendAfter);
  flow('records', 'confirmed draft leaves pinned area in sibling phone', (await text('#phone-records .pinned-head h3')).includes('1'));
  flow('records', 'confirmed record appears in 12月5日 timeline with tag', /瑞幸咖啡/.test(await text('#phone-records .day-group')) && await page.locator('#phone-records .day-group .tag').count() >= 1);
  flow('records', '12月5日 day summary updated to ¥154.50', /¥154\.50/.test(await text('#phone-records .day-summary')));
  await page.click('#phone-records [data-draft-dismiss="snack"]');
  flow('records', 'dismissed card animates out', await page.locator('#phone-records .draft-card.leaving').count() === 1);
  await page.waitForTimeout(450);
  flow('records', 'dismiss snack -> pinned area gone', await page.locator('#phone-records .pinned-drafts').count() === 0);
  flow('today', 'intake unchanged after dismiss (1,480)', (await text('#phone-today .intake-number')).startsWith('1,480'));
  flow('today', 'draft banner gone when nothing pending', await page.locator('#phone-today .draft-banner').count() === 0);
  flow('records', 'timeline spans 3 days', await page.locator('#phone-records .day-group').count() === 3);
  await page.click('#phone-records [data-filter="body"]');
  flow('records', 'body filter shows weight + Garmin summaries', (await page.locator('#phone-records .timeline-item').count()) === 4 && /Garmin 每日汇总/.test(await text('#phone-records .records-scroll')));
  await page.click('#phone-records [data-filter="all"]');
  flow('records', 'income shown in gain color', await page.locator('#phone-records .timeline-top .gain').count() === 1);

  // Assets
  for (const [id, start] of [['7d', '11月28日'], ['30d', '11月5日'], ['90d', '9月6日'], ['1y', '2025年12月5日'], ['ytd', '2025年12月31日'], ['all', '2025年3月1日']]) {
    await page.click(`#phone-assets [data-range="${id}"]`);
    flow('assets', `range ${id} names start ${start}`, (await text('#phone-assets .wealth-delta')).includes(start));
  }
  await page.click('#phone-assets [data-range="30d"]');
  flow('assets', '30d delta +¥8,240.00', /\+¥8,240\.00/.test(await text('#phone-assets .wealth-delta')));
  await page.focus('#phone-assets .trend-svg'); await page.keyboard.press('ArrowLeft');
  flow('assets', 'keyboard inspection moves readout', /12月\d+日 · ¥627,340\.00/.test(await text('#phone-assets .trend-readout')), await text('#phone-assets .trend-readout'));
  flow('assets', 'holding P&L colored (one gain, one loss)', await page.locator('#phone-assets .row-pnl.gain').count() === 1 && await page.locator('#phone-assets .row-pnl.loss').count() === 1);
  await page.click('#phone-assets [data-holding="csi300"]'); await page.waitForTimeout(450);
  const hs = await text('#phone-assets .sub-page');
  flow('assets', 'holding page: qty, cost, P&L', /62,500 份/.test(hs) && /¥261,000\.00/.test(hs) && /\+¥25,450\.00 · \+9\.8%/.test(hs), '');
  await page.click('#phone-assets .sub-page [data-set="back"]'); await page.waitForTimeout(350);
  await page.click('#phone-assets [data-set="add"]'); await page.waitForTimeout(450);
  await page.click('#phone-assets [data-action="close-sheet"]');
  flow('assets', 'sheet closes with exit animation', await page.locator('#phone-assets .sheet-backdrop.closing').count() === 1);
  await page.waitForTimeout(350);
  flow('assets', 'sheet removed after animation', await page.locator('#phone-assets .sheet-backdrop').count() === 0);

  // Review
  flow('review', 'week opens with an invitation to read, no rule-written headline', /让 AI 读一读这一周/.test(await text('#phone-review .rv-reading')) && await page.locator('#phone-review .review-observation').count() === 0);
  await page.click('#phone-review [data-rv-domain="finance"]'); await page.click('#phone-review [data-rv-domain="body"]'); await page.waitForTimeout(250);
  flow('review', 'category bars + prev markers rendered (5)', await page.locator('#phone-review .cat-row').count() === 5 && await page.locator('#phone-review .cat-bar i').count() === 5);
  flow('review', 'net worth change +¥1,833.50', /\+¥1,833\.50/.test(await text('#phone-review .review-section[aria-label="净资产变化"]')));
  flow('review', 'one intake day above goal (warn bar)', await page.locator('#phone-review .dev-col span.over').count() === 1);
  await page.click('#phone-review [data-intake-day="2"]');
  flow('review', 'day select shows 11月25日 2,080 above goal 80', /11月25日 · 2,080/.test(await text('#phone-review [data-intake-label]')) && /高于目标 80/.test(await text('#phone-review [data-intake-value]')));
  await page.fill('#phone-review .rv-ask input', '记一下：周三聚餐超了一点'); await page.press('#phone-review .rv-ask input', 'Enter'); await page.waitForTimeout(300);
  await page.click('#phone-review [data-period="month"]'); await page.waitForTimeout(250);
  flow('review', 'month view: open domains persist, calendar of 30 days', await page.locator('#phone-review .month-days span.under, #phone-review .month-days span.over').count() === 30);
  await page.click('#phone-review [data-period="week"]'); await page.waitForTimeout(250);
  flow('review', 'week note retained across period switch', /周三聚餐超了一点/.test(await text('#phone-review .rv-note blockquote')));

  // Conversation (Today phone)
  await page.click('#phone-today .conversation-button'); await page.fill('#phone-today .composer textarea', '午餐花了48元');
  await page.click('#phone-today [data-action="back-chat"]'); await page.click('#phone-today .conversation-button');
  flow('today', 'conversation draft retained across back and reopen', (await page.inputValue('#phone-today .composer textarea')) === '午餐花了48元');
  await page.click('#phone-today .send'); await page.waitForTimeout(450);
  await page.click('#phone-today [data-chat="consent-send"]'); await page.waitForTimeout(1300);
  flow('today', 'send (after consent) adds the user message, a reply and a record card', await page.locator('#phone-today .chat-message.user').count() === 1 && await page.locator('#phone-today .rec-card').count() === 1);
  await page.click('#phone-today [data-action="back-chat"]');

  if (theme === 'dark') {
    await page.click('[data-theme-choice="light"]'); await page.waitForTimeout(800);
    flow('today', 'header switch to light applies immediately', await page.evaluate(() => document.documentElement.dataset.mode) === 'light' && await page.evaluate(() => getComputedStyle(document.body).backgroundColor) === 'rgb(231, 231, 238)');
    await page.click('#phone-today [data-action="settings"]'); await page.waitForTimeout(500);
    flow('today', 'settings sheet shows appearance control with light selected', await page.locator('#phone-today .appearance-picker [data-theme-choice="light"].selected').count() === 1);
    await page.click('#phone-today .appearance-picker [data-theme-choice="system"]'); await page.waitForTimeout(450);
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.waitForFunction((m) => document.documentElement.dataset.mode === m, 'dark', { timeout: 2000 }).catch(() => {});  // the change event can lag under load
    flow('today', 'system choice follows device dark', await page.evaluate(() => document.documentElement.dataset.mode) === 'dark');
    await page.emulateMedia({ colorScheme: 'light' });
    await page.waitForFunction((m) => document.documentElement.dataset.mode === m, 'light', { timeout: 2000 }).catch(() => {});  // the change event can lag under load
    flow('today', 'system choice follows device light live', await page.evaluate(() => document.documentElement.dataset.mode) === 'light');
    flow('today', 'header picker mirrors settings choice', await page.locator('.theme-picker [data-theme-choice="system"].selected').count() === 1);
    await page.click('#phone-today .sub-page [data-set="back"]'); await page.waitForTimeout(400);
    await page.click('[data-theme-choice="dark"]'); await page.waitForTimeout(450);
  }

  // Liquid tab bar: lens follows the active tab; dock compacts while scrolling down and expands on scroll up.
  await page.click('#phone-records .nav-item[data-page="assets"]'); await page.waitForTimeout(700);
  const lens = await page.evaluate(() => { const l = document.querySelector('#phone-records .nav-lens').getBoundingClientRect(), a = document.querySelector('#phone-records .nav-item.active').getBoundingClientRect(); return Math.abs((l.left + l.width / 2) - (a.left + a.width / 2)); });
  flow('records', 'nav lens slides under the newly active tab', lens < 2, `offset ${lens.toFixed(1)}px`);
  await page.click('#phone-records .nav-item[data-page="records"]'); await page.waitForTimeout(700);
  await page.evaluate(async () => { const s = document.querySelector('#phone-records .screen'); for (let y = 0; y <= 400; y += 40) { s.scrollTop = y; s.dispatchEvent(new Event('scroll')); await new Promise((r) => setTimeout(r, 16)); } });
  await page.waitForTimeout(450);
  const compactH = await page.evaluate(() => document.querySelector('#phone-records .nav-item').getBoundingClientRect().height);
  flow('records', 'dock compacts on downward scroll, targets stay >= 44px', await page.locator('#phone-records.dock-compact').count() === 1 && compactH >= 44, `${compactH}px`);
  await page.locator('#phone-records').screenshot({ path: path.join(dir, shotName('records-dock-compact.png')) });
  await page.evaluate(() => { const s = document.querySelector('#phone-records .screen'); s.scrollTop = 300; s.dispatchEvent(new Event('scroll')); });
  flow('records', 'dock expands on upward scroll', await page.locator('#phone-records.dock-compact').count() === 0);
  await page.evaluate(() => { const s = document.querySelector('#phone-records .screen'); s.scrollTop = 0; s.dispatchEvent(new Event('scroll')); });

  // Regression: opening sheets and toasts must not scroll the phone frame itself.
  flow('today', 'phone frame never scrolls (sheet/toast focus)', await page.evaluate(() => [...document.querySelectorAll('.phone')].every((p) => p.scrollTop === 0 && p.scrollLeft === 0)));

  // Arithmetic from fixtures
  result.arithmetic = await page.evaluate(() => {
    const sum = (a) => a.reduce((s, x) => s + x, 0), wk = NW.review.week, mo = NW.review.month;
    const hv = NW.holdings.map((h) => h.qty * h.price / 100), pos = NW.accounts.filter((a) => a.minor > 0).reduce((s, a) => s + a.minor, 0) + sum(hv);
    return {
      positiveAssets: pos, debt: 1800000, netWorth: pos - 1800000, netWorthOk: pos - 1800000 === 62845000,
      weekCatsOk: sum(wk.cats.map((c) => c[1])) === wk.spend && sum(wk.cats.map((c) => c[2])) === wk.prevSpend,
      monthCatsOk: sum(mo.cats.map((c) => c[1])) === mo.spend && sum(mo.cats.map((c) => c[2])) === mo.prevSpend,
      weekNetOk: wk.holdingsChange + wk.accountsChange === wk.netChange && sum(wk.holdingMoves.map((m) => m[1])) === wk.holdingsChange,
      monthNetOk: mo.holdingsChange + mo.accountsChange === mo.netChange && sum(mo.holdingMoves.map((m) => m[1])) === mo.holdingsChange,
      weekIntakeAvg: sum(wk.intake) / 7, monthIntakeAvg: sum(mo.intake) / mo.intake.length, monthDays: mo.intake.length,
      rangesEndAtNetWorth: NW.ranges.every((r) => r.values.at(-1) === 62845000)
    };
  });

  // Reset and capture a draft-state overview for docs, plus scrolled Review/Records.
  await page.goto(url + '?theme=' + theme + '&mode=overview'); await page.waitForTimeout(300);
  await page.evaluate(() => { document.querySelector('#phone-review .screen').scrollTop = 600; });
  await page.locator('#phone-review').screenshot({ path: path.join(dir, shotName('review-scrolled.png')) });
  await page.evaluate(() => { document.querySelector('#phone-records .screen').scrollTop = 520; });
  await page.locator('#phone-records').screenshot({ path: path.join(dir, shotName('records-scrolled.png')) });
  await page.click('#phone-today .draft-banner'); await page.click('#phone-today .sheet-draft[data-draft-review="coffee"]');
  await page.waitForTimeout(500);
  await page.locator('#phone-today').screenshot({ path: path.join(dir, shotName('today-draft-review.png')) });
  const box = await page.locator('#phone-today [data-draft-confirm="coffee"]').boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2); await page.mouse.down(); await page.waitForTimeout(250);
  await page.locator('#phone-today').screenshot({ path: path.join(dir, shotName('today-confirm-pressed.png')) });
  await page.mouse.up(); await page.waitForTimeout(150);
  await page.locator('#phone-today').screenshot({ path: path.join(dir, shotName('today-confirm-saved.png')) });
  await page.waitForTimeout(1000);
  await page.locator('#phone-today').screenshot({ path: path.join(dir, shotName('today-saved-toast.png')) });
  result.frameScrollAfterToast = await page.evaluate(() => document.querySelector('#phone-today').scrollTop);
  await page.click('#phone-records [data-draft-review="snack"] >> nth=0'); await page.waitForTimeout(500);
  await page.locator('#phone-records').screenshot({ path: path.join(dir, shotName('records-draft-sheet.png')) });

  // Mobile widths: metrics for each page at 390 and 360.
  result.mobile = {};
  for (const w of [390, 360]) {
    const m = await browser.newPage({ viewport: { width: w, height: 1200 } });
    m.on('pageerror', (e) => errors.push(String(e)));
    for (const p of pages) {
      await m.goto(`${url}?theme=${theme}&mode=focus&page=${p}`); await m.waitForTimeout(250);
      const met = await m.evaluate(metricsFn, '#phone-today');
      met.docOverflow = await m.evaluate(() => document.documentElement.scrollWidth > innerWidth);
      result.mobile[`${w}-${p}`] = met;
      if (p === 'today' || w === 360) await m.screenshot({ path: path.join(dir, shotName(`mobile-${w}-${p}.png`)), fullPage: true });
    }
    await m.close();
  }
  await browser.close();
  fs.writeFileSync(path.join(dir, `verification-${theme}.json`), JSON.stringify(result, null, 2) + '\n');
  const failed = Object.entries(result.pages).flatMap(([p, v]) => v.flows.filter((f) => !f.passed).map((f) => `${p}: ${f.name} ${f.detail}`));
  console.log(JSON.stringify({ errors, failed, arithmetic: result.arithmetic,
    metrics: Object.fromEntries([...Object.entries(result.pages).map(([p, v]) => [p, v.desktop]), ...Object.entries(result.mobile)].map(([k, v]) => [k, { minFont: v.minFont, minText: v.minFontText, overflow: v.scrollWidth > v.width || v.docOverflow, small: v.smallTargets }])) }, null, 1));
})();
