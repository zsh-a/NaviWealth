// Verify the extension platform layer: host API v1 contributions (suggestion card, account section,
// Review fact provider with provenance, importer, post-import hook), permission revocation, settings
// controls and the studio (API compatibility, contract tests, budget), per theme.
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
  const count = (sel) => page.locator(sel).count();
  const T = '#phone-today', R = '#phone-records', A = '#phone-assets', V = '#phone-review', P = (ph) => `${ph} .sub-page:last-of-type`;
  const back = async (ph) => { await page.click(`${P(ph)} [data-set="back"]`); await wait(400); };
  const openSubs = async () => { await page.evaluate(() => NXUI.openManagement(document.getElementById('phone-records'))); await wait(400); await page.click(`${R} [data-ext="detail"][data-id="subs"]`); await wait(500); };
  await page.goto(`file://${dir}/index.html?mode=overview&theme=${theme}`); await wait(500);
  try {
    // Suggestion card and its setting
    flow('Today: renewal suggestion from the extension (3 days, ¥11.00, card)', /Apple Music 3 天后续费[\s\S]*¥11\.00 · 招行信用卡[\s\S]*订阅追踪/.test(await text(`${T} .ext-suggest`)));
    await page.locator(T).screenshot({ path: shot('platform-today.png') });
    await openSubs();
    flow('extension page: bars of subscriptions and a lead-time control', await count(`${P(R)} .ext-bar`) === 4 && await count(`${P(R)} .ext-choice [aria-checked="true"]`) === 1);
    flow('studio: API v1.0 compatible, 3 contract tests passed, budget, published facts', /宿主 API v1\.0 · 与本机 v1\.0 兼容/.test(await text(P(R))) && (await text(P(R))).match(/通过/g)?.length === 3 && /单次运行/.test(await text(P(R))) && /订阅每月合计 回顾解读可引用/.test(await text(P(R))));
    await page.locator(R).screenshot({ path: shot('platform-extension.png') });
    await page.click(`${P(R)} [data-ext="setting"][data-v="1"]`); await wait(300);
    flow('lead time 1 day hides the 3-day renewal card', await count(`${T} .ext-suggest`) === 0);
    await page.click(`${P(R)} [data-ext="setting"][data-v="3"]`); await wait(300);
    await page.click(`${T} .ext-suggest [data-ext="sub-dismiss"]`); await wait(300);
    flow('知道了 dismisses it', await count(`${T} .ext-suggest`) === 0);

    // Account detail section
    await page.click(`${A} [data-account="card"]`); await wait(500);
    flow('card account page: 订阅扣款 section from the extension, ¥32.00 a month', /订阅扣款[\s\S]*订阅追踪[\s\S]*Apple Music[\s\S]*¥11\.00[\s\S]*iCloud\+ 200GB[\s\S]*¥21\.00[\s\S]*每月合计 ¥32\.00/.test(await text(`${P(A)} .ext-detail-section`)));
    await page.locator(`${P(A)} .ext-detail-section`).scrollIntoViewIfNeeded(); await page.locator(A).screenshot({ path: shot('platform-account.png') });
    await back(A);

    // Fact provider in Review
    await page.click(`${V} [data-rv="generate"]`); await wait(300); await page.click(`${V} [data-rv="consent"]`); await wait(1300);
    flow('Review highlights cite the extension fact (订阅每月 ¥246.00)', /订阅每月 ¥246\.00[\s\S]*来自扩展「订阅追踪」/.test(await text(`${V} .rv-highlights`)));
    await page.click(`${V} .rv-card[data-q="哪些订阅可以取消？"]`); await wait(1200);
    await page.click(`${V} .chat-message.assistant .fact >> nth=0`); await wait(450);
    flow('the cited fact shows its provenance and calculation', /来源：扩展「订阅追踪」v1\.0\.0 · 只读交易[\s\S]*= ¥246\.00/.test(await text(`${V} .detail-sheet`)));
    await page.locator(V).screenshot({ path: shot('platform-fact.png') });
    await page.click(`${V} [data-action="close-sheet"]`); await wait(350); await page.click(`${V} [data-action="back-chat"]`); await wait(350);

    // Revoking read-finance removes every contribution that depends on it
    await page.click(`${P(R)} [data-ext="perm"][data-perm="read-finance"]`); await wait(400);
    await page.evaluate(() => { window.__nv.refresh(); });
    await page.click(`${A} [data-account="card"]`); await wait(500);
    flow('revoked: no account section, no Review highlight, no fact', await count(`${P(A)} .ext-detail-section`) === 0 && !/订阅每月/.test(await text(`${V} .rv-highlights`)) && !(await page.evaluate(() => 'ext:subs.monthly' in NRV.facts('week'))));
    await back(A);
    await page.click(`${P(R)} [data-ext="perm"][data-perm="read-finance"]`); await wait(400); await page.evaluate(() => window.__nv.refresh());
    flow('re-granted: the highlight returns', /订阅每月 ¥246\.00/.test(await text(`${V} .rv-highlights`)));

    // Importer contribution
    const pickSrc = async (src) => { await page.click(`${A} [data-set="add"]`); await wait(450); await page.click(`${A} [data-imp="start"]`); await wait(450); if (src) { await page.click(`${A} [data-imp="pick"][data-src="${src}"]`); await wait(800); } };
    await pickSrc();
    flow('statement sources include the extension importer', /建设银行储蓄卡 CSV[\s\S]*由扩展「建设银行导入」解析/.test(await text(`${A} .detail-sheet`)));
    await page.click(`${A} [data-imp="pick"][data-src="ext-ccb"]`); await wait(800);
    flow('review names the parsing extension; 6 rows, 1 skipped (冲正)', /由扩展「建设银行导入」解析/.test(await text(`${P(A)} .dt-hero`)) && /全部 6[\s\S]*跳过 1/.test(await text(`${P(A)} .imp-filters`)));
    await page.locator(A).screenshot({ path: shot('platform-import.png') });
    await page.click(`${P(A)} [data-imp="map-new"]`); await wait(400);
    await page.click(`${P(A)} [data-imp="confirm"]`); await wait(450); await page.click(`${A} [data-imp="commit"]`); await wait(700);
    flow('imported: 建设银行储蓄卡 ¥11,196.72; net worth ¥639,646.72', await page.evaluate(() => NW.accounts.find((a) => a.name === '建设银行储蓄卡')?.minor === 1119672) && /¥639,646\.72/.test(await text(`${A} .net-worth`)));
    await page.click(`${P(A)} [data-imp="undo"]`); await wait(700);
    await page.click(`${P(R)} [data-ext="toggle"][data-id="ccb"] >> nth=0`).catch(() => {});
    await back(R); await page.click(`${R} [data-ext="toggle"][data-id="ccb"]`); await wait(300);
    await pickSrc();
    flow('disabling the importer removes its source', !/建设银行储蓄卡 CSV/.test(await text(`${A} .detail-sheet`)));
    await page.click(`${A} [data-action="close-sheet"]`); await wait(350);

    // Hook after an import: suggests, writes only the extension's own data on confirmation
    await pickSrc('alipay');
    await page.click(`${P(A)} [data-imp="map-new"]`); await wait(400);
    await page.click(`${P(A)} [data-imp="row"][data-id="r11"]`); await wait(450); await page.click(`${A} [data-imp="type"][data-v="transfer"]`); await wait(400);
    await page.click(`${P(A)} [data-imp="confirm"]`); await wait(450); await page.click(`${A} [data-imp="commit"]`); await wait(700);
    flow('after the import, the hook suggests the new payment account', /Apple Music 换了扣款账户？[\s\S]*账单里用「花呗」支付，订阅里记的是「招行信用卡」/.test(await text(`${T} .ext-suggest`)));
    await page.click(`${T} [data-ext="sub-hook-apply"]`); await wait(400);
    flow('更新 changes only the extension\'s record; the card section drops Apple Music', await page.evaluate(() => NXData.subs.find((x) => x.id === 'apple').account !== 'card') && await page.evaluate(() => NXData.audit.some((a) => a.ext === 'subs' && /导入后检查/.test(a.text))));
  } catch (e) { flow(`step crashed: ${String(e.message).split('\n').filter((l, i) => i === 0 || /waiting for|intercepts/.test(l)).slice(0, 3).join(' / ')}`, false); }
  const metrics = await page.evaluate(() => {
    const small = [];
    document.querySelectorAll('.ext-suggest button, .ext-choice button, .ext-detail-section button').forEach((b) => { const r = b.getBoundingClientRect(); if (!r.width) return; if (r.height < 43.5 || r.width < 43.5) small.push(`${b.textContent.trim().slice(0, 10)} ${Math.round(r.width)}x${Math.round(r.height)}`); });
    return { small };
  });
  await browser.close();
  fs.writeFileSync(path.join(dir, `verification-platform-${theme}.json`), JSON.stringify({ theme, errors, flows, metrics }, null, 2) + '\n');
  console.log(JSON.stringify({ errors, failed: flows.filter((f) => !f.passed), passed: flows.filter((f) => f.passed).length, metrics }, null, 1));
})();
