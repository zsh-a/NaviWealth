// Verify component convergence: rendered metrics of every row, section title and note variant must
// collapse to one value set; plus the converted sheets (drafts, composition, attach, history, date jump).
const { chromium, protoDir } = require('./lib.cjs');
const fs = require('fs'), path = require('path');
const dir = require('./lib.cjs').dirArg(), theme = process.argv[3] || 'dark';
const shot = (n) => path.join(dir, theme === 'dark' ? n : n.replace(/\.png$/, '-light.png'));
(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1760, height: 1115 } });
  const errors = [], flows = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  const flow = (name, ok, detail = '') => flows.push({ name, passed: !!ok, detail });
  const wait = (ms) => page.waitForTimeout(ms);
  const T = '#phone-today', R = '#phone-records', A = '#phone-assets', V = '#phone-review';
  await page.goto(`file://${dir}/index.html?mode=overview&theme=${theme}`); await wait(500);

  // Open one surface of each kind across the four phones, then measure all at once.
  await page.click(`${T} [data-action="settings"]`); await wait(400);
  await page.click(`${T} [data-ext="manage"]`); await wait(400);
  await page.click(`${T} .ext-row-main[data-id="caffeine"]`); await wait(400);
  await page.locator(T).screenshot({ path: shot('unify-ext-detail.png') });
  await page.click(`${A} [data-account="cmb"]`); await wait(400);
  await page.click(`${R} .draft-card-main`); await wait(450);
  flow('draft check uses the template (hero + pending tag + 5 facts)', await page.locator(`${R} .detail-sheet .dt-hero`).count() === 1 && await page.locator(`${R} .detail-sheet .dt-hero .tag.warn`).count() === 1 && await page.locator(`${R} .detail-sheet .detail-row`).count() === 5);
  await page.locator(R).screenshot({ path: shot('unify-draft.png') });
  const m = await page.evaluate(() => {
    const val = (sel, prop, pseudo) => [...new Set([...document.querySelectorAll(sel)].filter((e) => e.getBoundingClientRect().width).map((e) => getComputedStyle(e, pseudo)[prop]))];
    const rows = '.set-row, .record-row, .asset-row, .sheet-draft, .ext-row, .draft-card-main';
    return {
      rowTitle: val(`:is(${rows}) .row-title`, 'fontSize'), rowSub: val(`:is(${rows}) .row-sub`, 'fontSize'),
      rowIcon: val(`:is(${rows}) .row-icon`, 'width'), rowMinH: val(rows.split(', ').map((r) => `${r}:not(.ext-row .set-row)`).join(', '), 'minHeight'),
      section: val('.set-group-title, .sheet-section', 'fontSize').concat(val('.set-group-title, .sheet-section', 'fontWeight')),
      sectionColor: val('.set-group-title, .sheet-section', 'color'),
      note: val('.set-note, .ext-text.muted, .ext-foot, .field-hint, .garmin-note, .chat-footnote', 'fontSize'),
      noteColor: val('.set-note, .ext-text.muted, .ext-foot, .field-hint, .garmin-note', 'color'),
      kv: val('.detail-row', 'fontSize')
    };
  });
  flow('row titles share one size', m.rowTitle.length === 1, m.rowTitle.join(','));
  flow('row subtitles share one size', m.rowSub.length === 1, m.rowSub.join(','));
  flow('row glyph discs share one size', m.rowIcon.length === 1, m.rowIcon.join(','));
  flow('rows share one minimum height', m.rowMinH.length === 1, m.rowMinH.join(','));
  flow('section titles share one size, weight and color', m.section.length === 2 && m.sectionColor.length === 1, `${m.section} ${m.sectionColor}`);
  flow('muted notes share one size and color', m.note.length === 1 && m.noteColor.length === 1, `${m.note} ${m.noteColor}`);
  flow('key-value rows share one size', m.kv.length === 1, m.kv.join(','));
  flow('ext detail shows source once and running state', !/由 AI 生成 · AI 生成/.test(await page.locator(`${T} .sub-page:last-of-type`).innerText()) && /运行中/.test(await page.locator(`${T} .sub-page:last-of-type .dt-hero`).innerText()));
  flow('account history rows match Today rows (glyph disc)', await page.locator(`${A} .sub-page .dt-hist-row .row-icon`).count() === await page.locator(`${A} .sub-page .dt-hist-row`).count());
  await page.click(`${R} [data-action="close-sheet"]`); await wait(300);

  // Converted sheets and the date jump
  await page.click(`${A} .sub-page [data-set="back"]`); await wait(350);
  await page.click(`${A} .alloc-bar`); await wait(600);
  flow('allocation page: hero, three-segment bar, three legend keys', await page.locator(`${A} .sub-page .dt-hero`).count() === 1 && await page.locator(`${A} .sub-page .alloc-bar span`).count() === 3 && await page.locator(`${A} .sub-page .alloc-key`).count() === 3);
  await page.locator(A).screenshot({ path: shot('unify-composition.png') });
  await page.click(`${A} .sub-page [data-set="back"]`); await wait(400);
  await page.click(`${R} [data-action="calendar"]`); await wait(450);
  await page.click(`${R} .dp-day[data-k="2026-12-03"]`); await wait(150); await page.click(`${R} [data-nf="date-ok"]`);
  // Settled when the heading reaches the top, or the list cannot scroll further (the last day is short).
  const settled = await page.waitForFunction(() => { const s = document.querySelector('#phone-records .screen'), g = s.querySelector('.day-group[aria-label="12月3日"]'), top = g.getBoundingClientRect().top - s.getBoundingClientRect().top;
    return Math.abs(top) < 40 || (s.scrollTop >= s.scrollHeight - s.clientHeight - 2 && top >= 0 && top < s.clientHeight - 80); }, null, { timeout: 4000 }).then(() => true, () => false);
  flow('date jump scrolls the timeline to 12月3日 (heading on screen)', settled);
  await page.click(`${V} .conversation-button`); await wait(350);
  await page.click(`${V} [data-action="attach"]`); await wait(450);
  flow('attach menu uses shared rows with glyphs', await page.locator(`${V} .detail-sheet .set-row .row-icon`).count() === 2);
  await page.click(`${V} [data-action="close-sheet"]`); await wait(300);
  await page.click(`${V} [data-action="history"]`); await wait(450);
  flow('conversation list uses shared rows', await page.locator(`${V} .detail-sheet .set-row`).count() === 1);
  await page.locator(V).screenshot({ path: shot('unify-history.png') });
  await browser.close();
  fs.writeFileSync(path.join(dir, `verification-unify-${theme}.json`), JSON.stringify({ theme, errors, flows, metrics: m }, null, 2) + '\n');
  console.log(JSON.stringify({ errors, failed: flows.filter((f) => !f.passed), passed: flows.filter((f) => f.passed).length, metrics: m }, null, 1));
})();
