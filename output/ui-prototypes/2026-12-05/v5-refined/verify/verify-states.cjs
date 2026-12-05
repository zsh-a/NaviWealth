// Verify the state catalog: first use (empty), offline, loading and error across the four tabs and
// the conversation, explicit retry without duplicating the turn, and restoring Normal, per theme.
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
  const T = '#phone-today', R = '#phone-records', A = '#phone-assets', V = '#phone-review';
  const scenario = async (s) => { await page.click(`[data-scenario="${s}"]`); await wait(450); };
  await page.goto(`file://${dir}/index.html?mode=overview&theme=${theme}`); await wait(500);
  flow('presentation switch offers five scenarios, Normal selected', await page.locator('[data-scenario]').count() === 5 && await page.locator('[data-scenario="normal"].selected').count() === 1);

  // First use
  await scenario('empty');
  flow('empty Today: next step, Garmin and goal shortcuts', /今天还没有记录[\s\S]*开始记录[\s\S]*连接 Garmin[\s\S]*设定每日热量目标/.test(await text(T)));
  flow('empty Records offers recording and statement import', /还没有记录[\s\S]*导入账单/.test(await text(R)));
  flow('empty Assets explains derived net worth and offers a first account', /添加第一个账户[\s\S]*净资产由账户与持仓推导[\s\S]*告诉 AI 添加账户/.test(await text(A)));
  flow('empty Review shows progress toward a week (1 / 7)', /记满一周后显示回顾[\s\S]*已记录 1 \/ 7 天/.test(await text(V)) && await page.locator(`${V} .empty-progress[role="meter"]`).count() === 1);
  await page.screenshot({ path: shot('states-empty.png') });
  await page.click(`${A} .empty-state [data-action="chat"]`); await wait(600);
  flow('empty Assets action opens the conversation ready to add an account', (await page.inputValue(`${A} .composer textarea`)) === '加一个');
  await page.click(`${A} [data-action="back-chat"]`); await wait(300);
  await page.click(`${R} .empty-state [data-imp="start"]`); await wait(450);
  flow('empty Records action opens statement sources', /支付宝账单/.test(await text(`${R} .detail-sheet`)));
  await page.click(`${R} [data-action="close-sheet"]`); await wait(300);

  // Offline
  await scenario('offline');
  flow('offline banner on all four tabs', (await Promise.all([T, R, A, V].map((p) => page.locator(`${p} .state-banner`).count()))).every((n) => n === 1));
  flow('Assets offline banner says quotes pause and records still save', /行情暂停更新[\s\S]*照常保存在本机/.test(await text(`${A} .state-banner`)));
  await page.screenshot({ path: shot('states-offline.png') });
  await page.click(`${T} .conversation-button`); await wait(400);
  await page.fill(`${T} .composer textarea`, '午餐花了48元'); await page.click(`${T} .send`); await wait(450);
  await page.click(`${T} [data-chat="consent-send"]`); await wait(1100);
  flow('offline send fails with a code and keeps the message; no card', /没有网络连接[\s\S]*NET-OFFLINE/.test(await text(`${T} .chat-error`)) && await page.locator(`${T} .rec-card`).count() === 0 && await page.locator(`${T} .chat-message.user`).count() === 1);
  await page.locator(T).screenshot({ path: shot('states-chat-offline.png') });
  await page.click(`[data-scenario="normal"]`); await wait(450);
  await page.click(`${T} .conversation-button`); await wait(400);
  await page.click(`${T} [data-chat="err-retry"]`); await wait(1100);
  flow('explicit retry after reconnecting produces the card without a second user turn', await page.locator(`${T} .rec-card`).count() === 1 && await page.locator(`${T} .chat-message.user`).count() === 1);
  await page.click(`${T} [data-action="back-chat"]`); await wait(300);

  // Loading
  await scenario('loading');
  flow('loading: Garmin vitals show skeletons and syncing note', await page.locator(`${T} .skeleton[aria-busy="true"]`).count() === 4 && /正在同步 Garmin/.test(await text(T)));
  flow('loading: Assets shows quote progress, values still readable', /正在更新行情/.test(await text(`${A} .state-progress`)) && /¥628,450/.test(await text(`${A} .net-worth`)));
  await page.screenshot({ path: shot('states-loading.png') });

  // Error
  await scenario('error');
  flow('error: Today keeps last data with a Garmin failure banner', /Garmin 同步失败[\s\S]*12月3日/.test(await text(`${T} .state-banner`)) && /1,480/.test(await text(`${T} .intake-number`)));
  flow('error: Assets keeps last quotes with retry', /行情更新失败[\s\S]*12月4日/.test(await text(`${A} .state-banner`)) && await page.locator(`${A} .state-banner [data-st="retry-quotes"]`).count() === 1);
  await page.screenshot({ path: shot('states-error.png') });
  await page.click(`${T} .state-banner [data-set="fix"]`); await wait(450);
  flow('banner action opens the Garmin fix', /重新连接/.test(await text(`${T} .detail-sheet`)));
  await page.click(`${T} [data-action="close-sheet"]`); await wait(300);
  await page.click(`${V} .conversation-button`); await wait(400);
  await page.fill(`${V} .composer textarea`, '今天早上体重68.2'); await page.click(`${V} .send`); await wait(450);
  await page.click(`${V} [data-chat="consent-send"]`); await wait(1100);
  flow('model error shows the diagnostic code and no write', /模型服务返回错误[\s\S]*AUTH-401/.test(await text(`${V} .chat-error`)) && await page.locator(`${V} .rec-card`).count() === 0);
  await page.locator(V).screenshot({ path: shot('states-chat-error.png') });
  await page.click(`${V} [data-chat="err-model"]`); await wait(900);
  flow('"打开模型设置" opens the model account page', await page.locator(`${V} .sub-page[data-page-id="model"]`).count() === 1);

  // Back to Normal and deep link
  await scenario('normal');
  flow('Normal restores the demo content', /1,480/.test(await text(`${T} .intake-number`)) && await page.locator('.state-banner, .empty-state').count() === 0);
  await page.goto(`file://${dir}/index.html?mode=overview&theme=${theme}&state=empty`); await wait(500);
  flow('?state=empty opens first use with the switch selected', await page.locator('[data-scenario="empty"].selected').count() === 1 && await page.locator('.empty-state').count() === 4);
  const metrics = await page.evaluate(() => {
    let min = 99, minText = ''; const small = [];
    document.querySelectorAll('.empty-state, .state-banner, .state-pad').forEach((root) => {
      root.querySelectorAll('*').forEach((el) => { if (![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())) return; const f = parseFloat(getComputedStyle(el).fontSize); if (f < min) { min = f; minText = el.textContent.trim().slice(0, 16); } });
      root.querySelectorAll('button').forEach((b) => { const r = b.getBoundingClientRect(); if (!r.width) return; const a = getComputedStyle(b, '::after'); let h = r.height, w = r.width; if (a.content !== 'none' && a.position === 'absolute') { h -= (parseFloat(a.top) || 0) + (parseFloat(a.bottom) || 0); w -= (parseFloat(a.left) || 0) + (parseFloat(a.right) || 0); } if (h < 43.5 || w < 43.5) small.push(`${(b.textContent.trim() || b.getAttribute('aria-label') || '').slice(0, 12)} ${Math.round(w)}x${Math.round(h)}`); });
    });
    return { minFont: min, minText, small };
  });
  await browser.close();
  fs.writeFileSync(path.join(dir, `verification-states-${theme}.json`), JSON.stringify({ theme, errors, flows, metrics }, null, 2) + '\n');
  console.log(JSON.stringify({ errors, failed: flows.filter((f) => !f.passed), passed: flows.filter((f) => f.passed).length, metrics }, null, 1));
})();
