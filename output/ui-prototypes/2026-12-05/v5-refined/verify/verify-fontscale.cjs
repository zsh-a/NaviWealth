// Verify layouts at Android font scales 1.15 and 1.3 (text scales like sp; layout stays in dp).
// For each key screen it reports text running past the phone edge, clipped text (overflow without an
// ellipsis), truncated money values, wrapped labels in pill controls, and overlapping row parts.
// Usage: node verify/verify-fontscale.cjs [dir] [theme] [scales=1.15,1.3]
const { chromium } = require('./lib.cjs');
const fs = require('fs'), path = require('path');
const dir = require('./lib.cjs').dirArg(), theme = process.argv[3] || 'dark';
const scales = (process.argv[4] || '1.15,1.3').split(',');
const T = '#phone-today', R = '#phone-records', A = '#phone-assets', V = '#phone-review';
const SCREENS = [
  { name: 'today', phone: T },
  { name: 'records', phone: R },
  { name: 'assets', phone: A },
  { name: 'review', phone: V },
  { name: 'settings', phone: V, steps: async (p) => { await p.evaluate(() => NSUI.openSettings(document.getElementById('phone-review'))); } },
  { name: 'model account', phone: V, steps: async (p) => { await p.evaluate(() => NSec.openModel(document.getElementById('phone-review'))); } },
  { name: 'account detail', phone: A, steps: async (p) => { await p.click(`${A} [data-account="cmb"]`); } },
  { name: 'holding detail', phone: A, steps: async (p) => { await p.click(`${A} [data-holding="csi300"]`); } },
  { name: 'record sheet', phone: R, steps: async (p) => { await p.click(`${R} [data-record="lunch-payment"]`); } },
  { name: 'trade proposal card', phone: A, steps: async (p) => {
    await p.click(`${A} .conversation-button`); await p.waitForTimeout(300);
    await p.fill(`${A} .composer textarea`, '昨天买了 1000 份中证500ETF，5.912，招行付的，手续费 5 块'); await p.click(`${A} .send`); await p.waitForTimeout(300);
    if (await p.locator(`${A} [data-chat="consent-send"]`).count()) await p.click(`${A} [data-chat="consent-send"]`);
    await p.waitForTimeout(1000); } },
  { name: 'import review', phone: A, steps: async (p) => { await p.evaluate(() => NIMP.open(document.getElementById('phone-assets'))); } },
  { name: 'import duplicate sheet', phone: A, steps: async (p) => { await p.evaluate(() => NIMP.open(document.getElementById('phone-assets'))); await p.waitForTimeout(300); await p.click(`${A} [data-imp="toggle"][data-id="r1"]`); } },
  { name: 'conversation card', phone: T, steps: async (p) => {
    await p.click(`${T} .conversation-button`); await p.waitForTimeout(300);
    await p.fill(`${T} .composer textarea`, '午餐吃了鸡肉藜麦饭，花了48元，招行付的'); await p.click(`${T} .send`); await p.waitForTimeout(300);
    await p.click(`${T} [data-chat="consent-send"]`); await p.waitForTimeout(1000); } },
  { name: 'allocation module', phone: A, steps: async (p) => { await p.evaluate(() => document.querySelector('#phone-assets .alloc').scrollIntoView({ block: 'center' })); } },
  { name: 'allocation breakdown', phone: A, steps: async (p) => { await p.evaluate(() => NAL.open(document.getElementById('phone-assets'))); } },
  { name: 'monthly cash flow', phone: V, steps: async (p) => { await p.click(`${V} [data-period="month"]`); await p.waitForTimeout(300); await p.click(`${V} [data-rv-domain="finance"]`); await p.waitForTimeout(300); await p.evaluate(() => document.querySelector('#phone-review .cashflow').scrollIntoView({ block: 'start' })); } },
  { name: 'first use', phone: A, steps: async (p) => { await p.click('[data-scenario="empty"]'); } },
  { name: 'error banners', phone: A, steps: async (p) => { await p.click('[data-scenario="error"]'); } }
];

function scan(phoneSel) {
  const phone = document.querySelector(phoneSel), box = phone.querySelector('.screen').getBoundingClientRect(), out = [];
  const label = (el) => (el.getAttribute('aria-label') || el.textContent || '').trim().replace(/\s+/g, ' ').slice(0, 24);
  const shown = (el) => { const r = el.getBoundingClientRect(); if (!r.width || !r.height) return false; for (let n = el; n && n !== phone; n = n.parentElement) { const s = getComputedStyle(n); if (s.display === 'none' || s.visibility === 'hidden' || s.opacity === '0') return false; } return true; };
  const hasText = (el) => [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim());
  const inScroller = (el) => { for (let n = el.parentElement; n && n !== phone; n = n.parentElement) { const ox = getComputedStyle(n).overflowX; if (ox === 'auto' || ox === 'scroll') return true; } return false; };
  // Only the top layer the user sees: the open sheet, else the newest sub-page, else the tab page.
  const layer = phone.querySelector('.detail-sheet') || [...phone.querySelectorAll('.sub-page')].at(-1) || phone.querySelector('.chat-screen:not([hidden])') || phone;
  const all = [...layer.querySelectorAll('*')].filter(shown);
  for (const el of all) {
    const s = getComputedStyle(el), r = el.getBoundingClientRect();
    if ((hasText(el) || el.matches('button, input, textarea')) && !inScroller(el) && (r.right > box.right + 0.5 || r.left < box.left - 0.5)) out.push(['edge', label(el), Math.round(r.right - box.right)]);
    if (hasText(el) && s.overflowX !== 'visible' && el.scrollWidth > el.clientWidth + 1 && !inScroller(el) && s.overflowX !== 'auto') {
      if (s.textOverflow === 'ellipsis') { if (el.closest('.number, .row-value, .detail-value, .amount')) out.push(['money truncated', label(el)]); }
      else out.push(['clipped', label(el), `${el.scrollWidth}>${el.clientWidth}`]);
    }
    if (hasText(el) && s.overflowY !== 'visible' && s.overflowY !== 'auto' && el.scrollHeight > el.clientHeight + 2) out.push(['clipped v', label(el), `${el.scrollHeight}>${el.clientHeight}`]);
    if (el.matches('.solid-button, .tonal-button, .ghost-button, .text-button, .choice-chips button, .filters button, .period-picker button, .range-picker button, .tab-bar button, .chip')) {
      const range = document.createRange(); range.selectNodeContents(el);
      const tops = [...range.getClientRects()].filter((q) => q.width > 1).map((q) => (q.top + q.bottom) / 2);
      if (tops.length && Math.max(...tops) - Math.min(...tops) > 8) out.push(['label wraps', label(el)]);
    }
    if (s.display.includes('flex') && !s.flexDirection.startsWith('column')) {
      const kids = [...el.children].filter((c) => shown(c) && getComputedStyle(c).position !== 'absolute' && getComputedStyle(c).position !== 'fixed');
      for (let i = 1; i < kids.length; i++) {
        const a = kids[i - 1].getBoundingClientRect(), b = kids[i].getBoundingClientRect();
        const ox = Math.min(a.right, b.right) - Math.max(a.left, b.left), oy = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
        if (ox > 1 && oy > 1) out.push(['overlap', `${label(kids[i - 1])} | ${label(kids[i])}`]);
      }
    }
  }
  return [...new Map(out.map((x) => [x.join(' · '), x])).values()];
}

(async () => {
  const browser = await chromium.launch(), results = [];
  const page = await browser.newPage({ viewport: { width: 1760, height: 1115 } });
  const errors = []; page.on('pageerror', (e) => errors.push(String(e)));
  for (const k of scales) {
    for (const s of SCREENS) {
      await page.goto(`file://${dir}/index.html?mode=overview&theme=${theme}&fontscale=${k}`);
      await page.addStyleTag({ content: '*{animation:none!important;transition:none!important}' }); await page.waitForTimeout(250);
      if (s.steps) { await s.steps(page); await page.waitForTimeout(500); }
      const issues = await page.evaluate(scan, s.phone);
      results.push({ scale: k, screen: s.name, issues });
      if (k === scales.at(-1)) await page.locator(s.phone).screenshot({ path: path.join(dir, 'fontscale', `${theme}-${k}-${s.name.replace(/\s+/g, '-')}.png`) });
    }
  }
  await browser.close();
  const failed = results.filter((r) => r.issues.length);
  fs.writeFileSync(path.join(dir, `verification-fontscale-${theme}.json`), JSON.stringify({ theme, scales, errors, results }, null, 2) + '\n');
  console.log(JSON.stringify({ errors, failed: failed.map((r) => ({ name: `${r.scale} ${r.screen}`, detail: r.issues.map((i) => i.join(' · ')) })), passed: results.length - failed.length }, null, 1));
})();
