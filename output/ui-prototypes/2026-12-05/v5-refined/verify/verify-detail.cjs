// Verify the object detail template flows (account, holding, records) and exact money effects, per theme.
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
  const A = '#phone-assets', R = '#phone-records', T = '#phone-today', V = '#phone-review';
  const P = (p) => `${p} .sub-page:last-of-type`, S = (p) => `${p} .detail-sheet`;
  const net = async () => text(`${A} .net-worth`);
  await page.goto(`file://${dir}/index.html?mode=overview&theme=${theme}`); await wait(500);

  // ---------- Account page ----------
  await page.click(`${A} [data-account="cmb"]`); await wait(450);
  const acc = await text(P(A));
  flow('account opens as full page with 编辑 in header', await page.locator(`${P(A)} .sub-head [data-dt="edit-account"]`).count() === 1);
  flow('hero: balance, 30-day change, last check', /¥118,320\.00/.test(acc) && /较 30 天前 \+¥3,240\.00/.test(acc) && /12月3日核对/.test(acc));
  flow('sparkline and 2 primary actions', await page.locator(`${P(A)} .dt-spark`).count() === 1 && await page.locator(`${P(A)} .dt-action`).count() === 2);
  flow('history merges activity and balance checks (4)', await page.locator(`${P(A)} .dt-hist-row`).count() === 4 && /网购退款[\s\S]*\+¥59\.00/.test(acc) && /余额核对/.test(acc));
  flow('deactivation is offered with a balance (balance and history kept)', await page.locator(`${P(A)} .dt-quiet-btn[data-dt="archive"]:not([aria-disabled="true"])`).count() === 1);
  await page.locator(A).screenshot({ path: shot('detail-account.png') });

  await page.click(`${P(A)} [data-dt="check"]`); await wait(450);
  await page.fill(`${A} [data-dtf="actual"]`, 'abc'); await wait(100);
  flow('balance check rejects invalid amount inline', /有效金额/.test(await text(S(A))));
  await page.fill(`${A} [data-dtf="actual"]`, '118300'); await wait(150);
  flow('preview shows 需要调整 −¥20.00', /需要调整 −¥20\.00/.test(await text(`${A} [data-preview]`)));
  await page.locator(A).screenshot({ path: shot('detail-account-check.png') });
  await page.click(`${A} [data-dt="check-save"]`); await wait(500);
  flow('check saved: balance, history top and net worth update', /¥118,300\.00/.test(await text(`${P(A)} .dt-hero`)) && /余额核对[\s\S]*调整 −¥20\.00/.test(await text(`${P(A)} .dt-hist-row`)) && /¥628,430\.00/.test(await net()));

  await page.click(`${P(A)} [data-dt="edit-account"]`); await wait(450);
  await page.fill(`${A} [data-dtf="rename"]`, '支付宝'); await page.click(`${A} [data-dt="rename-save"]`); await wait(120);
  flow('rename rejects duplicate name', /已有同名账户/.test(await text(S(A))));
  await page.fill(`${A} [data-dtf="rename"]`, '招商银行储蓄卡'); await page.click(`${A} [data-dt="rename-save"]`); await wait(500);
  flow('rename updates page title and record notes', (await text(`${P(A)} .sub-head h2`)) === '招商银行储蓄卡' && /招商银行储蓄卡 · 餐饮/.test(await text(`${R} .day-group`)));

  // History row → record sheet over the page; related meal link
  await page.click(`${P(A)} [data-record="lunch-payment"]`); await wait(450);
  const tx = await text(S(A));
  flow('record sheet uses the template: hero, facts, related', await page.locator(`${S(A)} .dt-hero`).count() === 1 && /−¥48\.00/.test(tx) && /同一时间[\s\S]*午餐[\s\S]*620 kcal/.test(tx));
  await page.locator(A).screenshot({ path: shot('detail-record-money.png') });
  await page.click(`${S(A)} [data-record="lunch"]`); await wait(450);
  flow('related meal opens with photo and macro bar', await page.locator(`${S(A)} .dt-photo`).count() === 1 && await page.locator(`${S(A)} .dt-macro-bar span`).count() === 3);
  await page.locator(A).screenshot({ path: shot('detail-record-meal.png') });
  await page.click(`${A} [data-action="close-sheet"]`); await wait(300);
  await page.click(`${P(A)} [data-set="back"]`); await wait(400);

  // ---------- Record edit / delete in Records ----------
  await page.click(`${R} [data-record="lunch-payment"]`); await wait(450);
  await page.click(`${S(R)} [data-dt="rec-edit"]`); await wait(450);
  await page.fill(`${R} [data-dtf="amount"]`, '50'); await page.click(`${R} [data-dt="rec-cat"][data-v="日用"]`); await page.click(`${R} [data-dt="rec-save"]`); await wait(500);
  flow('transaction edit saves amount and category; day total updates', /午间用餐 −¥50\.00/.test(await text(`${R} .day-group`)) && /支出 ¥138\.50/.test(await text(`${R} .day-summary`)) && /¥628,428\.00/.test(await net()));
  await page.click(`${R} [data-record="commute"]`); await wait(450);
  await page.click(`${S(R)} [data-dt="rec-delete"]`); await wait(500);
  flow('delete is undoable and recomputes totals', /支出 ¥132\.50/.test(await text(`${R} .day-summary`)) && await page.locator(`${R} .toast [data-dt="rec-undo"]`).count() === 1 && /¥628,434\.00/.test(await net()));
  await page.click(`${R} [data-dt="rec-undo"]`); await wait(300);
  flow('undo restores record, totals and net worth', /支出 ¥138\.50/.test(await text(`${R} .day-summary`)) && /¥628,428\.00/.test(await net()));
  await page.click(`${R} [data-record="lunch"]`); await wait(450);
  await page.click(`${S(R)} [data-dt="rec-edit"]`); await wait(450);
  await page.fill(`${R} [data-dtf="kcal"]`, '9999'); await page.click(`${R} [data-dt="rec-save"]`); await wait(120);
  flow('meal edit validates kcal range', /0–5000/.test(await text(S(R))));
  await page.fill(`${R} [data-dtf="kcal"]`, '650'); await page.click(`${R} [data-dt="rec-save"]`); await wait(500);
  flow('meal edit updates Today intake (1,510)', (await text(`${T} .intake-number`)).startsWith('1,510'));

  // ---------- Holding page and trades ----------
  await page.click(`${A} [data-holding="csi300"]`); await wait(450);
  const ho = await text(P(A));
  flow('holding page: value, P&L, facts, 3 trades', /¥286,450\.00/.test(ho) && /\+¥25,450\.00 · \+9\.8%/.test(ho) && /累计分红 ¥1,250\.00/.test(ho) && await page.locator(`${P(A)} .dt-hist-row`).count() === 3);
  await page.locator(A).screenshot({ path: shot('detail-holding.png') });
  // Trades are spoken from the holding page (the trade form is gone); same exact results as before.
  const sayA = async (q) => {
    await page.fill(`${A} .composer textarea`, q); await page.click(`${A} .send`); await wait(350);
    if (await page.locator(`${A} [data-chat="consent-send"]`).count()) { await page.click(`${A} [data-chat="consent-session"]`); await page.click(`${A} [data-chat="consent-send"]`); }
    await wait(1000);
  };
  const card = `${A} [data-ap-card] >> nth=-1`;
  await page.click(`${P(A)} [data-dt="trade-chat"]`); await wait(600);
  flow('记录交易 opens the conversation with the holding name', (await page.inputValue(`${A} .composer textarea`)) === '沪深300 ETF：');
  await sayA('沪深300 ETF：买了 100 份，4.5832，招行付的，手续费 5 块');
  flow('buy card: −¥463.32 from 招商银行', /−¥463\.32/.test(await text(card)) && /招商银行/.test(await text(card)));
  await page.locator(A).screenshot({ path: shot('detail-trade.png') });
  await page.click(`${A} [data-ap="save"] >> nth=-1`); await wait(500);
  await sayA('沪深300 ETF：卖了 70000 份，4.6，招行');
  flow('oversell is blocked on the card', /超过持有的 62,600 份/.test(await text(card)) && (await page.getAttribute(`${A} [data-ap="save"] >> nth=-1`, 'aria-disabled')) === 'true');
  await page.click(`${A} [data-ap="discard"] >> nth=-1`); await wait(300);
  await sayA('沪深300 ETF：分红 100 元，招行');
  await page.click(`${A} [data-ap="save"] >> nth=-1`); await wait(500);
  await page.click(`${A} [data-action="back-chat"]`); await wait(400);
  const h2 = await text(P(A));
  flow('buy merged: 62,600 份, cost ¥4.1767 (fee in cost), value ¥286,908.32', /62,600 份/.test(h2) && /单位成本 ¥4\.1767/.test(h2) && /¥286,908\.32/.test(h2));
  flow('dividend adds to cash and 累计分红; net ¥628,523.00', /累计分红 ¥1,350\.00/.test(h2) && /¥628,523\.00/.test(await net()));
  await page.click(`${P(A)} [data-dt="price"]`); await wait(450);
  await page.fill(`${A} [data-dtf="newprice"]`, '4.60001'); await page.click(`${A} [data-dt="price-save"]`); await wait(120);
  flow('price rejects more than 4 decimals', /4 位小数/.test(await text(S(A))));
  await page.fill(`${A} [data-dtf="newprice"]`, '4.6'); await page.click(`${A} [data-dt="price-save"]`); await wait(500);
  flow('manual price updates value, provenance and net (¥629,574.68)', /今天 · 手动/.test(await text(P(A))) && /¥629,574\.68/.test(await net()));
  await page.click(`${P(A)} [data-set="back"]`); await wait(400);

  // ---------- Deactivation with a balance ----------
  const before = await page.evaluate(() => NV.netWorth());
  await page.click(`${A} [data-account="alipay"]`); await wait(450);
  await page.click(`${P(A)} [data-dt="archive"]`); await wait(450);
  flow('deactivate asks with the balance still counted and mappings released', /余额[\s\S]*¥41,680\.00 · 仍计入净资产[\s\S]*记住的映射会释放/.test(await text(S(A))));
  await page.click(`${A} [data-dt="archive-ok"]`); await wait(800);
  flow('deactivated: gone from the list, 已停用 2 个 · ¥41,680.00, net worth unchanged', !/支付宝/.test(await text(`${A} .asset-group`)) && /已停用 2 个 · ¥41,680\.00/.test(await text(`${A} .asset-group`)) && (await page.evaluate(() => NV.netWorth())) === before);
  await page.click(`${A} [data-page="archived"]`); await wait(450);
  await page.click(`${P(A)} [data-set="unarchive"][data-id="alipay"]`); await wait(400);
  await page.click(`${P(A)} [data-set="back"]`); await wait(400);
  flow('恢复使用 brings it back to the list', /支付宝/.test(await text(`${A} .asset-group`)) && /已停用 1 个/.test(await text(`${A} .asset-group`)));

  // ---------- Unified event and connection details ----------
  await page.click(`${R} [data-filter="event"]`); await wait(200);
  await page.click(`${R} [data-record="ev-3"]`); await wait(450);
  flow('event detail uses the template', await page.locator(`${S(R)} .dt-hero`).count() === 1 && await page.locator(`${S(R)} .dt-quiet-btn.danger`).count() === 1);
  await page.locator(R).screenshot({ path: shot('detail-event.png') });
  await page.click(`${R} [data-action="close-sheet"]`); await wait(300);
  await page.click(`${T} [data-action="settings"]`); await wait(450);
  await page.click(`${T} [data-id="model"]`); await wait(450);
  flow('model account opens as a template page', await page.locator(`${T} .sub-page:last-of-type .dt-hero`).count() === 1 && /已连接/.test(await text(`${T} .sub-page:last-of-type .dt-hero`)));
  await page.locator(T).screenshot({ path: shot('detail-connection.png') });
  flow('phone frames never scroll', await page.evaluate(() => [...document.querySelectorAll('.phone')].every((p) => p.scrollTop === 0)));

  // Type floor and targets on detail surfaces (a holding page and a record sheet)
  await page.click(`${A} [data-holding="ndx100"]`); await wait(450);
  await page.click(`${R} [data-action="close-sheet"]`).catch(() => {}); await page.click(`${R} [data-filter="all"]`); await wait(150);
  await page.click(`${R} [data-record="lunch"]`); await wait(450);
  const metrics = await page.evaluate(() => {
    let min = 99, minText = ''; const small = [];
    document.querySelectorAll('.sub-page, .detail-sheet').forEach((root) => {
      root.querySelectorAll('*').forEach((el) => { if (![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())) return; const f = parseFloat(getComputedStyle(el).fontSize); if (f < min) { min = f; minText = el.textContent.trim().slice(0, 16); } });
      root.querySelectorAll('button').forEach((b) => { const r = b.getBoundingClientRect(); if (!r.width) return; const a = getComputedStyle(b, '::after'); let h = r.height, w = r.width; if (a.content !== 'none' && a.position === 'absolute') { h -= (parseFloat(a.top) || 0) + (parseFloat(a.bottom) || 0); w -= (parseFloat(a.left) || 0) + (parseFloat(a.right) || 0); } if (h < 43.5 || w < 43.5) small.push(`${(b.textContent.trim() || b.getAttribute('aria-label') || '').slice(0, 12)} ${Math.round(w)}x${Math.round(h)}`); });
    });
    return { minFont: min, minText, small };
  });
  await browser.close();
  fs.writeFileSync(path.join(dir, `verification-detail-${theme}.json`), JSON.stringify({ theme, errors, flows, metrics }, null, 2) + '\n');
  console.log(JSON.stringify({ errors, failed: flows.filter((f) => !f.passed), passed: flows.filter((f) => f.passed).length, metrics }, null, 1));
})();
