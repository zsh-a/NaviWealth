// Verify asset allocation (capsule bar, legend, By type / By currency, Sankey breakdown with focus,
// detail routing and the collapsed tail) and the monthly cash-flow Sankey (exact sums, focus, the week
// link and drawing on savings), per theme.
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
  const A = '#phone-assets', V = '#phone-review', P = `${A} .sub-page:last-of-type`;
  const count = (sel) => page.locator(sel).count();
  // Scroll the target to the middle of its scroller first (the floating tab bar covers the bottom edge).
  // Labels sit over the ribbons; a standard click proves they are on top and stay put when pressed.
  const tap = async (sel) => { const l = page.locator(sel).first(); await l.scrollIntoViewIfNeeded(); await l.click(); };
  await page.goto(`file://${dir}/index.html?mode=overview&theme=${theme}`); await wait(500);

  // Assets page module
  const mod = await text(`${A} .alloc`);
  flow('module: three keys with exact shares and amounts', /A股指数 44\.3% ¥286,450\.00/.test(mod) && /海外指数 30\.9% ¥200,000\.00/.test(mod) && /现金与账户 24\.8% ¥160,000\.00/.test(mod) && await count(`${A} .alloc .alloc-bar span`) === 3, mod);
  flow('module foot: positive total and liabilities beside it, not in the bar', /总资产 ¥646,450\.00 负债 ¥18,000\.00/.test(mod));
  await page.locator(`${A} .alloc`).scrollIntoViewIfNeeded(); await page.locator(A).screenshot({ path: shot('alloc-module.png') });
  await page.click(`${A} .alloc [data-al="axis"][data-v="currency"]`); await wait(300);
  flow('By currency with one currency: single segment and a note', await count(`${A} .alloc .alloc-bar span`) === 1 && /全部为人民币资产/.test(await text(`${A} .alloc`)));
  await page.click(`${A} .alloc [data-al="axis"][data-v="type"]`); await wait(300);

  // Breakdown page and Sankey
  await page.click(`${A} .alloc-bar`); await wait(600);
  flow('breakdown: positive-assets hero, 3 type nodes, 4 members, 4 ribbons', /¥646,450/.test(await text(`${P} .dt-hero`)) && await count(`${P} .sk-label.left`) === 3 && await count(`${P} .sk-label.right`) === 4 && await count(`${P} .sk-link`) === 4);
  flow('members carry exact amounts', /沪深300 ETF ¥286,450\.00/.test(await text(`${P} .sankey`)) && /支付宝 ¥41,680\.00/.test(await text(`${P} .sankey`)));
  await page.locator(A).screenshot({ path: shot('alloc-breakdown.png') });
  await tap(`${P} .sk-label.left >> nth=2`); await wait(300);
  flow('focusing 现金与账户 lights its 2 ribbons and dims the rest', await count(`${P} .sk-link.on`) === 2 && await count(`${P} .sk-link.dim`) === 2 && await count(`${P} .alloc-key.on`) === 1);
  await page.locator(A).screenshot({ path: shot('alloc-focus.png') });
  await tap(`${P} .sk-label.left >> nth=2`); await wait(300);
  flow('tapping again clears the focus', await count(`${P} .sk-link.on, ${P} .sk-link.dim`) === 0);
  await tap(`${P} .sk-label.right[data-account="cmb"]`); await wait(600);
  flow('a member opens its detail page', await count(`${A} .sub-page`) === 2 && /招商银行/.test(await text(`${P} .sub-head, ${P}`)));
  await page.click(`${P} [data-set="back"]`); await wait(400);

  // Foreign holdings and a long tail (presentation fixtures, written through the shared write path)
  await page.evaluate(() => NDUI.write(() => NW.holdings.push(
    { id: 'voo', name: 'VOO', code: 'VOO', qty: 10, price: 5382000, cost: 5200000, currency: 'USD', unit: '股', icon: 'holding' },
    { id: 'tx', name: '腾讯控股', code: '00700', qty: 100, price: 3805000, cost: 3600000, currency: 'HKD', unit: '股', icon: 'holding' },
    { id: 'zz500', name: '中证500ETF', code: '510500', qty: 1000, price: 59120, cost: 59120, icon: 'holding' },
    { id: 'gold', name: '黄金ETF', code: '518880', qty: 100, price: 61000, cost: 61000, icon: 'holding' },
    { id: 'bond', name: '国债ETF', code: '511010', qty: 100, price: 125000, cost: 125000, icon: 'holding' })));
  await page.evaluate(() => NSUI.refreshAll(document.getElementById('phone-assets'))); await wait(400);
  const page2 = await text(`${P} .alloc-page`);
  flow('six types: top three plus 其他, shares add to 100.0', /¥727,919\.57/.test(await text(`${P} .dt-hero`)) && /A股指数 39\.3%[\s\S]*海外指数 27\.5%[\s\S]*现金与账户 22\.0%[\s\S]*其他 11\.2% ¥81,469\.57/.test(page2), page2);
  flow('long tail collapses to 其他 3 项 (7 member nodes)', await count(`${P} .sk-label.right`) === 7 && /其他 3 项 ¥7,772\.00/.test(await text(`${P} .sankey`)));
  await tap(`${P} [data-al="expand"]`); await wait(300);
  flow('expanding shows all 9 members', await count(`${P} .sk-label.right`) === 9);
  await page.click(`${P} .alloc-page [data-al="axis"][data-v="currency"]`); await wait(300);
  flow('By currency splits RMB / USD / HKD exactly', /人民币 89\.9% ¥654,222\.00[\s\S]*美元 5\.3% ¥38,653\.52[\s\S]*港元 4\.8% ¥35,044\.05/.test(await text(`${P} .alloc-page`)) && await count(`${P} .sk-label.left`) === 3);
  await page.locator(A).screenshot({ path: shot('alloc-currency.png') });
  await page.click(`${P} [data-set="back"]`); await wait(400);

  // Monthly cash flow
  await page.click(`${V} [data-period="week"]`); await wait(300); await page.click(`${V} [data-rv-domain="finance"]`); await wait(300);
  flow('week view links to the monthly flow', await count(`${V} .cashflow-link .quiet-link`) === 1 && await count(`${V} .cashflow .sankey`) === 0);
  await tap(`${V} .cashflow-link .quiet-link`); await wait(400);
  await page.locator(`${V} .cashflow`).scrollIntoViewIfNeeded();
  const cf = await text(`${V} .cashflow`);
  flow('month: income ¥23,000.00 kept ¥12,854.00; 2 sources, 7 outputs', /收入 ¥23,000\.00 · 留存 ¥12,854\.00/.test(await text(`${V} .cf-summary`)) && await count(`${V} .cashflow .sk-label.left`) === 2 && await count(`${V} .cashflow .sk-label.right`) === 7, cf);
  const sums = await page.evaluate(() => { const v = (sel) => [...document.querySelectorAll(`#phone-review .cashflow ${sel} .sk-sub`)].reduce((s, e) => s + Math.round(Number(e.textContent.replace(/[^\d.]/g, '')) * 100), 0); return [v('.sk-label.left'), v('.sk-label.right')]; });
  flow('both sides add up to the same total (2,300,000 minor)', sums[0] === 2300000 && sums[1] === 2300000, JSON.stringify(sums));
  await page.locator(V).screenshot({ path: shot('cashflow.png') });
  await tap(`${V} .cashflow .sk-label.right >> nth=-1`); await wait(300);
  flow('focusing 留存 lights one ribbon', await count(`${V} .cashflow .sk-link.on`) === 1 && /留存/.test(await text(`${V} .cashflow .sk-label.right.on`)));
  await page.evaluate(() => { NW.review.month.income = [['工资', 400000]]; window.__nv.refresh(); }); await wait(400);
  const cf2 = await text(`${V} .cashflow`);
  flow('spending above income draws on savings (¥6,146.00), nothing kept', /动用结余 ¥6,146\.00/.test(cf2) && !/留存/.test(cf2.replace(/[\s\S]*本月资金流向/, '').replace(/来自[\s\S]*/, '')) && /支出与买入超过收入 ¥6,146\.00/.test(cf2), cf2);
  flow('a focus that no longer exists (留存) is dropped, nothing stays dimmed', await count(`${V} .cashflow .sk-link.dim, ${V} .cashflow .sk-label.dim`) === 0);
  await page.locator(V).screenshot({ path: shot('cashflow-draw.png') });

  const metrics = await page.evaluate(() => {
    let min = 99, minText = ''; const small = [];
    document.querySelectorAll('.alloc, .alloc-page, .sankey').forEach((root) => {
      root.querySelectorAll('*').forEach((el) => { if (![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())) return; const f = parseFloat(getComputedStyle(el).fontSize); if (f < min) { min = f; minText = el.textContent.trim().slice(0, 16); } });
      root.querySelectorAll('button').forEach((b) => { const r = b.getBoundingClientRect(); if (!r.width) return; if (r.height < 43.5 || r.width < 43.5) small.push(`${(b.textContent.trim() || b.getAttribute('aria-label') || '').slice(0, 12)} ${Math.round(r.width)}x${Math.round(r.height)}`); });
    });
    return { minFont: min, minText, small };
  });
  await browser.close();
  fs.writeFileSync(path.join(dir, `verification-alloc-${theme}.json`), JSON.stringify({ theme, errors, flows, metrics }, null, 2) + '\n');
  console.log(JSON.stringify({ errors, failed: flows.filter((f) => !f.passed), passed: flows.filter((f) => f.passed).length, metrics }, null, 1));
})();
