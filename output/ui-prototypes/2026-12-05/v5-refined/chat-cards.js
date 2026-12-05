// Conversation with record cards (prototype; replies are scripted, no model call).
// Rules from Product Scope: one composer (text + up to 4 photos, photo-only allowed); proposals are
// editable cards; 1–3 questions with options and free text; a purchase does not imply a meal; missing
// money stays missing; an inferred funding account needs explicit review; natural corrections target an
// unambiguous pending card; Confirm and save writes the batch atomically and leaves a receipt with View
// and guarded Undo; the model never changes a saved receipt; runs are stoppable; ask before sending.
const NCUI = (() => {
  'use strict';
  const host = () => window.__nv;
  const { money } = NV;
  const cards = {}; let seq = 0, clock = 0;
  const CATS = ['餐饮', '日用', '交通', '娱乐', '其他'];
  const acctName = (id) => NW.accounts.find((a) => a.id === id)?.name || '—';
  const nowTime = () => { const [h, m] = NW.today.now.split(':').map(Number), t = h * 60 + m + clock++; return `${String(Math.floor(t / 60)).padStart(2, '0')}:${String(t % 60).padStart(2, '0')}`; };
  const yuan = (t) => { const m = /(\d{1,7})(?:\.(\d{1,2}))?\s*(?:元|块)/.exec(t); return m ? +m[1] * 100 + +(m[2] || '0').padEnd(2, '0') : null; };
  const meal = (t) => (/早餐|早饭/.test(t) ? '早餐' : /晚餐|晚饭/.test(t) ? '晚餐' : /午餐|午饭|中午/.test(t) ? '午餐' : '加餐');

  // ---------- Scripted "model": text (+ photo) → reply, optional card ----------
  function interpret(text, photo, state) {
    // Proposals for accounts, trades and budgets, then questions about a review period, then records.
    const ap = typeof NAP !== 'undefined' && !photo && NAP.interpret(text, state); if (ap) return ap;
    const rq = typeof NRV !== 'undefined' && !photo && NRV.answer(text); if (rq) return rq;
    const revise = state.revise ? cards[state.revise] : null;
    const pendingMoney = Object.values(cards).filter((c) => c.status === 'pending' && c.records.some((r) => r.kind === 'money'));
    const fix = /(?:改成|改为|应该是)\s*(\d{1,7}(?:\.\d{1,2})?)/.exec(text);
    if (fix) {
      const target = revise || (pendingMoney.length === 1 ? pendingMoney[0] : null);
      const saved = Object.values(cards).filter((c) => c.status === 'saved').at(-1);
      if (target) {
        const r = target.records.find((x) => x.kind === 'money'), next = Math.round(+fix[1] * 100), before = r.amount;
        r.amount = next; r.was = before; state.revise = null; rerender(target.id);
        return { text: `已把「${r.title}」的金额从 ${before === null ? '待补充' : money(before)} 改为 ${money(next)}。确认后才会保存。` };
      }
      if (pendingMoney.length > 1) return { text: '有两张待确认的支出卡片，你想修改哪一张？可以点卡片上的「修改这条」。' };
      if (saved) return { text: '这张记录已经保存，我不会直接修改已保存的记录。可以打开记录编辑，或撤销后重新记录。', open: saved.savedIds.find((id) => id.startsWith('c-')) };
    }
    // A free-text answer or "modify this" note aimed at a specific pending card.
    if (revise && revise.status === 'pending' && yuan(text) !== null && !revise.records.some((r) => r.kind === 'money')) {
      const q = revise.questions.find((x) => x.answer === '（在下方输入）'); if (q) q.answer = text;
      revise.records.push({ kind: 'money', title: revise.records[0].title, amount: yuan(text), cat: '餐饮', account: 'alipay', inferred: true, source: '对话', time: revise.records[0].time });
      state.revise = null; rerender(revise.id);
      return { text: `已把 ${money(yuan(text))} 加到这张卡片。付款账户是我推测的，请确认。` };
    }
    if (/扩展/.test(text)) { const ext = NXUI.reply(text); return { text: ext.text, ext: true }; }
    if (photo && !text) {
      return { text: '照片里像是一份鸡肉藜麦碗，我按常见份量估算了热量。这顿饭有花钱吗？', card: newCard([{ kind: 'food', title: '午餐', name: '鸡肉藜麦碗', kcal: 620, macros: '42g / 65g / 21g', photo: true, source: '照片识别' }],
        [{ id: 'pay', text: '这顿饭有花钱吗？', options: [['有 · 招商银行', 'pay:cmb'], ['有 · 支付宝', 'pay:alipay'], ['没有', 'none']] }]) };
    }
    const w = /体重\D{0,4}(\d{2,3}(?:\.\d)?)/.exec(text);
    if (w) return { text: '记下了今天的体重。', card: newCard([{ kind: 'body', title: '记录体重', weight: w[1], source: '对话' }]) };
    const amount = yuan(text);
    if (amount !== null) {
      const explicit = /招行|招商/.test(text) ? 'cmb' : /支付宝/.test(text) ? 'alipay' : null, m = meal(text), food = /吃了|喝了/.exec(text);
      const records = [{ kind: 'money', title: `${m}${/吃|饭|餐/.test(text) ? '' : '支出'}`.replace('支出支出', '支出'), amount, cat: /午餐|早餐|晚餐|饭|吃/.test(text) ? '餐饮' : '其他', account: explicit || 'alipay', inferred: !explicit, source: '对话' }];
      if (food) {
        const name = (/吃了(?:一碗|一份)?([^，,。]+?)(?:，|,|。|花|$)/.exec(text) || [])[1] || m;
        records.unshift({ kind: 'food', title: m, name, kcal: /鸡肉藜麦/.test(name) ? 620 : null, macros: /鸡肉藜麦/.test(name) ? '42g / 65g / 21g' : '', source: '对话' });
        return { text: explicit ? '整理成了一顿饭和一笔支出，检查后保存。' : '整理成了一顿饭和一笔支出。付款账户是我推测的，请确认。', card: newCard(records) };
      }
      return { text: explicit ? '整理成了一笔支出。' : '整理成了一笔支出。付款账户是我推测的，请确认；只记支出不会自动记一顿饭。',
        card: newCard(records, explicit ? [] : [{ id: 'meal', text: `要同时记一顿${m}吗？`, options: [[`记一顿${m}`, `meal:${m}`], ['只记支出', 'none']] }]) };
    }
    return { text: '我可以帮你记录饮食、支出和体重，也可以回答关于你记录的问题。写下想记录的事，或拍一张照片。' };
  }
  function newCard(records, questions = []) {
    const id = `card-${++seq}`; cards[id] = { id, status: 'pending', records: records.map((r) => ({ time: nowTime(), ...r })), questions, savedIds: [] };
    return id;
  }

  // ---------- Card model helpers ----------
  const missing = (c) => c.records.flatMap((r) => r.kind === 'money' ? [r.amount === null && '补充金额', r.inferred && '确认付款账户'].filter(Boolean)
    : r.kind === 'food' ? [r.kcal === null && '补充热量'].filter(Boolean) : []).concat(c.questions.filter((q) => !q.answer).length ? ['回答问题'] : []);
  function answer(c, q, effect, label) {
    q.answer = label;
    if (effect.startsWith('pay:')) c.records.push({ kind: 'money', title: `${c.records[0].title}`, amount: null, cat: '餐饮', account: effect.slice(4), inferred: false, source: '对话', time: c.records[0].time });
    if (effect.startsWith('meal:')) c.records.unshift({ kind: 'food', title: effect.slice(5), name: effect.slice(5), kcal: null, macros: '', source: '对话', time: c.records[0].time });
  }
  function save(phone, c) {
    if (missing(c).length) return;
    const day = NW.days[0];
    NDUI.write(() => c.records.forEach((r, i) => {
      const id = `c-${c.id}-${i}`; c.savedIds.push(id);
      if (r.kind === 'money') { const a = NW.accounts.find((x) => x.id === r.account); day.records.push({ id, kind: 'money', title: r.title, time: r.time, note: `${a.name} · ${r.cat}`, minor: -r.amount, icon: 'wallet', source: r.source === '对话' ? '对话记录' : r.source }); a.minor -= r.amount; }
      if (r.kind === 'food') day.records.push({ id, kind: 'food', title: r.title, time: r.time, note: r.name, kcal: r.kcal, macros: r.macros || undefined, photo: r.photo, icon: 'meal', source: r.source === '对话' ? '对话记录' : r.source });
      if (r.kind === 'body') day.records.push({ id, kind: 'body', title: r.title, time: r.time, note: '对话记录', value: `${r.weight} kg`, icon: 'weight' });
    }));
    c.status = 'saved'; c.savedAt = NW.today.now;
  }
  function undo(c) {
    const day = NW.days[0];
    NDUI.write(() => c.savedIds.forEach((id) => { const i = day.records.findIndex((r) => r.id === id); if (i < 0) return; const r = day.records[i];
      if (r.kind === 'money') { const a = NW.accounts.find((x) => x.name === r.note.split(' · ')[0]); if (a) a.minor -= r.minor; } day.records.splice(i, 1); }));
    c.status = 'undone';
  }

  // ---------- Card view ----------
  const kv = (c, i, field, k, v, opts = {}) => `<button class="detail-row dt-fact rec-field ${opts.warn ? 'is-missing' : ''}" data-chat="edit" data-card="${c.id}" data-rec="${i}" data-field="${field}"><span>${k}</span><span>${v}${icon('pencil', 'rec-pencil')}</span></button>`;
  function recordView(c, r, i, pending) {
    const T = NDUI.T;
    if (!pending) return C.row({ ic: r.kind === 'money' ? 'wallet' : r.kind === 'food' ? 'meal' : 'weight', title: r.kind === 'food' ? `${r.title} · ${r.name}` : r.title, sub: r.kind === 'money' ? `${acctName(r.account)} · ${r.cat}` : r.time, value: r.kind === 'money' ? money(-r.amount, true) : r.kind === 'food' ? `${r.kcal} kcal` : `${r.weight} kg`, valueClass: 'row-value' });
    if (r.kind === 'money') {
      const fig = r.amount === null ? '<span class="warn rec-missing">金额待补充</span>' : `${r.was !== undefined ? `<s class="rec-was">${r.was === null ? '待补充' : money(-r.was, true)}</s>` : ''}<span class="money">${money(-r.amount, true)}</span>`;
      const accounts = NW.accounts.filter((a) => !a.archived && a.minor >= 0 && !/USD|HKD/.test(a.type)).map((a) => `<button role="radio" aria-checked="${a.id === r.account && !r.inferred}" class="${a.id === r.account ? (r.inferred ? 'suggested' : 'selected') : ''}" data-chat="account" data-card="${c.id}" data-rec="${i}" data-v="${a.id}">${a.name}${a.id === r.account && r.inferred ? ' · 推测' : ''}</button>`).join('');
      return `<section class="rec-item"><div class="dt-id">${C.disc('wallet')}<div><div class="dt-title">${r.title}</div><div class="row-sub">${r.time} · ${r.source}</div></div><div class="rec-figure">${fig}</div></div>
        <div class="detail-group rec-fields">${kv(c, i, 'amount', '金额', r.amount === null ? '缺少' : money(r.amount), { warn: r.amount === null })}${kv(c, i, 'cat', '分类', r.cat)}
        <div class="detail-row rec-account ${r.inferred ? 'is-missing' : ''}"><span>付款账户${r.inferred ? '<em class="tag warn">推测 · 请确认</em>' : ''}</span></div><div class="choice-chips rec-chips" role="radiogroup" aria-label="付款账户">${accounts}</div></div></section>`;
    }
    if (r.kind === 'food') return `<section class="rec-item">${r.photo ? '<div class="food-photo rec-photo" role="img" aria-label="你发送的餐食照片"></div>' : ''}<div class="dt-id">${C.disc('meal')}<div><div class="dt-title">${r.title} · ${r.name}</div><div class="row-sub">${r.time} · ${r.source}</div></div><div class="rec-figure">${r.kcal === null ? '<span class="warn rec-missing">热量待补充</span>' : `<span class="number">${r.kcal}</span><small>kcal</small>`}</div></div>
        <div class="detail-group rec-fields">${kv(c, i, 'kcal', '热量', r.kcal === null ? '缺少' : `${r.kcal} kcal`, { warn: r.kcal === null })}${r.macros ? `<div class="detail-row dt-fact"><span>蛋白质 / 碳水 / 脂肪</span><span>${C.chunks(r.macros)}</span></div>` : ''}</div></section>`;
    return `<section class="rec-item"><div class="dt-id">${C.disc('weight')}<div><div class="dt-title">${r.title}</div><div class="row-sub">${r.time} · ${r.source}</div></div><div class="rec-figure"><span class="number">${r.weight}</span><small>kg</small></div></div>
      <div class="detail-group rec-fields">${kv(c, i, 'weight', '体重', `${r.weight} kg`)}</div></section>`;
  }
  function cardView(id) {
    const c = cards[id], n = c.records.length, miss = missing(c);
    if (c.status === 'discarded') return `<article class="rec-card is-closed" data-card="${id}"><header class="rec-card-head"><i class="state-dot"></i><b>已放弃</b><span>草稿已删除，对话保留</span></header></article>`;
    if (c.status === 'undone') return `<article class="rec-card is-closed" data-card="${id}"><header class="rec-card-head"><i class="state-dot"></i><b>已撤销</b><span>${n} 条记录已删除</span></header></article>`;
    if (c.status === 'saved') return `<article class="rec-card is-saved" data-card="${id}"><header class="rec-card-head"><i class="state-dot gain"></i><b>已保存 · ${n} 条记录</b><span>${c.savedAt}</span></header>
      ${C.list(c.records.map((r, i) => recordView(c, r, i, false)))}<div class="rec-actions two"><button class="ghost-button" data-chat="view" data-card="${id}">查看</button><button class="ghost-button" data-chat="undo" data-card="${id}">${icon('undo')}撤销</button></div></article>`;
    const qs = c.questions.map((q) => q.answer ? `<p class="rec-answered">${icon('check')}${q.text} <b>${q.answer}</b></p>`
      : `<div class="rec-question"><p>${q.text}</p><div class="choice-chips">${q.options.map(([label, eff]) => `<button data-chat="answer" data-card="${id}" data-q="${q.id}" data-eff="${eff}">${label}</button>`).join('')}<button data-chat="answer-free" data-card="${id}" data-q="${q.id}">其他…</button></div></div>`).join('');
    return `<article class="rec-card" data-card="${id}"><header class="rec-card-head"><i class="state-dot warn"></i><b>待确认 · ${n} 条记录</b><span>确认后才会写入</span></header>
      ${c.records.map((r, i) => recordView(c, r, i, true)).join('')}${qs}
      ${miss.length ? `<p class="rec-missing-note">${icon('info')}还需：${miss.join('、')}</p>` : ''}
      <div class="rec-actions"><button class="ghost-button quiet" data-chat="discard" data-card="${id}">放弃</button><button class="ghost-button" data-chat="revise" data-card="${id}">修改这条</button><button class="solid-button" data-chat="save" data-card="${id}" ${miss.length ? 'aria-disabled="true"' : ''}>确认并保存</button></div></article>`;
  }
  const rerender = (id) => document.querySelectorAll(`.rec-card[data-card="${id}"]`).forEach((el) => { el.outerHTML = cardView(id); });

  // ---------- Conversation screen ----------
  // Three suggestions for where the conversation was opened: recording, adding, or asking.
  const CONTEXT = {
    record: ['从一句话开始。', '记下饮食、支出和体重，也可以拍一张照片。', [['记一顿饭', '午餐吃了鸡肉藜麦饭，花了48元，招行付的'], ['记一笔支出', '午餐花了48元'], ['记体重', '今天早上体重68.2']]],
    add: ['想添加什么？', '账户、买入或预算，直接说就好。', [['加一个账户', '加一个交通银行信用卡，账单日 18 号，额度 3 万'], ['记一笔买入', '昨天买了 1000 份中证500ETF，5.912，招行付的，手续费 5 块'], ['改预算', '每月预算改成 7000']]],
    ask: ['问问你的记录。', '关于支出、身体和事件；数字都来自你的记录。', [['钱都花在哪了？', '钱都花在哪了？'], ['睡眠和头疼有关吗？', '睡眠和头疼有关吗？'], ['和上上周比呢？', '和上上周比呢？']]]
  };
  function emptyView(state) {
    const [title, text, chips] = CONTEXT[state.page === 'assets' ? 'add' : state.page === 'review' ? 'ask' : 'record'];
    return `<div class="chat-empty"><h3>${title}</h3><p>${text}</p><div class="chat-suggestions">${chips.map(([l, d]) => `<button data-draft="${d}">${l}</button>`).join('')}</div></div>`;
  }
  function open(phone) {
    const h = host(), state = h.stateFor(phone); phone.classList.add('chatting'); phone.querySelector('.chat-screen')?.remove();
    const el = document.createElement('section'); el.className = 'chat-screen'; el.setAttribute('aria-label', '对话');
    el.innerHTML = `<header class="chat-header"><button class="icon-button" data-action="back-chat" aria-label="返回">${icon('back')}</button><span>对话</span><div class="header-actions"><button class="icon-button" data-action="history" aria-label="会话记录">${icon('records')}</button><button class="text-button" data-action="new-chat">新对话</button></div></header>
      <div class="chat-messages" hidden></div>
      ${emptyView(state)}
      <form class="composer"><div class="composer-attach" hidden><span class="food-photo composer-thumb" role="img" aria-label="已添加的照片"></span><button type="button" class="icon-button" data-chat="unattach" aria-label="移除照片">${icon('close')}</button></div><div class="composer-revise" hidden></div>
        <textarea rows="1" aria-label="对话内容" placeholder="写下想记录或想问的事…"></textarea><div class="composer-actions"><button type="button" data-action="attach" aria-label="添加图片">${icon('camera')}</button><button type="submit" class="send" aria-label="发送" disabled>${icon('up')}</button></div></form>
      <p class="chat-footnote">交互演示 · 回复为脚本，不发送到模型</p>`;
    phone.append(el);
    const messages = el.querySelector('.chat-messages');
    if (state.chat.length) { messages.hidden = false; el.querySelector('.chat-empty').hidden = true; state.chat.forEach((m) => addMessage(el, m)); messages.scrollTop = messages.scrollHeight; }
    const ta = el.querySelector('textarea'); ta.value = state.draft || '';
    const grow = () => { ta.style.height = 'auto'; ta.style.height = `${Math.min(ta.scrollHeight, 132)}px`; };  // grows to ~5 lines, then scrolls
    ta.addEventListener('input', () => { state.draft = ta.value; grow(); syncComposer(phone); }); requestAnimationFrame(grow);
    el.querySelector('form').addEventListener('submit', (e) => { e.preventDefault(); submit(phone); });
    syncComposer(phone);
  }
  function addMessage(el, m) {
    const messages = el.querySelector('.chat-messages');
    const div = document.createElement('div'); div.className = `chat-message ${m.role}`;
    if (m.photo) div.innerHTML = '<span class="food-photo chat-photo" role="img" aria-label="你发送的照片"></span>';
    if (m.text) div.insertAdjacentText('beforeend', m.text);
    if (m.rich) div.innerHTML += m.rich;  // built by NRV: text with ledger-bound fact buttons
    if (m.text || m.photo || m.rich) messages.append(div);
    if (m.open) { const b = document.createElement('div'); b.className = 'chat-message assistant'; b.innerHTML = `<button class="ghost-button compact" data-record="${m.open}">打开记录</button>`; messages.append(b); }
    if (m.error) { const e = document.createElement('div'); e.className = 'chat-message assistant chat-error'; e.innerHTML = `${C.notice('info', `<b>${m.error.title}</b> ${m.error.text}<span class="err-code">代码 ${m.error.code}</span>`, 'warn')}<div class="chat-error-actions">${m.error.actions.map(([a, l], i) => `<button class="${i === 0 ? 'tonal-button' : 'ghost-button'}" data-chat="err-${a}">${l}</button>`).join('')}</div>`; messages.append(e); }
    if (m.ext) { const c = document.createElement('div'); c.className = 'chat-message assistant ext-card-message'; c.innerHTML = NXUI.proposalCard(); messages.append(c); }
    if (m.proposal) { const c = document.createElement('div'); c.className = 'chat-message assistant rec-card-message'; c.innerHTML = NAP.cardView(m.proposal); messages.append(c); }
    if (m.card) { const c = document.createElement('div'); c.className = 'chat-message assistant rec-card-message'; c.innerHTML = cardView(m.card); messages.append(c); }
  }
  function syncComposer(phone) {
    const state = host().stateFor(phone), el = phone.querySelector('.chat-screen'); if (!el) return;
    el.querySelector('.composer-attach').hidden = !state.photo;
    const rev = el.querySelector('.composer-revise'), target = state.revise && cards[state.revise];
    rev.hidden = !target; if (target) rev.innerHTML = `${icon('pencil')}<span>正在修改：${target.records.map((r) => r.title).join('、')}</span><button type="button" class="icon-button" data-chat="unrevise" aria-label="取消修改">${icon('close')}</button>`;
    const send = el.querySelector('.send');
    if (state.running) { send.disabled = false; send.innerHTML = '<i class="stop-square"></i>'; send.setAttribute('aria-label', '停止'); }
    else { send.innerHTML = icon('up'); send.setAttribute('aria-label', '发送'); send.disabled = !((state.draft || '').trim() || state.photo); }
  }
  function submit(phone) {
    const h = host(), state = h.stateFor(phone);
    if (state.running) { stop(phone); return; }
    const text = (state.draft || '').trim(), photo = !!state.photo; if (!text && !photo) return;
    if (NSUI.state.askBeforeSend && !state.consented) {
      h.sheet(phone, `发送给 ${NSUI.state.model.provider}？`, `${C.notice('shield', '只有确认后才会发送；草稿保留在本机。')}${C.kvList([['文字', text ? `“${text.slice(0, 18)}${text.length > 18 ? '…' : ''}”` : '无'], ['照片', photo ? '1 张' : '无'], ['本地上下文', '账户名称（用于匹配付款账户）'], ['模型', `${NSUI.state.model.provider} · ${NSUI.state.model.model}`]])}
        <div class="c-switch-row">${C.row({ title: '本次对话内不再询问', trailing: C.sw(false, 'data-chat="consent-session"', '本次对话内不再询问') })}</div>
        <div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button" data-chat="consent-send">发送</button></div>`);
      return;
    }
    run(phone, text, photo);
  }
  function run(phone, text, photo, retry = false) {
    const state = host().stateFor(phone), el = phone.querySelector('.chat-screen');
    state.lastTurn = { text, photo };
    // Retry repeats the latest submitted turn explicitly; it never adds a second user message.
    if (!retry) { const user = { role: 'user', text, photo }; state.chat.push(user); el.querySelector('.chat-empty').hidden = true; el.querySelector('.chat-messages').hidden = false; addMessage(el, user); }
    state.draft = ''; state.photo = false; el.querySelector('textarea').value = ''; state.running = true;
    const typing = document.createElement('div'); typing.className = 'chat-message assistant typing'; typing.innerHTML = '<i></i><i></i><i></i><span>正在整理…</span>';
    el.querySelector('.chat-messages').append(typing); el.querySelector('.chat-messages').scrollTop = 1e6; syncComposer(phone);
    state.timer = setTimeout(() => {
      typing.remove(); state.running = false;
      const fail = typeof NST !== 'undefined' && NST.chatFailure();
      const m = fail ? { role: 'assistant', error: fail } : { role: 'assistant', ...interpret(text, photo, state) };
      state.chat.push(m); addMessage(el, m); syncComposer(phone);
      el.querySelector('.chat-messages').scrollTop = 1e6;
    }, 700);
  }
  function stop(phone) {
    const state = host().stateFor(phone), el = phone.querySelector('.chat-screen');
    clearTimeout(state.timer); state.running = false; el.querySelector('.typing')?.remove();
    const m = { role: 'assistant', text: '已停止。没有写入任何记录。' }; state.chat.push(m); addMessage(el, m); syncComposer(phone);
  }

  // ---------- Field edit (changes the draft only) ----------
  function editField(phone, c, i, field) {
    const r = c.records[i];
    if (field === 'cat') return host().sheet(phone, '分类', `<div class="choice-chips">${CATS.map((x) => `<button class="${x === r.cat ? 'selected' : ''}" data-chat="set-cat" data-card="${c.id}" data-rec="${i}" data-v="${x}">${x}</button>`).join('')}</div>${C.note('只修改这张草稿，确认并保存后才写入。')}`);
    const cfg = { amount: ['金额', r.amount === null ? '' : (r.amount / 100).toFixed(2), 'CNY'], kcal: ['热量', r.kcal ?? '', 'kcal'], weight: ['体重', r.weight, 'kg'] }[field];
    host().sheet(phone, cfg[0], `${NDUI.field('chatfield', cfg[0], cfg[1], cfg[2])}${C.note('只修改这张草稿，确认并保存后才写入。')}<div class="sheet-actions single"><button class="tonal-button" data-chat="field-done" data-card="${c.id}" data-rec="${i}" data-field="${field}">完成</button></div>`);
    phone.querySelector('[data-dtf="chatfield"]').focus();
  }
  function fieldDone(phone, c, i, field) {
    const r = c.records[i], v = phone.querySelector('[data-dtf="chatfield"]').value.trim();
    const parsed = field === 'amount' ? NDUI.parseMoney(v) : field === 'kcal' ? (/^\d{1,4}$/.test(v) && +v <= 5000 ? +v : null) : (/^\d{2,3}(\.\d)?$/.test(v) && +v >= 20 && +v <= 400 ? v : null);
    if (!NDUI.fieldErr(phone, 'chatfield', parsed === null || parsed === 0 ? { amount: '请输入大于 0 的金额，最多两位小数。', kcal: '请输入 0–5000 的整数。', weight: '请输入 20–400 kg，最多一位小数。' }[field] : '')) return;
    if (field === 'amount') { r.was = undefined; r.amount = parsed; } else r[field] = parsed;
    host().closeSheet(phone.querySelector('.sheet-backdrop'), () => rerender(c.id));
  }

  // ---------- Router ----------
  function click(phone, b) {
    const d = b.dataset, h = host(), state = h.stateFor(phone), c = d.card ? cards[d.card] : null;
    switch (d.chat) {
      case 'err-retry': if (state.lastTurn) run(phone, state.lastTurn.text, state.lastTurn.photo, true); break;
      case 'err-model': { const ph = phone; ph.querySelector('[data-action="back-chat"]')?.click(); setTimeout(() => NSec.openModel(ph), 200); break; }
      case 'consent-session': { const on = b.getAttribute('aria-checked') !== 'true'; b.setAttribute('aria-checked', String(on)); state.consentSession = on; break; }
      case 'consent-send': { const text = (state.draft || '').trim(), photo = !!state.photo; if (state.consentSession) state.consented = true; h.closeSheet(phone.querySelector('.sheet-backdrop'), () => run(phone, text, photo)); break; }
      case 'attach-photo': state.photo = true; h.closeSheet(phone.querySelector('.sheet-backdrop'), () => syncComposer(phone)); break;
      case 'unattach': state.photo = false; syncComposer(phone); break;
      case 'unrevise': state.revise = null; syncComposer(phone); break;
      case 'answer': { const q = c.questions.find((x) => x.id === d.q); answer(c, q, d.eff, b.textContent); rerender(c.id); break; }
      case 'answer-free': { const q = c.questions.find((x) => x.id === d.q); q.answer = '（在下方输入）'; state.revise = c.id; const ta = phone.querySelector('.composer textarea'); ta.focus(); rerender(c.id); syncComposer(phone); break; }
      case 'account': { const r = c.records[+d.rec]; r.account = d.v; r.inferred = false; rerender(c.id); break; }
      case 'edit': editField(phone, c, +d.rec, d.field); break;
      case 'set-cat': c.records[+d.rec].cat = d.v; h.closeSheet(phone.querySelector('.sheet-backdrop'), () => rerender(c.id)); break;
      case 'field-done': fieldDone(phone, c, +d.rec, d.field); break;
      case 'revise': { state.revise = c.id; const ta = phone.querySelector('.composer textarea'); ta.focus(); syncComposer(phone); break; }
      case 'discard': c.status = 'discarded'; rerender(c.id); break;
      case 'save': {
        const miss = missing(c); if (miss.length) { h.toast(phone, `还需：${miss.join('、')}`); break; }
        save(phone, c); rerender(c.id); NSUI.refreshAll(phone);  // also rebuilds open detail pages h.toast(phone, `已保存 · ${c.records.length} 条记录`); break;
      }
      case 'undo': undo(c); rerender(c.id); NSUI.refreshAll(phone); h.toast(phone, '已撤销 · 记录已删除'); break;
      case 'view': NDRec.open(phone, c.savedIds[c.records.findIndex((r) => r.kind === 'money') >= 0 ? c.records.findIndex((r) => r.kind === 'money') : 0]); break;
      default: break;
    }
  }
  // Opens the conversation with a question already submitted (Review highlights and the ask bar).
  function ask(phone, text) { open(phone); const state = host().stateFor(phone); state.draft = text; phone.querySelector('.chat-screen textarea').value = text; submit(phone); }
  return { open, click, cards, ask };
})();
