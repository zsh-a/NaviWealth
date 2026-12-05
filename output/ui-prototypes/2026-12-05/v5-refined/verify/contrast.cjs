// Measure text contrast against the real rendered background (text hidden, pixels sampled under each text box).
const { chromium, protoDir } = require('./lib.cjs');
const dir = require('./lib.cjs').dirArg();
const theme = process.argv[3] || 'dark';
(async () => {
  const b = await chromium.launch(); const p = await b.newPage({ viewport: { width: 1760, height: 1115 } });
  await p.goto('file://' + dir + '/index.html?mode=overview&theme=' + theme); await p.addStyleTag({ content: '*{animation:none!important;transition:none!important}' }); await p.waitForTimeout(400);
  // State catalog: first use, offline, and error (with a failed conversation turn on Review).
  const sc = process.env.STATES ? 'empty' : process.env.STATESOFF ? 'offline' : process.env.STATESERR ? 'error' : '';
  if (sc) {
    await p.click(`[data-scenario="${sc}"]`); await p.waitForTimeout(400);
    if (sc === 'error') {
      await p.click('#phone-review .conversation-button'); await p.waitForTimeout(300);
      await p.fill('#phone-review .composer textarea', '体重68.2'); await p.click('#phone-review .send'); await p.waitForTimeout(300);
      await p.click('#phone-review [data-chat="consent-send"]'); await p.waitForTimeout(1000);
    }
  }
  if (process.env.PLATFORM) {
    await p.click('#phone-assets [data-account="card"]'); await p.waitForTimeout(500);
    await p.evaluate(() => document.querySelector('#phone-assets .ext-detail-section')?.scrollIntoView({ block: 'center' }));
    await p.evaluate(() => NXUI.openManagement(document.getElementById('phone-records'))); await p.waitForTimeout(400);
    await p.click('#phone-records [data-ext="detail"][data-id="subs"]'); await p.waitForTimeout(500);
    await p.evaluate(() => { const s = document.querySelector('#phone-records .sub-page:last-of-type .sub-body'); s.scrollTop = 420; });
    await p.waitForTimeout(300);
  }
  if (process.env.AI) {
    await p.click('#phone-review [data-rv="generate"]'); await p.waitForTimeout(300);
    if (await p.locator('#phone-review [data-rv="consent"]').count()) await p.click('#phone-review [data-rv="consent"]');
    await p.waitForTimeout(1300);
    await p.click('#phone-assets .conversation-button'); await p.waitForTimeout(300);
    await p.fill('#phone-assets .composer textarea', '昨天买了 1000 份中证500ETF，5.912，招行付的，手续费 5 块'); await p.click('#phone-assets .send'); await p.waitForTimeout(300);
    if (await p.locator('#phone-assets [data-chat="consent-send"]').count()) await p.click('#phone-assets [data-chat="consent-send"]');
    await p.waitForTimeout(1100);
    await p.click('#phone-today .conversation-button'); await p.waitForTimeout(300);
  }
  if (process.env.ALLOC) {
    await p.evaluate(() => { document.querySelector('#phone-today .alloc')?.scrollIntoView({ block: 'center' }); });
    await p.evaluate(() => { const ph = document.getElementById('phone-records'); NAL.open(ph); });
    await p.click('#phone-review [data-period="month"]'); await p.waitForTimeout(400);
    await p.evaluate(() => { document.querySelector('#phone-review .cashflow')?.scrollIntoView({ block: 'start' }); window.__nv.render(document.getElementById('phone-assets'), 'assets'); document.querySelector('#phone-assets .alloc')?.scrollIntoView({ block: 'center' }); });
    await p.waitForTimeout(600);
  }
  if (process.env.IMPORT) {
    await p.evaluate(() => { NIMP.open(document.getElementById('phone-today')); NIMP.open(document.getElementById('phone-records')); });
    await p.waitForTimeout(700);
    await p.click('#phone-records [data-imp="toggle"][data-id="r1"]'); await p.waitForTimeout(500);
    await p.evaluate(() => { const b = document.querySelector('#phone-today .imp-filters'); b?.scrollIntoView({ block: 'start' }); });
  }
  if (process.env.FORMS) {
    await p.evaluate(() => { NSec.openModel(document.getElementById('phone-today')); NSec.openBackup(document.getElementById('phone-assets')); });
    await p.click('#phone-records [data-action="calendar"]'); await p.waitForTimeout(300);
    await p.evaluate(() => NSUI.openSettings(document.getElementById('phone-review'))); await p.waitForTimeout(300); await p.click('#phone-review [data-page="you"]'); await p.waitForTimeout(300);
    await p.click('#phone-review .sub-page:last-of-type [data-nf="you-alg"]'); await p.waitForTimeout(500);
  }
  if (process.env.BUTTONS) {
    await p.click('#phone-today .draft-banner'); await p.waitForTimeout(250); await p.click('#phone-today .sheet-draft[data-draft-review="coffee"]'); await p.waitForTimeout(300);
    
    await p.click('#phone-review .conversation-button'); await p.waitForTimeout(200); await p.fill('#phone-review .composer textarea', '午餐吃了鸡肉藜麦饭，花了48元，招行付的');
    await p.click('#phone-review .send'); await p.waitForTimeout(300); await p.click('#phone-review [data-chat="consent-send"]'); await p.waitForTimeout(1000);
    await p.evaluate(() => document.querySelector('#phone-review .rec-actions')?.scrollIntoView({ block: 'center' })); await p.waitForTimeout(200);
  }
  if (process.env.CHAT) {
    for (const [ph, msg] of [['today', '午餐吃了鸡肉藜麦饭，花了48元，招行付的'], ['records', '午餐花了48元'], ['assets', '今天早上体重68.2']]) {
      await p.click(`#phone-${ph} .conversation-button`); await p.waitForTimeout(200);
      await p.fill(`#phone-${ph} .composer textarea`, msg); await p.click(`#phone-${ph} .send`); await p.waitForTimeout(300);
      await p.click(`#phone-${ph} [data-chat="consent-send"]`); await p.waitForTimeout(1000);
    }
  }
  if (process.env.DETAIL) {
    await p.click('#phone-assets [data-account="cmb"]'); await p.waitForTimeout(300);
    await p.click('#phone-records [data-record="lunch-payment"]'); await p.waitForTimeout(300);
    await p.evaluate(() => { NDUI.openHolding(document.getElementById('phone-today'), 'csi300'); NDUI.openAccount(document.getElementById('phone-review'), 'card'); });
    await p.waitForTimeout(500);
  }
  if (process.env.PAGES) {
    await p.click('#phone-today [data-action="settings"]'); await p.waitForTimeout(300);
    await p.evaluate(() => { NSUI.openSettings(document.getElementById('phone-records')); NSUI.openSettings(document.getElementById('phone-assets')); NSUI.openSettings(document.getElementById('phone-review')); });
    await p.waitForTimeout(300);
    await p.click('#phone-records .sub-page [data-page="dataflow"]'); await p.click('#phone-assets .sub-page [data-page="you"]'); await p.click('#phone-review .sub-page [data-page="memories"]'); await p.waitForTimeout(500);
  }
  const items = await p.evaluate(([DOCK, BUTTONS]) => { const out = []; document.querySelectorAll('.phone').forEach((ph) => { const pr = ph.getBoundingClientRect(); const w = document.createTreeWalker(ph, NodeFilter.SHOW_TEXT); while (w.nextNode()) { const n = w.currentNode; if (!n.textContent.trim()) continue; const el = n.parentElement; if (el.closest('[aria-disabled="true"]')) continue; const BTN = '.solid-button,.tonal-button,.ghost-button,.choice-chips button.selected,.toast-action'; if (BUTTONS ? !el.closest(BTN) : el.closest('.status,.solid-button,.conversation-button')) continue; const cs = getComputedStyle(el); const r = document.createRange(); r.selectNodeContents(n); const box = r.getBoundingClientRect(); if (!box.width || box.top < pr.top || box.bottom > pr.bottom) continue; if (BUTTONS) { out.push({ page: ph.id.slice(6), text: n.textContent.trim().slice(0, 14), color: cs.color, size: parseFloat(cs.fontSize), opacity: cs.opacity, box: [box.x, box.y, box.width, box.height] }); continue; } const pg = ph.querySelector('.sub-page:last-of-type'), sh = ph.querySelector('.detail-sheet'), chatEl = ph.querySelector('.chat-screen'); if (chatEl) { if (!el.closest('.chat-messages')) continue; } else if (sh) { if (!el.closest('.detail-sheet')) continue; } else if (pg ? (el.closest('.sub-page') !== pg) : (DOCK ? !el.closest('.dock') : box.bottom > pr.bottom - 110)) continue; out.push({ page: ph.id.slice(6), text: n.textContent.trim().slice(0, 14), color: cs.color, size: parseFloat(cs.fontSize), opacity: cs.opacity, box: [box.x, box.y, box.width, box.height] }); } }); return out; }, [!!process.env.DOCK, !!process.env.BUTTONS]);
  await p.addStyleTag({ content: '.phone *{color:transparent!important;text-shadow:none!important}' }); await p.waitForTimeout(100);
  const shot = await p.screenshot();
  const dec = await b.newPage({ viewport: { width: 10, height: 10 } });
  const img = await dec.evaluate(async (b64) => { const im = new Image(); im.src = 'data:image/png;base64,' + b64; await im.decode(); const c = document.createElement('canvas'); c.width = im.width; c.height = im.height; const x = c.getContext('2d'); x.drawImage(im, 0, 0); return { width: im.width, data: Array.from(x.getImageData(0, 0, im.width, im.height).data) }; }, shot.toString('base64'));
  const lin = (c) => { c /= 255; return c <= .03928 ? c / 12.92 : ((c + .055) / 1.055) ** 2.4; }, L = (r, g, b) => .2126 * lin(r) + .7152 * lin(g) + .0722 * lin(b);
  const res = items.map((it) => { const [x, y, w, h] = it.box; let worst = 99, bg; for (const fx of [.1, .5, .9]) for (const fy of [.3, .7]) { const px = Math.round(x + w * fx), py = Math.round(y + h * fy), i = (py * img.width + px) * 4; const br = img.data[i], bgc = img.data[i + 1], bb = img.data[i + 2]; const m = it.color.match(/[\d.]+/g).map(Number); const a = m[3] ?? 1; const tr = m[0] * a + br * (1 - a), tg = m[1] * a + bgc * (1 - a), tb = m[2] * a + bb * (1 - a); const l1 = L(tr, tg, tb), l2 = L(br, bgc, bb); const c = (Math.max(l1, l2) + .05) / (Math.min(l1, l2) + .05); if (c < worst) { worst = c; bg = [br, bgc, bb]; } } return { ...it, contrast: +worst.toFixed(2), bg }; });
  const low = res.filter((r) => r.contrast < 4.5).sort((a, b) => a.contrast - b.contrast);
  console.log('checked', res.length, 'below 4.5:', low.length); low.slice(0, 25).forEach((r) => console.log(r.page, r.size + 'px', r.contrast, JSON.stringify(r.text), r.bg.join(',')));
  await b.close();
})();
