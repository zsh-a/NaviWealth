// Verify conversation record cards: consent, running/stop, complete batch, inferred account + question,
// natural correction, receipt with view/undo, refusal to change saved receipts, photo-only, weight, discard.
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
  const wait = (ms) => page.waitForTimeout(ms);
  const T = '#phone-today', A = '#phone-assets', R = '#phone-records';
  const text = async (sel) => (await page.locator(sel).first().innerText()).replace(/\s+/g, ' ');
  const last = `${T} .rec-card >> nth=-1`;
  const lastCard = async () => (await page.locator(`${T} .rec-card`).last().innerText()).replace(/\s+/g, ' ');
  const send = async (msg) => { await page.fill(`${T} .composer textarea`, msg); await page.click(`${T} .send`); await wait(1100); };
  const spend = async () => (await text(`${T} .spend-number`)).replace(/\s/g, '');
  const intake = async () => (await text(`${T} .intake-number`)).split(' ')[0];
  const net = async () => text(`${A} .net-worth`);
  await page.goto(`file://${dir}/index.html?mode=overview&theme=${theme}`); await wait(500);
  await page.click(`${T} .conversation-button`); await wait(400);

  // S1: complete batch, consent first
  await page.fill(`${T} .composer textarea`, '午餐吃了鸡肉藜麦饭，花了48元，招行付的'); await page.click(`${T} .send`); await wait(450);
  flow('consent sheet lists what will be sent before any request', /发送给 Anthropic/.test(await text(`${T} .detail-sheet`)) && /账户名称/.test(await text(`${T} .detail-sheet`)) && await page.locator(`${T} .chat-message.user`).count() === 0);
  await page.locator(T).screenshot({ path: shot('chat-consent.png') });
  await page.click(`${T} [data-chat="consent-session"]`); await page.click(`${T} [data-chat="consent-send"]`); await wait(450);
  flow('running state shows typing and a stop control', await page.locator(`${T} .typing`).count() === 1 && (await page.getAttribute(`${T} .send`, 'aria-label')) === '停止');
  await wait(800);
  const c1 = await lastCard();
  flow('complete message → one card with meal + expense, nothing missing', /待确认 · 2 条记录/.test(c1) && /鸡肉藜麦饭[\s\S]*620/.test(c1) && /−¥48\.00/.test(c1) && await page.locator(`${last} >> css=.rec-missing-note`).count() === 0 && await page.locator(`${last} >> [data-chat="save"][aria-disabled]`).count() === 0);
  await page.locator(T).screenshot({ path: shot('chat-card-complete.png') });
  await page.click(`${last} >> [data-chat="save"]`); await wait(300);
  flow('save writes the batch: receipt, Today totals, net worth', /已保存 · 2 条记录/.test(await lastCard()) && await spend() === '¥184.50' && await intake() === '2,100' && /¥628,402\.00/.test(await net()));
  flow('records timeline shows the conversation records', /鸡肉藜麦饭/.test(await text(`${R} .day-group`)) && /对话记录|招商银行 · 餐饮/.test(await text(`${R} .day-group`)));
  await page.locator(T).screenshot({ path: shot('chat-receipt.png') });
  await page.click(`${last} >> [data-chat="view"]`); await wait(450);
  flow('receipt View opens the saved record', /支出/.test(await text(`${T} .detail-sheet .detail-title`)) && /−¥48\.00/.test(await text(`${T} .detail-sheet`)));
  await page.click(`${T} [data-action="close-sheet"]`); await wait(300);
  await page.click(`${last} >> [data-chat="undo"]`); await wait(300);
  flow('undo removes the batch and restores totals', /已撤销/.test(await lastCard()) && await spend() === '¥136.50' && await intake() === '1,480' && /¥628,450\.00/.test(await net()));

  // S2: inferred account + question; save blocked until reviewed; natural correction
  await send('午餐花了48元');
  flow('consented for this conversation: no second prompt', await page.locator(`${T} .sheet-backdrop`).count() === 0);
  const c2 = await lastCard();
  flow('purchase alone: expense only, account inferred, meal is asked', /推测 · 请确认/.test(c2) && /要同时记一顿午餐吗/.test(c2) && /还需：确认付款账户、回答问题/.test(c2) && await page.locator(`${last} >> css=.rec-chips .suggested`).count() === 1);
  flow('save is blocked while review is missing', await page.locator(`${last} >> [data-chat="save"][aria-disabled="true"]`).count() === 1);
  await page.locator(T).screenshot({ path: shot('chat-card-review.png') });
  await page.click(`${last} >> [data-chat="answer"][data-eff="none"]`); await wait(150);
  await page.click(`${last} >> [data-chat="account"][data-v="cmb"]`); await wait(150);
  flow('answer and explicit account choice unblock save', /只记支出/.test(await lastCard()) && await page.locator(`${last} >> [data-chat="save"][aria-disabled]`).count() === 0);
  const cardsBefore = await page.locator(`${T} .rec-card`).count();
  await send('改成50');
  flow('natural correction revises the only pending card (no new card)', await page.locator(`${T} .rec-card`).count() === cardsBefore && /从 ¥48\.00 改为 ¥50\.00/.test(await text(`${T} .chat-message.assistant:last-of-type`)));
  await page.locator(`${T} .rec-card-message`).last().scrollIntoViewIfNeeded();
  flow('card shows before → after', /−¥48\.00[\s\S]*−¥50\.00/.test(await lastCard()));
  await page.locator(T).screenshot({ path: shot('chat-correction.png') });
  await page.locator(`${T} .rec-card [data-chat="save"]`).last().click(); await wait(300);
  flow('saved with corrected amount', await spend() === '¥186.50');
  await send('改成60');
  flow('model refuses to change a saved receipt and offers to open it', /不会直接修改已保存的记录/.test(await text(`${T} .chat-messages`)) && await page.locator(`${T} .chat-messages [data-record]`).count() === 1 && await spend() === '¥186.50');

  // Stop: nothing is written
  const cardsNow = await page.locator(`${T} .rec-card`).count();
  await page.fill(`${T} .composer textarea`, '晚餐花了30元'); await page.click(`${T} .send`); await wait(250); await page.click(`${T} .send`); await wait(900);
  flow('stop ends the run without a card or write', /已停止。没有写入任何记录/.test(await text(`${T} .chat-messages`)) && await page.locator(`${T} .rec-card`).count() === cardsNow && await spend() === '¥186.50');

  // S3: photo only → meal + payment question → missing amount stays missing until filled
  await page.click(`${T} [data-action="attach"]`); await wait(450); await page.click(`${T} [data-chat="attach-photo"] >> nth=0`); await wait(400);
  flow('photo attaches and enables send without text', await page.locator(`${T} .composer-attach:not([hidden])`).count() === 1 && !(await page.locator(`${T} .send`).isDisabled()));
  await page.click(`${T} .send`); await wait(1100);
  flow('photo-only → meal card with photo and a payment question', await page.locator(`${last} >> css=.rec-photo`).count() === 1 && /这顿饭有花钱吗/.test(await lastCard()));
  await page.locator(T).screenshot({ path: shot('chat-photo-card.png') });
  await page.click(`${last} >> [data-chat="answer"][data-eff="pay:cmb"]`); await wait(150);
  flow('payment added with amount left missing', /金额待补充/.test(await lastCard()) && /还需：补充金额/.test(await lastCard()));
  await page.click(`${last} >> [data-chat="edit"][data-field="amount"]`); await wait(450);
  await page.fill(`${T} [data-dtf="chatfield"]`, 'abc'); await page.click(`${T} [data-chat="field-done"]`); await wait(120);
  flow('draft field edit validates', /大于 0 的金额/.test(await text(`${T} .detail-sheet`)));
  await page.fill(`${T} [data-dtf="chatfield"]`, '35.5'); await page.click(`${T} [data-chat="field-done"]`); await wait(450);
  await page.click(`${last} >> [data-chat="save"]`); await wait(300);
  flow('photo batch saved (spend ¥222.00, intake 2,100)', await spend() === '¥222.00' && await intake() === '2,100');

  // S4 weight, discard, persistence across back/reopen
  await send('今天早上体重68.2');
  flow('weight message → body card', /68\.2[\s\S]*kg/.test(await lastCard()));
  await page.click(`${last} >> [data-chat="discard"]`); await wait(150);
  flow('discard removes only that draft', /已放弃/.test(await lastCard()) && await spend() === '¥222.00');
  const total = await page.locator(`${T} .rec-card`).count();
  await page.click(`${T} [data-action="back-chat"]`); await wait(300); await page.click(`${T} .conversation-button`); await wait(400);
  flow('cards and receipts persist across back and reopen', await page.locator(`${T} .rec-card`).count() === total);
  const metrics = await page.evaluate(() => {
    let min = 99, minText = ''; const small = [];
    document.querySelectorAll('#phone-today .chat-screen').forEach((root) => {
      root.querySelectorAll('*').forEach((el) => { if (![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())) return; const f = parseFloat(getComputedStyle(el).fontSize); if (f < min) { min = f; minText = el.textContent.trim().slice(0, 16); } });
      root.querySelectorAll('button').forEach((b) => { const r = b.getBoundingClientRect(); if (!r.width) return; const a = getComputedStyle(b, '::after'); let h = r.height, w = r.width; if (a.content !== 'none' && a.position === 'absolute') { h -= (parseFloat(a.top) || 0) + (parseFloat(a.bottom) || 0); w -= (parseFloat(a.left) || 0) + (parseFloat(a.right) || 0); } if (h < 43.5 || w < 43.5) small.push(`${(b.textContent.trim() || b.getAttribute('aria-label') || '').slice(0, 12)} ${Math.round(w)}x${Math.round(h)}`); });
    });
    return { minFont: min, minText, small };
  });
  await browser.close();
  fs.writeFileSync(path.join(dir, `verification-chat-${theme}.json`), JSON.stringify({ theme, errors, flows, metrics }, null, 2) + '\n');
  console.log(JSON.stringify({ errors, failed: flows.filter((f) => !f.passed), passed: flows.filter((f) => f.passed).length, metrics }, null, 1));
})();
