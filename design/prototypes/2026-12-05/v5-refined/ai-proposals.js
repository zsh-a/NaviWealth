// AI proposals for accounts, trades and budget changes (prototype; owner-authorized 2026-12-05).
// What the user says becomes a draft card in the conversation; nothing is written until Confirm and
// save, which writes atomically through the shared write path and leaves a receipt with View and Undo.
// Corrections are spoken ("改成 2000 份"); settlement accounts are chips. The scripted matcher stands in
// for the model: the real app sends the sentence plus account and catalog names to the user's model.
const NAP = (() => {
  'use strict';
  const host = () => window.__nv, { money } = NV;
  const props = {}; let seq = 0;
  const DAY = { today: ['2026-12-05', '今天'], yesterday: ['2026-12-04', '昨天'] };
  const num = (s) => Number(String(s).replace(/,/g, ''));
  const minor = (v, wan) => Math.round(num(v) * (wan ? 1000000 : 100));
  const p4 = (u, cur = 'CNY') => NV.priceIn(u, cur);

  // ---------- Scripted model: sentence → proposal ----------
  function parse(text) {
    const budget = /(?:每月|月度?)?预算(?:改成|改为|设为|调到|调成)\s*(\d[\d,]*(?:\.\d{1,2})?)\s*(万)?/.exec(text);
    if (budget) return { type: 'budget', from: NW.review.month.budget, to: minor(budget[1], budget[2]) };
    // 「买了 1000 份沪深300ETF，4.6」, 「卖了 500 份沪深300ETF，4.7」, 「沪深300 ETF 分红 1250 元」, or from a holding
    // page with its name first: 「沪深300 ETF：卖了 500 份，4.7」.
    const pre = /^([^：:]+)[：:]\s*(.+)$/.exec(text), named = pre ? pre[1].trim() : null, rest = pre ? pre[2] : text;
    const findSec = (name) => { const n = name.replace(/\s/g, ''); return NCAT.find((c) => c.code === n || n.includes(c.name.replace(/\s/g, '')) || c.alias.some((a) => n.includes(a))); };
    const fee = /手续费\s*(\d+(?:\.\d{1,2})?)\s*(?:元|块)?/.exec(text), acc = /招行|招商/.test(text) ? 'cmb' : /支付宝/.test(text) ? 'alipay' : null;
    const div = named ? /分红\s*(\d[\d,]*(?:\.\d{1,2})?)\s*(?:元|块)?/.exec(rest) : /([^，,。\s]+(?:\s?ETF)?)\s*分红\s*(\d[\d,]*(?:\.\d{1,2})?)\s*(?:元|块)?/.exec(text);
    if (div) {
      const sec = findSec(named || div[1]), held = sec && NW.holdings.find((x) => x.code === sec.code);
      if (!held) return { type: 'unknown', text: `没有找到持有中的「${named || div[1]}」，分红需要对应一个持仓。` };
      return { type: 'dividend', sec, held: held.id, amount: minor(named ? div[1] : div[2]), account: acc || 'cmb', inferred: !acc, day: /昨天/.test(text) ? 'yesterday' : 'today' };
    }
    const m = (named ? /(买|卖)了?\s*(\d[\d,]*)\s*(股|份)\s*[，,]\s*(?:单价|价格|成交价)?\s*(\d+(?:\.\d{1,4})?)/ : /(买|卖)了?\s*(\d[\d,]*)\s*(股|份)\s*([^，,。]+?)\s*[，,]\s*(?:单价|价格|成交价)?\s*(\d+(?:\.\d{1,4})?)/).exec(rest);
    if (m) {
      const name = named || m[4], price = named ? m[4] : m[5], sec = findSec(name);
      if (!sec) return { type: 'unknown', text: `没有在证券目录里找到「${name.replace(/\s/g, '')}」。可以换成代码再说一次，例如「510500」。` };
      const side = m[1] === '卖' ? 'sell' : 'trade', held = NW.holdings.find((x) => x.code === sec.code);
      if (side === 'sell' && !held) return { type: 'unknown', text: `你没有持有「${sec.name}」，不能记卖出。` };
      return { type: side, sec, held: held?.id, qty: num(m[2]), price: Math.round(num(price) * 10000), fee: fee ? minor(fee[1]) : 0, account: acc, inferred: !acc, day: /昨天/.test(text) ? 'yesterday' : 'today', unit: m[3] };
    }
    const acct = /(?:加|新建|添加|开)(?:了)?(?:一个|一张)?\s*([^，,。]+?(?:信用卡|储蓄卡|借记卡|账户|钱包|现金|卡))/.exec(text);
    if (acct) {
      const name = acct[1].replace(/账户$/, ''), credit = /信用卡|花呗|白条/.test(name);
      const day = /账单日\s*(\d{1,2})/.exec(text), limit = /额度\s*(\d[\d,]*(?:\.\d+)?)\s*(万)?/.exec(text), bal = /(?:余额|里面有|有)\s*(\d[\d,]*(?:\.\d{1,2})?)\s*(万)?\s*(?:元|块)?/.exec(text);
      const cur = /港元|港币|HKD/i.test(text) ? 'HKD' : /美元|USD/i.test(text) ? 'USD' : 'CNY';
      return { type: 'account', name, kind: credit ? 'credit' : /现金/.test(name) ? 'cash' : /支付宝|微信|钱包/.test(name) ? 'wallet' : 'bank', day: day ? +day[1] : null, limit: limit ? minor(limit[1], limit[2]) : null, opening: bal && !credit ? minor(bal[1], bal[2]) : 0, cur };
    }
    return null;
  }
  const KIND = { credit: ['信用卡 · 负债', 'card'], cash: ['现金', 'wallet'], wallet: ['数字钱包', 'wallet'], bank: ['银行账户', 'bank'] };
  const settleOptions = (pr) => NW.accounts.filter((a) => !a.archived && a.minor >= 0 && NV.curOf(a) === pr.sec.currency);
  const totals = (pr) => { const gross = Math.round(pr.qty * pr.price / 100); return { gross, total: gross + pr.fee, unit: Math.round((pr.qty * pr.price + pr.fee * 100) / pr.qty) }; };
  const sellNums = (pr) => { const h = NW.holdings.find((x) => x.id === pr.held), gross = Math.round(pr.qty * pr.price / 100); return { h, gross, total: gross - pr.fee, realized: Math.round(pr.qty * (pr.price - h.cost) / 100) - pr.fee }; };
  const ledgerOf = (id) => NDUI.HOLD[id] || (NDUI.HOLD[id] = { dividends: 0, realized: 0, spark: [], trades: [] });
  function blockers(pr) {
    const out = [], acc = NW.accounts.find((a) => a.id === pr.account);
    if (pr.type === 'dividend') return !acc || pr.inferred ? ['确认入账账户'] : [];
    if (pr.type === 'sell') { const { h } = sellNums(pr); if (pr.qty > h.qty) out.push(`超过持有的 ${NV.fmtInt(h.qty)} ${pr.unit}`); if (!acc || pr.inferred) out.push('确认结算账户'); return out; }
    if (pr.type !== 'trade') return [];
    if (!settleOptions(pr).length) out.push(`没有${{ HKD: '港元', USD: '美元' }[pr.sec.currency] || '人民币'}结算账户，可以说「加一个${{ HKD: '港元', USD: '美元' }[pr.sec.currency] || ''}账户」`);
    else if (!acc || pr.inferred) out.push('确认结算账户');
    else if (acc.minor < totals(pr).total) out.push(`${acc.name}余额不足`);
    return out;
  }

  // ---------- Conversation hook ----------
  function interpret(text, state) {
    const pending = Object.values(props).filter((x) => x.status === 'pending'), last = pending.at(-1);
    const fixQty = /(?:改成|改为)\s*(\d[\d,]*)\s*(股|份)/.exec(text), fixDay = /账单日(?:改成|改为)\s*(\d{1,2})/.exec(text), fixFee = /手续费(?:改成|改为)\s*(\d+(?:\.\d{1,2})?)/.exec(text);
    if (last && (fixQty || fixDay || fixFee)) {
      if (fixQty && last.type === 'trade') { last.was = { qty: last.qty }; last.qty = num(fixQty[1]); }
      else if (fixDay && last.type === 'account') { last.was = { day: last.day }; last.day = +fixDay[1]; }
      else if (fixFee && last.type === 'trade') { last.was = { fee: last.fee }; last.fee = minor(fixFee[1]); }
      else return null;
      rerender(last.id); return { text: '已更新这张卡片，确认后才会写入。' };
    }
    const pr = parse(text); if (!pr) return null;
    if (pr.type === 'unknown') return { text: pr.text };
    const id = `ap-${++seq}`; props[id] = { id, status: 'pending', ...pr };
    const lead = { sell: '整理成了一笔卖出，检查后保存。', dividend: '整理成了一笔分红，检查后保存。', budget: '整理成了一项预算修改。', trade: pr.inferred ? '整理成了一笔买入。结算账户需要你选一下。' : '整理成了一笔买入，检查后保存。', account: '整理成了一个新账户，检查后保存。' }[pr.type];
    return { text: lead, proposal: id };
  }

  // ---------- Card ----------
  const row = (k, v, cls = '') => `<div class="detail-row dt-fact ${cls}"><span>${k}</span><span>${v}</span></div>`;
  const was = (pr, key, fmt) => (pr.was && pr.was[key] !== undefined ? `<s class="rec-was">${fmt(pr.was[key])}</s> ` : '');
  function body(pr) {
    if (pr.type === 'budget') return `<div class="dt-id">${C.disc('wallet')}<div><div class="dt-title">月度预算</div><div class="row-sub">回顾里的周预算按月折算</div></div></div>
      <div class="detail-group rec-fields">${row('现在', money(pr.from))}${row('改为', `<b class="number">${money(pr.to)}</b>`)}${row('周预算', `${money(Math.round(pr.from * 7 / 30))} → ${money(Math.round(pr.to * 7 / 30))}`)}</div>`;
    if (pr.type === 'account') {
      const [type, ic] = KIND[pr.kind];
      return `<div class="dt-id">${C.disc(ic)}<div><div class="dt-title">${pr.name}</div><div class="row-sub">${type}${pr.cur !== 'CNY' ? ` · ${pr.cur}` : ''}</div></div></div>
        <div class="detail-group rec-fields">${pr.kind === 'credit' ? `${row('账单日', pr.day ? `${was(pr, 'day', (d) => `${d} 日`)}每月 ${pr.day} 日` : '<span class="muted">未设置</span>')}${row('额度', pr.limit ? money(pr.limit) : '<span class="muted">未设置</span>')}${row('当前欠款', money(0))}`
          : row('期初余额', NV.moneyIn(pr.opening, pr.cur))}</div>`;
    }
    const accChips = (label) => { const opts = settleOptions(pr); return `<div class="detail-row rec-account ${pr.inferred ? 'is-missing' : ''}"><span>${label}${pr.inferred ? '<em class="tag warn">请选择</em>' : ''}</span></div><div class="choice-chips rec-chips" role="radiogroup" aria-label="${label}">${opts.map((a) => `<button role="radio" aria-checked="${a.id === pr.account && !pr.inferred}" class="${a.id === pr.account ? (pr.inferred ? 'suggested' : 'selected') : ''}" data-ap="account" data-id="${pr.id}" data-v="${a.id}">${a.name}</button>`).join('')}</div>`; };
    if (pr.type === 'dividend') return `<div class="dt-id">${C.disc('holding')}<div><div class="dt-title">${pr.sec.name}</div><div class="row-sub">分红 · ${pr.sec.code} · ${DAY[pr.day][1]}</div></div><div class="rec-figure"><span class="money gain">${NV.moneyIn(pr.amount, pr.sec.currency, true)}</span></div></div>
      <div class="detail-group rec-fields">${row('分红金额', NV.moneyIn(pr.amount, pr.sec.currency))}${accChips('入账账户')}</div>`;
    if (pr.type === 'sell') {
      const n = sellNums(pr), cur = pr.sec.currency;
      return `<div class="dt-id">${C.disc('holding')}<div><div class="dt-title">${pr.sec.name}</div><div class="row-sub">卖出 · ${pr.sec.code} · ${DAY[pr.day][1]}</div></div><div class="rec-figure"><span class="money">${NV.moneyIn(n.total, cur, true)}</span></div></div>
        <div class="detail-group rec-fields">${row('数量', `${was(pr, 'qty', (q) => `${NV.fmtInt(q)} ${pr.unit}`)}${NV.fmtInt(pr.qty)} ${pr.unit}<small> 持有 ${NV.fmtInt(n.h.qty)}</small>`)}${row('成交单价', p4(pr.price, cur))}${row('手续费', NV.moneyIn(pr.fee, cur))}${row('成交金额', NV.moneyIn(n.gross, cur))}${row('已实现盈亏', `<span class="${NV.tone(n.realized)}">${NV.moneyIn(n.realized, cur, true)}</span><small> 按单位成本 ${p4(n.h.cost, cur)}</small>`)}${accChips('结算账户')}</div>`;
    }
    const t = totals(pr), cur = pr.sec.currency, opts = settleOptions(pr);
    const chips = opts.map((a) => `<button role="radio" aria-checked="${a.id === pr.account && !pr.inferred}" class="${a.id === pr.account ? (pr.inferred ? 'suggested' : 'selected') : ''}" data-ap="account" data-id="${pr.id}" data-v="${a.id}">${a.name}</button>`).join('');
    return `<div class="dt-id">${C.disc('holding')}<div><div class="dt-title">${pr.sec.name}</div><div class="row-sub">买入 · ${pr.sec.code} · ${DAY[pr.day][1]}</div></div><div class="rec-figure"><span class="money">${NV.moneyIn(-t.total, cur, true)}</span></div></div>
      <div class="detail-group rec-fields">${row('数量', `${was(pr, 'qty', (q) => `${NV.fmtInt(q)} ${pr.unit}`)}${NV.fmtInt(pr.qty)} ${pr.unit}`)}${row('成交单价', p4(pr.price, cur))}${row('手续费', `${was(pr, 'fee', (f) => NV.moneyIn(f, cur))}${NV.moneyIn(pr.fee, cur)}`)}${row('成交金额', NV.moneyIn(t.gross, cur))}${row('单位成本', `${p4(t.unit, cur)}<small> 含手续费</small>`)}
        <div class="detail-row rec-account ${pr.inferred ? 'is-missing' : ''}"><span>结算账户${pr.inferred ? '<em class="tag warn">请选择</em>' : ''}</span></div>${opts.length ? `<div class="choice-chips rec-chips" role="radiogroup" aria-label="结算账户">${chips}</div>` : ''}</div>`;
  }
  const TITLE = { budget: '预算修改', account: '新建账户', trade: '买入', sell: '卖出', dividend: '分红' };
  function cardView(id) {
    const pr = props[id], miss = blockers(pr);
    if (pr.status === 'discarded') return `<article class="rec-card is-closed" data-ap-card="${id}"><header class="rec-card-head"><i class="state-dot"></i><b>已放弃</b><span>没有写入</span></header></article>`;
    if (pr.status === 'undone') return `<article class="rec-card is-closed" data-ap-card="${id}"><header class="rec-card-head"><i class="state-dot"></i><b>已撤销</b><span>${TITLE[pr.type]}已还原</span></header></article>`;
    if (pr.status === 'saved') {
      const view = pr.type === 'account' ? `data-account="${pr.savedId}"` : pr.type === 'trade' || pr.type === 'sell' || pr.type === 'dividend' ? `data-holding="${pr.savedId}"` : 'data-set="field" data-key="budget"';
      return `<article class="rec-card is-saved" data-ap-card="${id}"><header class="rec-card-head"><i class="state-dot gain"></i><b>已保存 · ${TITLE[pr.type]}</b><span>${NW.today.now}</span></header>${body(pr).replace(/data-ap="account"/g, 'disabled')}
        <div class="rec-actions two"><button class="ghost-button" ${view}>查看</button><button class="ghost-button" data-ap="undo" data-id="${id}">${icon('undo')}撤销</button></div></article>`;
    }
    return `<article class="rec-card" data-ap-card="${id}"><header class="rec-card-head"><i class="state-dot warn"></i><b>待确认 · ${TITLE[pr.type]}</b><span>确认后才会写入</span></header>${body(pr)}
      ${miss.length ? `<p class="rec-missing-note">${icon('info')}还需：${miss.join('、')}</p>` : ''}
      <div class="rec-actions"><button class="ghost-button quiet" data-ap="discard" data-id="${id}">放弃</button><button class="ghost-button" data-ap="revise" data-id="${id}">修改这条</button><button class="solid-button" data-ap="save" data-id="${id}" ${miss.length ? 'aria-disabled="true"' : ''}>确认并保存</button></div></article>`;
  }
  const rerender = (id) => document.querySelectorAll(`[data-ap-card="${id}"]`).forEach((el) => { el.outerHTML = cardView(id); });

  // ---------- Save and undo (atomic, through the shared write path) ----------
  function save(pr) {
    NDUI.write(() => {
      const acc = NW.accounts.find((a) => a.id === pr.account);
      if (pr.type === 'sell') {
        const n = sellNums(pr), x = ledgerOf(pr.held); pr.prev = { qty: n.h.qty, realized: x.realized };
        n.h.qty -= pr.qty; x.realized += n.realized; acc.minor += n.total; x.trades.unshift({ key: DAY[pr.day][0], type: '卖出', q: pr.qty, p: pr.price, fee: pr.fee }); pr.savedId = pr.held; return;
      }
      if (pr.type === 'dividend') { const x = ledgerOf(pr.held); x.dividends += pr.amount; acc.minor += pr.amount; x.trades.unshift({ key: DAY[pr.day][0], type: '分红', amount: pr.amount }); pr.savedId = pr.held; return; }
      if (pr.type === 'budget') NW.review.month.budget = pr.to;
      if (pr.type === 'account') {
        const [type, ic] = KIND[pr.kind], id = `acct-ai-${pr.id}`;
        NW.accounts.push({ id, name: pr.name, type: pr.kind === 'credit' ? `负债${pr.day ? ` · 每月${pr.day}日出账` : ''}` : type, icon: ic, minor: pr.opening, ...(pr.cur !== 'CNY' ? { currency: pr.cur } : {}) });
        pr.savedId = id;
      }
      if (pr.type === 'trade') {
        const t = totals(pr), acc = NW.accounts.find((a) => a.id === pr.account), id = `h-ai-${pr.id}`;
        const existing = NW.holdings.find((x) => x.code === pr.sec.code);
        if (existing) {  // a buy of a held security adds to it at a quantity-weighted cost
          pr.prev = { qty: existing.qty, cost: existing.cost };
          existing.cost = Math.round((existing.qty * existing.cost + pr.qty * t.unit) / (existing.qty + pr.qty)); existing.qty += pr.qty;
          (NDUI.HOLD[existing.id] || (NDUI.HOLD[existing.id] = { dividends: 0, realized: 0, spark: [existing.price, existing.price], trades: [] })).trades.unshift({ key: DAY[pr.day][0], type: '买入', q: pr.qty, p: pr.price, fee: pr.fee });
          acc.minor -= t.total; pr.savedId = existing.id; return;
        }
        NW.holdings.push({ id, name: pr.sec.name.replace(/ETF$/, ' ETF'), code: pr.sec.code, qty: pr.qty, price: pr.sec.close, cost: t.unit, priceDate: '12月5日收盘', icon: 'holding', unit: pr.unit, ...(pr.sec.currency !== 'CNY' ? { currency: pr.sec.currency } : {}) });
        NDUI.HOLD[id] = { dividends: 0, realized: 0, spark: [pr.sec.close, pr.sec.close], trades: [{ key: DAY[pr.day][0], type: '买入', q: pr.qty, p: pr.price, fee: pr.fee }] };
        acc.minor -= t.total; pr.savedId = id;
      }
    });
    pr.status = 'saved';
  }
  function undo(pr) {
    NDUI.write(() => {
      const acc = NW.accounts.find((a) => a.id === pr.account);
      if (pr.type === 'sell') { const h = NW.holdings.find((x) => x.id === pr.held), x = ledgerOf(pr.held); acc.minor -= sellNums({ ...pr, qty: pr.qty }).total; h.qty = pr.prev.qty; x.realized = pr.prev.realized; x.trades.shift(); return; }
      if (pr.type === 'dividend') { const x = ledgerOf(pr.held); x.dividends -= pr.amount; acc.minor -= pr.amount; x.trades.shift(); return; }
      if (pr.type === 'budget') NW.review.month.budget = pr.from;
      if (pr.type === 'account') NW.accounts.splice(NW.accounts.findIndex((a) => a.id === pr.savedId), 1);
      if (pr.type === 'trade' && pr.prev) { const x = NW.holdings.find((h) => h.id === pr.savedId); Object.assign(x, pr.prev); NDUI.HOLD[x.id]?.trades.shift(); NW.accounts.find((a) => a.id === pr.account).minor += totals(pr).total; return; }
      if (pr.type === 'trade') { NW.holdings.splice(NW.holdings.findIndex((h) => h.id === pr.savedId), 1); delete NDUI.HOLD[pr.savedId]; NW.accounts.find((a) => a.id === pr.account).minor += totals(pr).total; }
    });
    pr.status = 'undone';
  }

  function click(phone, b) {
    const d = b.dataset, h = host(), pr = props[d.id];
    switch (d.ap) {
      case 'account': pr.account = d.v; pr.inferred = false; rerender(pr.id); break;
      case 'discard': pr.status = 'discarded'; rerender(pr.id); break;
      case 'revise': { const ta = phone.querySelector('.composer textarea'); ta.placeholder = pr.type === 'trade' ? '说要改什么，例如「改成 2000 份」「手续费改成 3」' : '说要改什么，例如「账单日改成 20」'; ta.focus(); break; }
      case 'save': { const miss = blockers(pr); if (miss.length) { h.toast(phone, `还需：${miss.join('、')}`); break; } save(pr); rerender(pr.id); NSUI.refreshAll(phone); h.toast(phone, `已保存 · ${TITLE[pr.type]}`); break; }
      case 'undo': undo(pr); rerender(pr.id); NSUI.refreshAll(phone); h.toast(phone, `已撤销 · ${TITLE[pr.type]}`); break;
      default: break;
    }
  }
  return { interpret, cardView, click, props };
})();
