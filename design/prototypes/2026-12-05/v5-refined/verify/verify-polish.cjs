// Verify the audit fixes: the parallax light field never exposes its edge on long pages, the weekly
// event grid reads without hover (weekday header, counts on every logged day for quantities, plain
// summaries), and sheets dismiss by swiping the handle or title bar, per theme.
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
  const A = '#phone-assets', V = '#phone-review';
  await page.goto(`file://${dir}/index.html?mode=overview&theme=${theme}`); await wait(500);

  // Parallax: resolve max(<px>, <-6%>) against the layer height and compare with the overhang (top).
  const travel = await page.evaluate(() => ['today', 'records', 'assets', 'review'].map((id) => {
    const ph = document.getElementById(`phone-${id}`), s = ph.querySelector('.screen'); s.scrollTop = s.scrollHeight; s.dispatchEvent(new Event('scroll'));
    const cs = getComputedStyle(ph, '::before'), h = parseFloat(cs.height), over = -parseFloat(cs.top);
    const nums = [...cs.translate.matchAll(/(-?[\d.]+)(px|%)/g)].slice(1).map(([, v, u]) => (u === '%' ? (parseFloat(v) / 100) * h : parseFloat(v)));
    const t = nums.length > 1 ? Math.max(...nums) : nums[0] || 0;
    return { id, travel: Math.round(t), overhang: Math.round(over), ok: -t < over };
  }));
  flow('parallax travel stays inside the overhang on all four tabs at full scroll', travel.every((x) => x.ok), JSON.stringify(travel));
  await wait(200); await page.locator('#phone-records').screenshot({ path: shot('polish-records-bottom.png') });

  // Event grid (Review, week)
  await page.evaluate(() => { const s = document.querySelector('#phone-review .screen'); s.scrollTop = 0; s.dispatchEvent(new Event('scroll')); }); await wait(300);
  await page.click(`${V} [data-rv-domain="events"]`); await wait(300);
  const grid = await page.evaluate(() => {
    const card = [...document.querySelectorAll('#phone-review .ext-card, #phone-review section, #phone-review div')].find((e) => e.querySelector(':scope > .ext-dots-head'));
    if (!card) return null;
    const rows = [...card.querySelectorAll('.ext-dots:not(.ext-dots-head)')].map((r) => ({ label: r.querySelector('.ext-dots-label').textContent, cells: [...r.querySelectorAll('.ext-dots-row i')].map((i) => (i.classList.contains('on') ? i.textContent || '•' : '')), sum: r.querySelector('.ext-dots-sum').textContent, aria: r.querySelector('.ext-dots-row').getAttribute('aria-label') }));
    return { head: [...card.querySelectorAll('.ext-dots-head b')].map((b) => b.textContent).join(''), rows };
  });
  flow('weekday header 一…日 above the grid', grid?.head === '一二三四五六日', JSON.stringify(grid?.head));
  const aligned = await page.evaluate(() => { const hs = [...document.querySelectorAll('#phone-review .ext-dots-head b')].map((b) => b.getBoundingClientRect()), cs = [...document.querySelectorAll('#phone-review .ext-dots:not(.ext-dots-head) .ext-dots-row')][0]?.querySelectorAll('i'); return hs.length === 7 && cs && [...cs].every((c, i) => Math.abs((c.getBoundingClientRect().left + c.getBoundingClientRect().width / 2) - (hs[i].left + hs[i].width / 2)) < 1.5); });
  flow('weekday labels sit over their cells', aligned);
  const coffee = grid?.rows.find((r) => r.label === '咖啡'), head = grid?.rows.find((r) => r.label === '头疼');
  flow('coffee shows the count on every logged day, including 1', coffee?.cells.join(',') === '2,1,2,1,1,,2', JSON.stringify(coffee?.cells));
  flow('headache marks days without numbers', head?.cells.join(',') === ',•,,,•,,', JSON.stringify(head?.cells));
  flow('summaries say unit and comparison in words', /^9 杯比上周少 3$/.test(coffee?.sum) && /^2 天比上周少 1$/.test(head?.sum), `${coffee?.sum} | ${head?.sum}`);
  flow('screen readers get each day', /咖啡：周一 2 杯，周二 1 杯/.test(coffee?.aria || '') && /头疼：周一 无，周二 有/.test(head?.aria || ''));
  await page.evaluate(() => document.querySelector('#phone-review .ext-dots-head')?.scrollIntoView({ block: 'center' })); await wait(200);
  await page.locator(V).screenshot({ path: shot('polish-event-grid.png') });

  // Swipe to dismiss
  await page.evaluate(() => { const s = document.querySelector('#phone-assets .screen'); s.scrollTop = 0; s.dispatchEvent(new Event('scroll')); }); await wait(600);
  const drag = async (sel, dy, ms = 300) => {
    const b = await page.locator(sel).first().boundingBox(), x = b.x + b.width / 2, y = b.y + b.height / 2;
    await page.mouse.move(x, y); await page.mouse.down(); const steps = 8;
    for (let i = 1; i <= steps; i++) { await page.mouse.move(x, y + (dy * i) / steps); if (ms) await wait(ms / steps); }
    await page.mouse.up();
  };
  const sheetOpen = async () => page.locator(`${A} .sheet-backdrop:not(.closing)`).count();
  // Opens the Assets add sheet, first closing a sheet a failed step left open (so later checks still run).
  const openAdd = async () => { if (await sheetOpen()) { await page.click(`${A} [data-action="close-sheet"]`); await wait(450); } await page.click(`${A} [data-set="add"]`); await wait(450); };
  await openAdd();
  await drag(`${A} .sheet-handle`, 50); await wait(450);
  flow('a short slow drag springs back and keeps the sheet', await sheetOpen() === 1 && await page.evaluate(() => document.querySelector('#phone-assets .detail-sheet').style.transform === ''));
  await drag(`${A} .detail-title h3`, 160); await wait(450);
  flow('dragging the title bar past 100px closes the sheet', await sheetOpen() === 0);
  await openAdd();
  // Headless mouse moves take ~80ms each, too slow for a flick; dispatch pointer events 8ms apart.
  await page.evaluate(async () => {
    const h = document.querySelector('#phone-assets .sheet-handle'), r = h.getBoundingClientRect(), x = r.x + r.width / 2, y = r.y + r.height / 2;
    const fire = (type, dy) => h.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerId: 7, clientX: x, clientY: y + dy, pointerType: 'touch' }));
    const frame = () => new Promise((res) => setTimeout(res, 8));  // headless frames take ~70ms; a device frame is ~16ms
    fire('pointerdown', 0); for (const dy of [15, 30, 45, 60]) { await frame(); fire('pointermove', dy); } fire('pointerup', 60);
  });
  await wait(450);
  flow('a quick flick closes the sheet', await sheetOpen() === 0);
  await openAdd();
  await drag(`${A} .detail-sheet .set-row`, 160); await wait(450);
  flow('dragging sheet content does not move or close the sheet', await sheetOpen() === 1);
  await page.click(`${A} [data-action="close-sheet"]`); await wait(450);
  flow('the close button still works', await sheetOpen() === 0);

  // ---------- R0: former placeholders now work ----------
  await page.goto(`file://${dir}/index.html?mode=overview&theme=${theme}`); await wait(500);
  const T = '#phone-today', R = '#phone-records';
  await page.evaluate(() => NSUI.openSettings(document.getElementById('phone-today'))); await wait(400);
  await page.click(`${T} [data-set="conn"][data-id="webdav"]`); await wait(700);
  flow('the WebDAV row opens backup and restore (with the staged restore)', await page.locator(`${T} .sub-page[data-page-id="backup"]`).count() === 1);
  await page.click(`${T} [data-nf="b-clear"]`); await wait(450); await page.click(`${T} [data-nf="b-clear-ok"]`); await wait(600);
  flow('clearing WebDAV asks first, then shows the unset state', /未设置[\s\S]*设置 WebDAV/.test(await page.locator(`${T} .sub-page:last-of-type`).innerText()));
  await page.click(`${T} .sub-page:last-of-type [data-set="back"]`); await wait(400);
  await page.click(`${T} [data-set="conn"][data-id="scale"]`); await wait(450); await page.click(`${T} [data-set="scale-measure"]`); await wait(300);
  flow('scale: waiting state, then a reading', /请赤脚站上体脂秤/.test(await page.locator(`${T} .detail-sheet`).innerText()));
  await wait(1800);
  flow('scale reading: 68.3 kg · 体脂率 21.2%', /68\.3[\s\S]*体脂率[\s\S]*21\.2%/.test(await page.locator(`${T} .detail-sheet`).innerText()));
  await page.click(`${T} [data-set="scale-save"]`); await wait(600);
  flow('saving writes today\'s weight record', await page.evaluate(() => NW.days[0].records.some((r) => r.kind === 'body' && r.value === '68.3 kg')));
  await page.evaluate(() => { NSUI.state.garmin.ok = true; }); await page.click(`${T} [data-set="conn"][data-id="garmin"]`); await wait(450); await page.click(`${T} [data-set="garmin-backfill"]`); await wait(1600);
  flow('Garmin backfill covers the last year', await page.evaluate(() => NSUI.state.garmin.history === '近 1 年 · 365 天'));
  await page.click('[data-scenario="error"]'); await wait(400);
  await page.click(`#phone-assets .state-banner [data-st="retry-quotes"]`); await wait(1200);
  flow('quote retry: progress, then the failure banner clears', await page.locator('#phone-assets .state-banner').count() === 0);
  await page.click('[data-scenario="normal"]'); await wait(300);
  await page.click(`#phone-assets [data-holding="ndx100"]`); await wait(450);
  await page.click(`#phone-assets [data-dt="unlink"]`); await wait(400); await page.click(`#phone-assets [data-dt="unlink-ok"]`); await wait(600);
  flow('unlinking a holding makes its price manual, and it can be relinked', /手动 · 12月4日收盘/.test(await page.locator('#phone-assets .sub-page:last-of-type').innerText()) && await page.locator('#phone-assets [data-dt="relink"]').count() === 1);
  await page.click(`#phone-assets .sub-page:last-of-type [data-dt="edit-holding"]`); await wait(400);
  await page.fill(`#phone-assets [data-dtf="hrename"]`, '纳指100'); await page.click(`#phone-assets [data-dt="hrename-save"]`); await wait(600);
  flow('holding rename saves (code stays linked)', await page.evaluate(() => NW.holdings.find((h) => h.id === 'ndx100').name === '纳指100'));
  await browser.close();
  fs.writeFileSync(path.join(dir, `verification-polish-${theme}.json`), JSON.stringify({ theme, errors, flows }, null, 2) + '\n');
  console.log(JSON.stringify({ errors, failed: flows.filter((f) => !f.passed), passed: flows.filter((f) => f.passed).length }, null, 1));
})();
