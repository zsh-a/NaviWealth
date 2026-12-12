// Verify form components (date picker, option list, secure field) and the high-risk pages
// (model account editor, backup & staged restore), per theme.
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
  const text = async (sel) => (await page.locator(sel).first().innerText()).replace(/\s+/g, ' ');
  const T = '#phone-today', R = '#phone-records', A = '#phone-assets', V = '#phone-review';
  const P = (p) => `${p} .sub-page:last-of-type`, S = (p) => `${p} .detail-sheet`;
  await page.goto(`file://${dir}/index.html?mode=overview&theme=${theme}`); await wait(500);

  // ---------- Date picker (Records jump) ----------
  await page.click(`${R} [data-action="calendar"]`); await wait(450);
  flow('date picker: month grid, today, future disabled, record dots', await page.locator(`${R} .dp-day`).count() === 31 && await page.locator(`${R} .dp-day.today`).count() === 1 && (await page.getAttribute(`${R} .dp-day[data-k="2026-12-06"]`, 'aria-disabled')) === 'true' && await page.locator(`${R} .dp-day.marked`).count() === 3);
  await page.click(`${R} .dp-quick button:nth-child(2)`); await wait(120);
  flow('quick pick 昨天 selects 12月4日', /选择 12月4日/.test(await text(`${R} [data-nf="date-ok"]`)));
  await page.locator(R).screenshot({ path: shot('form-date.png') });
  await page.click(`${R} .dp-day[data-k="2026-12-06"]`, { force: true }); await wait(100);
  flow('future day cannot be selected', /选择 12月4日/.test(await text(`${R} [data-nf="date-ok"]`)));
  await page.click(`${R} [data-nf="month"][data-step="-1"]`); await wait(120);
  flow('month navigation shows 2026年11月', /2026年11月/.test(await text(`${R} .dp-head`)));
  await page.click(`${R} .dp-day[data-k="2026-11-30"]`); await page.click(`${R} [data-nf="date-ok"]`); await wait(450);
  flow('a day without records says so', /2026年11月30日没有记录/.test(await text(`${R} .toast`)));

  // ---------- You page: birth date, option lists ----------
  await page.click(`${T} [data-action="settings"]`); await wait(400); await page.click(`${T} [data-page="you"]`); await wait(400);
  await page.click(`${P(T)} [data-nf="you-birth"]`); await wait(450);
  flow('birth date opens on 1991年4月 with year navigation', /1991年4月/.test(await text(`${T} .dp-head`)) && await page.locator(`${T} [data-nf="month"][data-step="12"]`).count() === 1);
  await page.click(`${T} .dp-day[data-k="1991-04-20"]`); await page.click(`${T} [data-nf="date-ok"]`); await wait(450);
  flow('birth date auto-saves with age', /1991年4月20日 · 35 岁/.test(await text(P(T))));
  await page.click(`${P(T)} [data-nf="you-alg"]`); await wait(450);
  flow('option list shows descriptions and the current choice', await page.locator(`${T} .opt-row`).count() === 3 && await page.locator(`${T} .opt-row[aria-checked="true"]`).count() === 1);
  await page.locator(T).screenshot({ path: shot('form-options.png') });
  await page.click(`${T} .opt-row[data-v="实验"]`); await wait(700);
  flow('choosing closes and auto-saves', /体脂秤估算算法 实验/.test(await text(P(T))) && await page.locator(`${T} .sheet-backdrop`).count() === 0);
  await page.click(`${P(T)} [data-set="back"]`); await wait(350);

  // ---------- Model account ----------
  await page.click(`${P(T)} [data-id="model"]`); await wait(450);
  flow('model account page: hero, protocol, fields, consent scope', await page.locator(`${P(T)} .dt-hero`).count() === 1 && /接口协议 Anthropic Messages/.test(await text(P(T))) && /授权范围/.test(await text(P(T))));
  await page.click(`${P(T)} [data-nf="reveal"]`); await wait(80);
  flow('secure field reveals and hides the key', (await page.getAttribute(`${P(T)} [data-dtf="m-key"]`, 'type')) === 'text');
  await page.click(`${P(T)} [data-nf="protocol"]`); await wait(450); await page.click(`${T} .opt-row[data-v="openai-responses"]`); await wait(700);
  flow('protocol change swaps the default address and clears the default model', (await page.inputValue(`${P(T)} [data-dtf="m-url"]`)) === 'https://api.openai.com/v1' && (await page.inputValue(`${P(T)} [data-dtf="m-model"]`)) === '');
  await page.click(`${P(T)} [data-nf="m-test"]`); await wait(150);
  flow('test validates before connecting (model required)', /请输入模型名称/.test(await text(P(T))));
  await page.fill(`${P(T)} [data-dtf="m-model"]`, 'text-only-1'); await page.click(`${P(T)} [data-nf="m-test"]`); await wait(900);
  flow('failure: model without image input, with diagnostic code', /不支持图片输入[\s\S]*MODEL-NO-IMAGE/.test(await text(P(T))));
  await page.fill(`${P(T)} [data-dtf="m-model"]`, 'vision-1'); await page.fill(`${P(T)} [data-dtf="m-key"]`, 'sk-bad-key'); await page.click(`${P(T)} [data-nf="m-test"]`); await wait(900);
  flow('failure: authentication (AUTH-401)', /认证失败[\s\S]*AUTH-401/.test(await text(P(T))));
  await page.locator(T).screenshot({ path: shot('form-model-fail.png') });
  await page.fill(`${P(T)} [data-dtf="m-key"]`, 'sk-good-key-9c2d'); await page.click(`${P(T)} [data-nf="m-test"]`); await wait(900);
  flow('success: 连接正常', /连接正常 · 0\.8 秒/.test(await text(P(T))));
  await page.click(`${P(T)} [data-nf="m-save"]`); await wait(700);
  flow('save returns to settings with new provider; consent will be asked again', /AI 模型 OpenAI Responses/.test(await text(P(T))) && /重新询问/.test(await text(`${T} .toast`)));
  await page.click(`${P(T)} [data-id="model"]`); await wait(450);
  await page.click(`${P(T)} [data-nf="m-remove"]`); await wait(450); await page.click(`${T} [data-nf="m-remove-ok"]`); await wait(900);
  flow('removing the model adds a needs-attention item (with the preset Garmin one: 2)', /2 项需要处理/.test(await text(`${P(T)} .status-card`)) && /AI 模型未设置/.test(await text(`${P(T)} .attention-row[data-id="model"]`)));
  await page.click(`${P(T)} .attention-row[data-id="model"]`); await wait(450); await page.click(`${P(T)} [data-nf="m-save"]`); await wait(700);
  flow('fixing from attention removes the model item (back to 1)', /1 项需要处理/.test(await text(`${P(T)} .status-card`)) && await page.locator(`${P(T)} .attention-row[data-id="model"]`).count() === 0);

  // ---------- Backup & restore ----------
  await page.click(`${P(T)} [data-id="webdav"]`); await wait(450);
  flow('backup page: status, actions, folder, encryption, 4 backups', await page.locator(`${P(T)} .dt-hero`).count() === 1 && await page.locator(`${P(T)} [data-nf="r-start"]`).count() === 5 && /备份密码/.test(await text(P(T))));
  await page.locator(T).screenshot({ path: shot('form-backup.png') });
  await page.click(`${P(T)} [data-nf="r-start"][data-id="bad"]`); await wait(450);
  flow('corrupt backup is rejected without touching data', /当前数据没有任何改动/.test(await text(S(T))));
  await page.click(`${T} [data-action="close-sheet"]`); await wait(300);
  await page.click(`${P(T)} [data-nf="r-start"][data-id="b2"]`); await wait(450);
  flow('restore step 1: impact comparison and passphrase', /将发生的变化[\s\S]*记录 当前 \d+ 条 → 205 条/.test(await text(S(T))));
  await page.fill(`${T} [data-dtf="r-pass"]`, 'wrong-pass'); await page.click(`${T} [data-nf="r-verify"]`); await wait(150);
  flow('wrong passphrase is rejected inline', /备份密码不对/.test(await text(S(T))));
  await page.fill(`${T} [data-dtf="r-pass"]`, 'navi1234'); await page.click(`${T} [data-nf="r-verify"]`); await wait(500);
  flow('checks run one by one (dry run, no writes)', /校验期间不会改动任何数据/.test(await text(S(T))));
  await wait(1200);
  flow('confirm step: destructive action disabled until acknowledged', (await page.getAttribute(`${T} [data-nf="r-go"]`, 'aria-disabled')) === 'true' && (await text(S(T))).match(/通过/g)?.length === 4);
  await page.click(`${T} [data-nf="r-ack"]`); await wait(150);
  await page.locator(T).screenshot({ path: shot('form-restore-confirm.png') });
  await page.click(`${T} [data-nf="r-go"]`); await wait(300);
  flow('restore completes and keeps a safety backup', /恢复完成/.test(await text(S(T))) && /恢复前的数据已另存/.test(await text(S(T))));
  await page.click(`${T} [data-action="close-sheet"]`); await wait(350);
  flow('safety backup appears in the list', /恢复前 · 今天/.test(await text(P(T))));
  await page.click(`${P(T)} [data-nf="b-pass"]`); await wait(450);
  await page.fill(`${T} [data-dtf="p-new"]`, 'abcdefgh'); await page.fill(`${T} [data-dtf="p-again"]`, 'abcdefgx'); await page.click(`${T} [data-nf="b-pass-ok"]`); await wait(120);
  flow('passphrase change validates both entries', /两次输入不一致/.test(await text(S(T))));
  await page.click(`${T} [data-action="close-sheet"]`); await wait(300);
  flow('phone frames never scroll', await page.evaluate(() => [...document.querySelectorAll('.phone')].every((p) => p.scrollTop === 0)));

  const metrics = await page.evaluate(() => {
    let min = 99, minText = ''; const small = [];
    document.querySelectorAll('.sub-page, .detail-sheet').forEach((root) => {
      root.querySelectorAll('*').forEach((el) => { if (![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())) return; const f = parseFloat(getComputedStyle(el).fontSize); if (f < min) { min = f; minText = el.textContent.trim().slice(0, 16); } });
      root.querySelectorAll('button').forEach((b) => { const r = b.getBoundingClientRect(); if (!r.width) return; const a = getComputedStyle(b, '::after'); let h = r.height, w = r.width; if (a.content !== 'none' && a.position === 'absolute') { h -= (parseFloat(a.top) || 0) + (parseFloat(a.bottom) || 0); w -= (parseFloat(a.left) || 0) + (parseFloat(a.right) || 0); } if (h < 43.5 || w < 43.5) small.push(`${(b.textContent.trim() || b.getAttribute('aria-label') || '').slice(0, 12)} ${Math.round(w)}x${Math.round(h)}`); });
    });
    return { minFont: min, minText, small };
  });
  await browser.close();
  fs.writeFileSync(path.join(dir, `verification-forms-${theme}.json`), JSON.stringify({ theme, errors, flows, metrics }, null, 2) + '\n');
  console.log(JSON.stringify({ errors, failed: flows.filter((f) => !f.passed), passed: flows.filter((f) => f.passed).length, metrics }, null, 1));
})();
