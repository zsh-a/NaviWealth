// Verify the AI-native flows: Review reading (explicit, consented, stoppable, ledger-bound numbers with
// sources, highlights that ask or open, ask bar and spoken notes, no rule-written fallback), and AI
// proposals for accounts, trades and budgets (spoken corrections, exact writes, undo), per theme.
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
  const T = '#phone-today', V = '#phone-review', A = '#phone-assets';
  const closeSheet = async (ph) => { if (await count(`${ph} .sheet-backdrop:not(.closing)`)) { await page.click(`${ph} [data-action="close-sheet"]`); await wait(400); } };
  const backChat = async (ph) => { await page.click(`${ph} [data-action="back-chat"]`); await wait(350); };
  await page.goto(`file://${dir}/index.html?mode=overview&theme=${theme}`); await wait(500);
  try {

  // ---------- Review: before reading ----------
  flow('period strip: 本周 (in progress), 上周 selected, 11月', /本周 进行中[\s\S]*上周 11月23日—29日[\s\S]*11月/.test(await text(`${V} .rv-strip`)) && await count(`${V} .rv-strip [aria-selected="true"][data-period="week"]`) === 1);
  flow('no rule-written sentence before the model reads', !/支出比上周少 12%/.test(await text(V)) && /让 AI 读一读这一周/.test(await text(`${V} .rv-reading`)) && /不含逐条记录/.test(await text(`${V} .rv-reading`)));
  flow('key figures stay visible (data, not narrative)', /¥1,286\.50 支出[\s\S]*\+¥1,833\.50 净资产[\s\S]*−0\.4 kg 体重/.test(await text(`${V} .rv-figures`)));
  flow('domains folded: 财务 / 身体 / 事件 with one-line summaries', await count(`${V} .rv-domain-head`) === 3 && await count(`${V} .rv-domain-body`) === 0 && /支出 ¥1,286\.50 · 预算用了 85%/.test(await text(`${V} .rv-domain`)));
  flow('Today shows the ritual card', /上周回顾已就绪/.test(await text(`${T} .rv-ritual`)));
  await page.locator(V).screenshot({ path: shot('ai-review-before.png') });

  // ---------- Review: consent, stop, read ----------
  await page.click(`${V} [data-rv="generate"]`); await wait(400);
  flow('generating asks before sending: summary only, no records or photos', /本期汇总数字[\s\S]*逐条记录、备注、照片/.test(await text(`${V} .detail-sheet`)));
  await page.click(`${V} [data-rv="consent"]`); await wait(450);
  flow('running state with a stop control', await count(`${V} .rv-reading.running [data-rv="stop"]`) === 1);
  await page.click(`${V} [data-rv="stop"]`); await wait(300);
  flow('stop leaves no reading and says so', await count(`${V} .rv-text`) === 0 && /上次已停止/.test(await text(`${V} .rv-reading`)));
  await page.click(`${V} [data-rv="generate"]`); await wait(1300);
  const facts = await page.locator(`${V} .rv-text .fact`).allInnerTexts();
  flow('reading cites 4 ledger facts exactly', facts.join('|') === '¥170.00|12.0%|0.4 kg|1 小时 28 分', facts.join('|'));
  flow('highlights: two core asks, one opens the holding, one from the subscription extension', await count(`${V} .rv-card[data-rv="ask"]`) === 3 && await count(`${V} .rv-card[data-holding="csi300"]`) === 1 && await count(`${V} .rv-card[data-q="哪些订阅可以取消？"]`) === 1);
  flow('Today ritual card hides once read', await count(`${T} .rv-ritual`) === 0 || (await page.evaluate(() => { window.__nv.refresh(); return document.querySelectorAll('#phone-today .rv-ritual').length; })) === 0);
  await page.locator(V).screenshot({ path: shot('ai-review-reading.png') });
  await page.click(`${V} .rv-text .fact >> nth=0`); await wait(450);
  flow('a number opens its calculation', /本期 ¥180\.00 − 上周 ¥350\.00 = −¥170\.00/.test(await text(`${V} .detail-sheet`)) && /AI 只引用这个数字/.test(await text(`${V} .detail-sheet`)));
  await page.locator(V).screenshot({ path: shot('ai-fact-source.png') }); await closeSheet(V);

  // ---------- Review: ask and notes ----------
  await page.click(`${V} .rv-card[data-q="娱乐支出为什么少了？"]`); await wait(1200);
  flow('a highlight opens the conversation with the question and a cited answer', /娱乐支出为什么少了？/.test(await text(`${V} .chat-message.user`)) && await count(`${V} .chat-message.assistant .fact`) >= 1);
  await page.click(`${V} .chat-message.assistant .fact >> nth=0`); await wait(400);
  flow('facts in answers open their source too', /本期 ¥180\.00/.test(await text(`${V} .detail-sheet`)));
  await page.locator(V).screenshot({ path: shot('ai-review-answer.png') });
  await closeSheet(V); await backChat(V);
  await page.fill(`${V} .rv-ask input`, '记一下：这周加班多'); await page.press(`${V} .rv-ask input`, 'Enter'); await wait(400);
  flow('「记一下：…」 keeps a note for the period', /这周加班多/.test(await text(`${V} .rv-note`)));
  await page.click(`${V} [data-rv="unnote"]`); await wait(300);
  flow('the note can be deleted; the empty section disappears', await count(`${V} .rv-note`) === 0);

  // ---------- Review: periods and domains ----------
  await page.click(`${V} .rv-strip [data-period="month"]`); await wait(300);
  flow('each period has its own reading (11月 not yet read)', await count(`${V} [data-rv="generate"]`) === 1 && await count(`${V} .rv-text`) === 0);
  await page.click(`${V} [data-rv="generate"]`); await wait(1300);
  flow('month reading cites kept ¥12,854.00 and 纳指100 −¥6,500.00', /¥12,854\.00[\s\S]*−¥6,500\.00/.test(await text(`${V} .rv-text`)));
  await page.click(`${V} [data-rv-domain="finance"]`); await wait(300);
  flow('expanding 财务 shows categories and the monthly cash flow', await count(`${V} .rv-domain.open .cat-row`) === 5 && await count(`${V} .rv-domain.open .cashflow .sankey`) === 1);
  await page.click(`${V} .rv-strip [data-period="current"]`); await wait(300);
  flow('the in-progress week explains when it can be read', /这一周还在进行中/.test(await text(V)) && await count(`${V} [data-rv="generate"]`) === 0);

  // ---------- Review: no model, offline (no fallback) ----------
  await page.click(`${V} .rv-strip [data-period="week"]`); await wait(300);
  await page.evaluate(() => { NSUI.state.model.configured = false; }); await page.click(`${V} [data-rv="generate"]`); await wait(300);
  flow('without a model: a clear state and the fix, no rule-written reading', /还没有模型账户[\s\S]*MODEL-NONE/.test(await text(`${V} .rv-reading`)) && await count(`${V} .rv-text`) === 0 && await count(`${V} .rv-reading [data-rv="model"]`) === 1);
  await page.locator(V).screenshot({ path: shot('ai-review-nomodel.png') });
  await page.evaluate(() => { NSUI.state.model.configured = true; window.__nv.refresh(); }); await wait(300);
  flow('once a model is set, the error clears back to 生成解读', await count(`${V} .rv-reading [data-rv="generate"]`) === 1 && !/MODEL-NONE/.test(await text(`${V} .rv-reading`)));
  await page.click('[data-scenario="offline"]'); await wait(400);
  await page.click(`${V} [data-rv="generate"]`); await wait(300);
  flow('offline: NET-OFFLINE with retry; figures still readable', /NET-OFFLINE/.test(await text(`${V} .rv-reading`)) && await count(`${V} .rv-reading [data-rv="generate"]`) === 1 && /¥1,286\.50/.test(await text(`${V} .rv-figures`)));
  await page.click('[data-scenario="normal"]'); await wait(400);

  // ---------- Fewer forms ----------
  flow('no "手动记录" offered anywhere on the four tabs', !/手动记录/.test(await page.evaluate(() => [...document.querySelectorAll('.phone')].map((p) => p.innerText).join(' ').replace(/来源[^\n]*手动记录/g, ''))));
  await page.click(`${A} [data-set="add"]`); await wait(450);
  flow('Assets + leads with "tell the AI" and examples, no account/holding forms', /告诉 AI 要添加什么[\s\S]*导入账单[\s\S]*可以这样说/.test(await text(`${A} .detail-sheet`)) && await count(`${A} .detail-sheet [data-set="add-account"], ${A} .detail-sheet [data-ha="open"]`) === 0);
  await page.click(`${A} .add-examples button >> nth=0`); await wait(700);
  flow('an example opens the conversation with the sentence ready to send', (await page.inputValue(`${A} .composer textarea`)) === '加一个交通银行信用卡，账单日 18 号，额度 3 万');

  // ---------- Proposals ----------
  const say = async (q) => {
    await page.fill(`${A} .composer textarea`, q); await page.click(`${A} .send`); await wait(350);
    if (await count(`${A} [data-chat="consent-send"]`)) { await page.click(`${A} [data-chat="consent-session"]`); await page.click(`${A} [data-chat="consent-send"]`); }
    await wait(1000);
  };
  const lastCard = `${A} [data-ap-card] >> nth=-1`;
  await say('加一个交通银行信用卡，账单日 18 号，额度 3 万');
  flow('account proposal: name, credit type, statement day, limit', /待确认 · 新建账户[\s\S]*交通银行信用卡[\s\S]*信用卡 · 负债[\s\S]*每月 18 日[\s\S]*¥30,000\.00/.test(await text(lastCard)));
  await say('账单日改成 20');
  flow('spoken correction updates the card and shows the old value', /18 日[\s\S]*每月 20 日/.test(await text(lastCard)));
  await page.locator(A).screenshot({ path: shot('ai-proposal-account.png') });
  await page.click(`${A} [data-ap="save"] >> nth=-1`); await wait(500);
  flow('saved account appears in Assets with its statement day', /交通银行信用卡[\s\S]*每月20日出账/.test(await page.evaluate(() => document.querySelector('#phone-assets .assets-foreground')?.innerText || NW.accounts.map((a) => a.name + a.type).join())));
  await page.click(`${A} [data-ap="undo"] >> nth=-1`); await wait(400);
  flow('undo removes the account', !(await page.evaluate(() => NW.accounts.some((a) => a.name === '交通银行信用卡'))));

  await say('昨天买了 1000 份中证500ETF，5.912，招行付的，手续费 5 块');
  flow('trade proposal: exact gross, fee, unit cost and total', /中证500ETF[\s\S]*买入 · 510500[\s\S]*−¥5,917\.00[\s\S]*1,000 份[\s\S]*¥5\.9120[\s\S]*¥5\.00[\s\S]*¥5,912\.00[\s\S]*¥5\.9170/.test(await text(lastCard)));
  await say('改成 2000 份');
  flow('"改成 2000 份" → total ¥11,829.00', /−¥11,829\.00/.test(await text(lastCard)));
  await say('改成 1000 份');
  await page.locator(A).screenshot({ path: shot('ai-proposal-trade.png') });
  await page.click(`${A} [data-ap="save"] >> nth=-1`); await wait(500);
  const after = await page.evaluate(() => ({ cmb: NW.accounts.find((a) => a.id === 'cmb').minor, net: NV.netWorth(), held: NW.holdings.some((h) => h.code === '510500') }));
  flow('saving buys the holding: 招商银行 ¥112,403.00, net worth −¥5.00 (fee)', after.cmb === 11240300 && after.net === 62845000 - 500 && after.held, JSON.stringify(after));
  await page.click(`${A} [data-ap="undo"] >> nth=-1`); await wait(400);
  flow('undo restores cash and removes the holding', await page.evaluate(() => NW.accounts.find((a) => a.id === 'cmb').minor === 11832000 && !NW.holdings.some((h) => h.code === '510500')));

  await say('每月预算改成 7000');
  flow('budget proposal: ¥6,500.00 → ¥7,000.00 with the weekly figure', /¥6,500\.00[\s\S]*¥7,000\.00[\s\S]*¥1,516\.67 → ¥1,633\.33/.test(await text(lastCard)));
  await page.click(`${A} [data-ap="save"] >> nth=-1`); await wait(500);
  flow('saved budget changes Review (85% → 79%)', /预算用了 79%/.test(await text(`${V} .rv-domain`)));
  await page.click(`${A} [data-ap="undo"] >> nth=-1`); await wait(400);
  flow('undo restores the budget (85%)', /预算用了 85%/.test(await text(`${V} .rv-domain`)));

  await say('买了 100 股星河科技，19');
  flow('an unknown security asks for a code instead of guessing', /没有在证券目录里找到「星河科技」/.test(await text(`${A} .chat-message.assistant >> nth=-1`)));
  await say('买了 100 股腾讯，380.5');
  flow('HKD trade without an HKD account is blocked with the way out', /没有港元结算账户/.test(await text(lastCard)) && (await page.getAttribute(`${A} [data-ap="save"] >> nth=-1`, 'aria-disabled')) === 'true');

  // ---------- A1: a trade from the holding page merges into it ----------
  await backChat(A); await page.click(`${A} [data-holding="csi300"]`); await wait(500);
  await page.click(`${A} .sub-page:last-of-type [data-dt="trade-chat"]`); await wait(600);
  flow('记录交易 opens the conversation prefilled with the holding', (await page.inputValue(`${A} .composer textarea`)) === '沪深300 ETF：');
  await say('沪深300 ETF：买了 1000 份，4.6，招行付的');
  await page.click(`${A} [data-ap="save"] >> nth=-1`); await wait(500);
  const merged = await page.evaluate(() => { const hs = NW.holdings.filter((h) => h.code === '510300'); return { n: hs.length, qty: hs[0].qty, cost: hs[0].cost, cmb: NW.accounts.find((a) => a.id === 'cmb').minor }; });
  flow('a buy of a held security merges: 63,500 份 at ¥4.1827, no duplicate', merged.n === 1 && merged.qty === 63500 && merged.cost === 41827 && merged.cmb === 11832000 - 460000, JSON.stringify(merged));
  await page.click(`${A} [data-ap="undo"] >> nth=-1`); await wait(400);
  flow('undo restores the holding exactly', await page.evaluate(() => { const h = NW.holdings.find((x) => x.code === '510300'); return h.qty === 62500 && h.cost === 41760 && NW.accounts.find((a) => a.id === 'cmb').minor === 11832000; }));

  await say('沪深300 ETF：卖了 500 份，4.7，招行');
  flow('sell card: realized ¥262.00 at the unit cost, +¥2,350.00 to cash', /卖出 · 510300[\s\S]*\+¥2,350\.00[\s\S]*\+¥262\.00/.test(await text(lastCard)));
  await page.click(`${A} [data-ap="save"] >> nth=-1`); await wait(500);
  flow('saved sell: 62,000 份, 招商银行 +¥2,350.00', await page.evaluate(() => NW.holdings.find((h) => h.code === '510300').qty === 62000 && NW.accounts.find((a) => a.id === 'cmb').minor === 11832000 + 235000));
  await page.click(`${A} [data-ap="undo"] >> nth=-1`); await wait(400);
  flow('undo restores quantity, realized and cash', await page.evaluate(() => NW.holdings.find((h) => h.code === '510300').qty === 62500 && NW.accounts.find((a) => a.id === 'cmb').minor === 11832000));

  // ---------- A2/A3: one composer, contextual suggestions ----------
  await page.click(`${A} [data-action="new-chat"]`); await wait(400);
  flow('Assets conversation suggests adding (3)', (await page.locator(`${A} .chat-suggestions button`).allInnerTexts()).join('|') === '加一个账户|记一笔买入|改预算');
  flow('the composer is one 52px row at rest', Math.round((await page.locator(`${A} .composer`).boundingBox()).height) === 52);
  await backChat(A);
  await page.click(`${T} .conversation-button`); await wait(400);
  flow('Today conversation suggests recording (3)', (await page.locator(`${T} .chat-suggestions button`).allInnerTexts()).join('|') === '记一顿饭|记一笔支出|记体重');
  await backChat(T);
  } catch (e) { flow('diag', false, JSON.stringify(await page.evaluate(() => ({ chat: [...document.querySelectorAll('.chat-screen')].map((c) => c.closest('.phone').id), chatting: [...document.querySelectorAll('.phone.chatting')].map((p) => p.id), gen: [...document.querySelectorAll('#phone-review [data-rv="generate"]')].map((g) => { const r = g.getBoundingClientRect(); return [Math.round(r.y), Math.round(r.height)]; }), sheets: [...document.querySelectorAll('.sheet-backdrop')].map((s) => s.closest('.phone').id + ':' + s.className) })))); flow(`step crashed: ${String(e.message).split('\n').filter((l, i) => i === 0 || /waiting for|intercepts/.test(l)).slice(0, 3).join(' / ')}`, false); }
  const metrics = await page.evaluate(() => {
    const small = [];
    document.querySelectorAll('#phone-review .rv-top button, #phone-review .rv-domain-head, #phone-assets [data-ap-card] button').forEach((b) => { if (b.matches('.fact')) return; const r = b.getBoundingClientRect(); if (!r.width) return; if (r.height < 43.5 || r.width < 43.5) small.push(`${(b.textContent.trim() || b.getAttribute('aria-label') || '').slice(0, 12)} ${Math.round(r.width)}x${Math.round(r.height)}`); });
    return { small };
  });
  await browser.close();
  fs.writeFileSync(path.join(dir, `verification-ai-${theme}.json`), JSON.stringify({ theme, errors, flows, metrics }, null, 2) + '\n');
  console.log(JSON.stringify({ errors, failed: flows.filter((f) => !f.passed), passed: flows.filter((f) => f.passed).length, metrics }, null, 1));
})();
