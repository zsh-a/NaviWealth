// V5 interaction wiring: navigation, sheets, drafts, chart inspection, conversation.
(() => {
  'use strict';
  const { titles, captions, shared, money, moneyMarkup, price4, pct, tone, fmtInt, detailRow } = NV;
  const phoneStates = new Map();
  const ui = { mode: 'overview', focusPage: 'today' };
  const stateFor = (phone) => phoneStates.get(phone.id);

  // Appearance: system (default) / light / dark. Applies immediately, follows the device while on system.
  const media = matchMedia('(prefers-color-scheme: light)');
  const theme = { choice: 'system' };
  try { theme.choice = new URLSearchParams(location.search).get('theme') || localStorage.getItem('nv-theme') || 'system'; } catch { /* storage unavailable */ }
  if (!['system', 'light', 'dark'].includes(theme.choice)) theme.choice = 'system';
  function syncTheme(animate = false) {
    const root = document.documentElement, mode = theme.choice === 'system' ? (media.matches ? 'light' : 'dark') : theme.choice;
    if (animate) { root.classList.add('theme-switching'); setTimeout(() => root.classList.remove('theme-switching'), 420); }
    root.dataset.theme = theme.choice; root.dataset.mode = mode;
    document.querySelectorAll('[data-theme-choice]').forEach((b) => { const on = b.dataset.themeChoice === theme.choice; b.classList.toggle('selected', on); b.setAttribute('aria-pressed', String(on)); });
  }
  function setTheme(choice) {
    theme.choice = choice; syncTheme(true);
    try { localStorage.setItem('nv-theme', choice); } catch { /* storage unavailable */ }
    const url = new URL(location.href); url.searchParams.set('theme', choice); history.replaceState(null, '', url);
  }
  media.addEventListener('change', () => { if (theme.choice === 'system') syncTheme(true); });
  syncTheme();

  function dock(page, lensFrom) {
    const ids = Object.keys(titles), to = ids.indexOf(page), from = lensFrom ?? to;
    return `<nav class="dock" aria-label="主导航"><div class="dock-bar"><span class="nav-lens" aria-hidden="true" style="--idx:${from}"></span>${ids.map((id) => `<button class="nav-item ${id === page ? 'active' : ''}" data-page="${id}" aria-current="${id === page ? 'page' : 'false'}">${icon(id)}<span>${titles[id]}</span></button>`).join('')}</div><button class="conversation-button" data-action="chat" aria-label="对话">${icon('chat')}</button></nav>`;
  }
  // The tab bar compacts while reading downward and expands on any upward scroll.
  function bindDockScroll(phone) {
    const screen = phone.querySelector('.screen'); let last = screen.scrollTop;
    phone.classList.remove('dock-compact');
    const depth = () => { phone.style.setProperty('--sy', screen.scrollTop); phone.style.setProperty('--p', Math.min(screen.scrollTop / 260, 1).toFixed(3)); };
    depth();
    screen.onscroll = () => {
      depth();
      const top = screen.scrollTop, delta = top - last;
      if (top < 40 || delta < -4) phone.classList.remove('dock-compact');
      else if (delta > 4 && top > 80) phone.classList.add('dock-compact');
      last = top;
    };
  }
  function render(phone, page, keepScroll = false, keepOverlay = false) {
    const state = stateFor(phone), screen = phone.querySelector('.screen'), top = screen.scrollTop;
    state.page = page;
    if (!keepOverlay) { phone.querySelectorAll('.chat-screen,.sheet-backdrop,.sub-page').forEach((el) => el.remove()); phone.classList.remove('chatting', 'paged'); }
    phone.dataset.page = page;
    screen.innerHTML = page === 'today' ? NV.todayPage() : page === 'records' ? NV.recordsPage(state) : page === 'assets' ? NV.assetsPage(state, phone.id) : NV.reviewPage(state);
    screen.scrollTop = keepScroll ? top : 0;
    const prevLens = phone.querySelector('.nav-lens'), lensFrom = prevLens ? Number(prevLens.style.getPropertyValue('--idx')) : undefined;
    phone.querySelector('.dock')?.remove(); phone.insertAdjacentHTML('beforeend', dock(page, lensFrom));
    const lens = phone.querySelector('.nav-lens'), to = Object.keys(titles).indexOf(page);
    if (lensFrom !== undefined && lensFrom !== to) { lens.getBoundingClientRect(); requestAnimationFrame(() => lens.style.setProperty('--idx', to)); }
    else lens.style.setProperty('--idx', to);
    bindDockScroll(phone);
    phone.closest('.phone-column').querySelector('.phone-caption').innerHTML = `<span>${titles[page]}</span><span>${captions[page]}</span>`;
    const note = phone.querySelector('[data-note]'); if (note) note.value = state.notes[state.period] || '';
    bindTrend(phone);
    if (ui.mode === 'focus' && phone.id === 'phone-today') {
      ui.focusPage = page;
      document.querySelectorAll('[data-focus-page]').forEach((b) => { b.classList.toggle('selected', b.dataset.focusPage === page); b.setAttribute('aria-current', b.dataset.focusPage === page ? 'page' : 'false'); });
    }
  }
  const renderAll = () => document.querySelectorAll('.phone').forEach((p) => { if (p.closest('.phone-column').offsetParent !== null) render(p, stateFor(p).page, true); });
  // Re-render page content under any open sheet or conversation (used by extension actions).
  const refresh = () => document.querySelectorAll('.phone').forEach((p) => { if (p.closest('.phone-column').offsetParent !== null) render(p, stateFor(p).page, true, true); });
  function updateSheet(phone, html) {
    const s = phone.querySelector('.sheet-backdrop:not(.closing) .detail-sheet'); if (!s) return;
    [...s.children].slice(2).forEach((c) => c.remove()); s.insertAdjacentHTML('beforeend', html); groupRows(s);
  }

  function inspectTrend(phone, index) {
    const state = stateFor(phone), range = NV.rangeOf(state), v = range.values;
    index = Math.max(0, Math.min(v.length - 1, index)); state.inspection = index;
    const svg = phone.querySelector('.trend-svg'); if (!svg) return;
    const [x, y] = NV.trendPoint(v, index), date = NV.pointDate(range, index);
    const c = svg.querySelector('.inspection-point'), g = svg.querySelector('.inspection-guide');
    c.setAttribute('cx', x); c.setAttribute('cy', y); g.setAttribute('x1', x); g.setAttribute('x2', x);
    svg.setAttribute('aria-valuenow', index); svg.setAttribute('aria-valuetext', `${date} ${money(v[index])}`);
    phone.querySelector('.trend-readout').textContent = `${date} · ${money(v[index])}`;
  }
  function bindTrend(phone) {
    const svg = phone.querySelector('.trend-svg'); if (!svg) return;
    const at = (e) => { const r = svg.getBoundingClientRect(); inspectTrend(phone, Math.round((e.clientX - r.left) / r.width * (NV.rangeOf(stateFor(phone)).values.length - 1))); };
    svg.addEventListener('pointerdown', at);
    svg.addEventListener('pointermove', (e) => { if (e.buttons) at(e); });
    svg.addEventListener('keydown', (e) => { if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') { e.preventDefault(); inspectTrend(phone, stateFor(phone).inspection + (e.key === 'ArrowRight' ? 1 : -1)); } });
  }

  function setMode(mode, page) {
    ui.mode = mode; document.body.classList.toggle('focus-mode', mode === 'focus'); document.querySelector('.page-picker').hidden = mode !== 'focus';
    document.querySelectorAll('[data-mode]').forEach((b) => { b.classList.toggle('selected', b.dataset.mode === mode); b.setAttribute('aria-pressed', String(b.dataset.mode === mode)); });
    if (mode === 'overview') Object.keys(titles).forEach((id) => render(document.getElementById('phone-' + id), id));
    else render(document.getElementById('phone-today'), page || ui.focusPage);
    const url = new URL(location.href); url.searchParams.set('mode', mode);
    if (mode === 'focus') url.searchParams.set('page', page || ui.focusPage); else url.searchParams.delete('page');
    history.replaceState(null, '', url);
  }

  function closeSheet(sheet, then) {
    if (!sheet || sheet.classList.contains('closing')) return;
    const restore = sheet._restoreFocus; sheet.classList.add('closing');
    setTimeout(() => { sheet.remove(); if (restore?.isConnected) restore.focus(); if (typeof then === 'function') then(); }, 220);
  }
  // Wrap consecutive field rows in one inset card, so sheets read as grouped forms.
  function groupRows(root) {
    let group = null;
    [...root.children].forEach((el) => {
      if (!el.matches('.detail-row, .sheet-draft')) { group = null; return; }
      if (!group) { group = document.createElement('div'); group.className = 'detail-group'; el.before(group); }
      group.append(el);
    });
  }
  function sheet(phone, title, body) {
    phone.querySelector('.sheet-backdrop')?.remove();
    const el = document.createElement('div'); el.className = 'sheet-backdrop'; el.setAttribute('role', 'dialog'); el.setAttribute('aria-modal', 'true'); el.setAttribute('aria-label', title); el._restoreFocus = document.activeElement;
    el.innerHTML = `<div class="detail-sheet"><div class="sheet-handle"></div><div class="detail-title"><h3>${title}</h3><button class="icon-button" data-action="close-sheet" aria-label="关闭">${icon('close')}</button></div>${body}</div>`;
    el.addEventListener('click', (e) => { if (e.target === el) closeSheet(el); });
    el.addEventListener('keydown', (e) => { if (e.key !== 'Tab') return; const f = [...el.querySelectorAll('button,input,textarea,[tabindex="0"]')], first = f[0], last = f.at(-1); if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); } else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); } });
    groupRows(el.querySelector('.detail-sheet')); dragToDismiss(el);
    phone.append(el); el.querySelector('button')?.focus();
  }
  // Swipe down on the handle or title bar: follows the finger, closes past 100px or on a flick, else springs back.
  function dragToDismiss(el) {
    // Flick speed uses only the last ~100ms of movement, like native gesture velocity.
    const sh = el.querySelector('.detail-sheet'); let y0 = null, dy = 0, trail = [];
    sh.addEventListener('pointerdown', (e) => { if (!e.target.closest('.sheet-handle, .detail-title') || e.target.closest('button')) return; y0 = e.clientY; dy = 0; trail = [[performance.now(), 0]]; try { sh.setPointerCapture(e.pointerId); } catch { /* synthetic or released pointer */ } sh.style.transition = 'none'; });
    sh.addEventListener('pointermove', (e) => {
      if (y0 === null) return; dy = e.clientY - y0; const now = performance.now(); trail.push([now, dy]); trail = trail.filter(([t]) => now - t <= 100);
      sh.style.transform = `translateY(${dy < 0 ? Math.max(dy * 0.2, -12) : dy}px)`;
    });
    const end = () => {
      if (y0 === null) return; const [t1, d1] = trail[0] || [0, 0], v = (dy - d1) / Math.max(performance.now() - t1, 1); y0 = null;
      if (dy > 100 || (v > 0.6 && dy > 24)) closeSheet(el);
      else { sh.style.transition = 'transform .32s cubic-bezier(.2, .9, .3, 1.15)'; sh.style.transform = ''; }
    };
    sh.addEventListener('pointerup', end); sh.addEventListener('pointercancel', end);
  }
  function toast(phone, text) {
    phone.querySelector('.toast')?.remove();
    const t = document.createElement('div'); t.className = 'toast'; t.setAttribute('role', 'status'); t.innerHTML = `${icon('check')}<span>${text}</span>`;
    phone.append(t); setTimeout(() => { t.classList.add('leaving'); setTimeout(() => t.remove(), 240); }, 2400);
  }

  function recordDetail(phone, id) {
    const r = NV.allRecords().find((x) => x.id === id); if (!r) return;
    if (r.kind === 'event') NXUI.eventDetail(phone, r); else NDRec.open(phone, id);
  }
  function draftReview(phone, id) {
    const d = NW.drafts.find((x) => x.id === id); if (!d) return;
    const figure = d.kind === 'money' ? `<span class="money">${money(d.minor, true)}</span>` : `<span class="number">${d.kcal}</span><small>kcal</small>`;
    const facts = d.kind === 'money'
      ? [['商户', d.title], ['付款账户', `${d.note.split(' · ')[0]} <em class="tag warn">待确认</em>`], ['分类', d.note.split(' · ')[1]], ['时间', `今天 ${d.time}`], ['来源', d.source]]
      : [['内容', d.note], ['蛋白质 / 碳水 / 脂肪', C.chunks(d.macros)], ['时间', `今天 ${d.time}`], ['来源', d.source]];
    sheet(phone, '待确认', `${NDUI.T.hero({ ic: d.icon, title: d.title, sub: `${d.source} · 今天 ${d.time}`, figure, line: `<em class="tag warn">待确认</em> ${d.check}` })}${C.kvList(facts)}<div class="sheet-actions"><button class="ghost-button quiet" data-draft-dismiss="${d.id}">放弃</button><button class="solid-button" data-draft-confirm="${d.id}">确认并保存</button></div>`);
  }
  function draftsList(phone) {
    const p = NV.pendingDrafts(); if (!p.length) return;
    sheet(phone, `待确认 · ${p.length}`, `<p class="sheet-note">${icon('camera')}识别结果只是草稿，逐条检查后保存。</p>${p.map((d) => `<button class="sheet-draft" data-draft-review="${d.id}"><span class="row-icon">${icon(d.icon)}</span><span class="row-main"><span class="row-title">${d.title}</span><span class="row-sub">${d.time} · ${d.source}</span></span><span class="row-value number">${NV.recordValue(d)}</span>${icon('chevron', 'chevron')}</button>`).join('')}`);
  }
  function settleDraft(phone, id, confirm, button) {
    const d = NW.drafts.find((x) => x.id === id); if (!d || button?.dataset.busy) return;
    if (button) button.dataset.busy = '1';
    const finish = () => {
      (confirm ? shared.confirmed : shared.dismissed).add(id);
      renderAll();
      toast(phone, confirm ? `已保存 · ${d.title} ${NV.recordValue(d)}` : `已放弃 · ${d.title}`);
    };
    const openSheet = button?.closest('.sheet-backdrop'), card = button?.closest('.draft-card');
    if (openSheet && confirm) {
      // Brief saved state on the button itself, then the sheet settles away.
      button.classList.add('done'); button.innerHTML = `${icon('check')}已保存`;
      setTimeout(() => closeSheet(openSheet, finish), 420);
    } else if (openSheet) closeSheet(openSheet, finish);
    else if (card) { card.classList.add('leaving'); setTimeout(finish, 260); }
    else finish();
  }
  const chat = (phone) => NCUI.open(phone);  // conversation with record cards lives in chat-cards.js

  function actions(phone, action) {
    const state = stateFor(phone);
    const map = {
      chat: () => { const sh = phone.querySelector('.sheet-backdrop'); if (sh) closeSheet(sh, () => chat(phone)); else chat(phone); },
      'back-chat': () => { phone.querySelector('.chat-screen')?.remove(); phone.classList.remove('chatting'); },
      'new-chat': () => { Object.assign(state, { chat: [], draft: '', photo: false, revise: null, consented: false }); chat(phone); },
      'close-sheet': () => closeSheet(phone.querySelector('.sheet-backdrop')),
      history: () => sheet(phone, '会话记录', `${C.list([C.row({ ic: 'chat', title: state.chat.length ? '午餐记录' : '当前对话', sub: `今天 · ${state.chat.length ? state.chat.length / 2 + ' 轮' : '尚未发送消息'}`, value: '当前', attrs: 'data-action="close-sheet"' })])}${C.note('对话与已确认的记忆保存在本机，并进入加密备份。')}`),
      drafts: () => draftsList(phone),
      settings: () => NSUI.openSettings(phone),
      calendar: () => NF.pickDate(phone, { title: '跳到日期', value: NW.today.key, max: NW.today.key, marks: new Set(NW.days.map((d) => d.key)), onPick: (k) => {
        const day = NW.days.find((x) => x.key === k);
        if (day) phone.querySelector(`.day-group[aria-label="${day.label}"]`)?.scrollIntoView({ block: 'start', behavior: 'smooth' }); else toast(phone, `${NF.label(k)}没有记录`);
      } }),
      composition: () => NAL.open(phone),
      attach: () => sheet(phone, '添加到对话', `${C.list([C.row({ ic: 'camera', title: '拍照', sub: '识别为待确认记录', attrs: 'data-chat="attach-photo"' }), C.row({ ic: 'import', title: '从相册选择', sub: '每次最多 4 张', attrs: 'data-chat="attach-photo"' })])}`),
    };
    map[action]?.();
  }

  // Review ask bar: a question opens the conversation; 「记一下：…」 keeps a note for the period.
  document.addEventListener('submit', (e) => { const f = e.target.closest('.rv-ask'); if (!f) return; e.preventDefault(); NRV.submit(f.closest('.phone'), f); });
  document.addEventListener('click', (e) => {
    const b = e.target.closest('button'); if (!b) return;
    if (b.dataset.mode) { setMode(b.dataset.mode); return; }
    if (b.dataset.focusPage) { setMode('focus', b.dataset.focusPage); return; }
    if (b.dataset.themeChoice) { setTheme(b.dataset.themeChoice); return; }
    if (b.dataset.fontScale) { NFS.set(b.dataset.fontScale); return; }  // prototype-only Android font scale
    if (b.dataset.scenario) {  // prototype-only state catalog switch
      NST.set(b.dataset.scenario); document.querySelectorAll('.phone').forEach((p) => { if (p.closest('.phone-column').offsetParent !== null) render(p, stateFor(p).page); });
      const url = new URL(location.href); url.searchParams.set('state', b.dataset.scenario); history.replaceState(null, '', url); return;
    }
    const phone = b.closest('.phone'); if (!phone) return; const state = stateFor(phone), d = b.dataset;
    if (d.ext) { NXUI.click(phone, b); return; }
    if (d.set) { NSUI.click(phone, b); return; }
    if (d.dt) { NDUI.click(phone, b); return; }
    if (d.chat) { NCUI.click(phone, b); return; }
    if (d.nf) { NF.click(phone, b); return; }
    if (d.imp) { NIMP.click(phone, b); return; }
    if (d.al) { NAL.click(phone, b); return; }
    if (d.rv) { NRV.click(phone, b); return; }
    if (d.ap) { NAP.click(phone, b); return; }
    if (d.rvDomain) { state.rvOpen = state.rvOpen || {}; state.rvOpen[d.rvDomain] = !state.rvOpen[d.rvDomain]; render(phone, 'review', true); return; }
    if (d.cf !== undefined) { NCF.click(phone, b); return; }
    if (d.st) { NST.retryQuotes(phone); return; }
    if (d.page) render(phone, d.page);
    else if (d.record) recordDetail(phone, d.record);
    else if (d.draftReview) draftReview(phone, d.draftReview);
    else if (d.draftConfirm) settleDraft(phone, d.draftConfirm, true, b);
    else if (d.draftDismiss) settleDraft(phone, d.draftDismiss, false, b);
    else if (d.account) NDUI.openAccount(phone, d.account);
    else if (d.holding) NDUI.openHolding(phone, d.holding);
    else if (d.filter) { state.filter = d.filter; render(phone, 'records', true); }
    else if (d.range) { state.range = d.range; state.inspection = NV.rangeOf(state).values.length - 1; render(phone, 'assets', true); }
    else if (d.period) { state.period = d.period; state.day = null; render(phone, 'review', true); }
    else if (d.intakeDay !== undefined) { state.day = state.day === Number(d.intakeDay) ? null : Number(d.intakeDay); render(phone, 'review', true); phone.querySelector(`[data-intake-day="${d.intakeDay}"]`)?.focus(); }
    else if (d.jump) { const day = NW.days.find((x) => x.key === d.jump); closeSheet(phone.querySelector('.sheet-backdrop'), () => phone.querySelector(`.day-group[aria-label="${day.label}"]`)?.scrollIntoView({ block: 'start', behavior: 'smooth' })); }
    else if (d.draft) { const input = phone.querySelector('.composer textarea'); input.value = d.draft; input.dispatchEvent(new Event('input')); input.focus(); }
    else if (d.action) { if (d.prefill !== undefined) state.draft = d.prefill; actions(phone, d.action); }
  });
  document.addEventListener('input', (e) => {
    if (!e.target.matches('[data-note]')) return; const phone = e.target.closest('.phone'), state = stateFor(phone);
    state.notes[state.period] = e.target.value; phone.querySelector('.note-status').textContent = '已暂存于本次原型预览';
  });
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape') document.querySelectorAll('.sheet-backdrop').forEach((el) => closeSheet(el)); });

  const statusBar = `<div class="status"><span>${NW.today.now}</span><span class="status-signals"><span class="cell-signal"><i></i><i></i><i></i><i></i></span>${icon('wifi')}<span class="battery"></span></span></div>`;
  document.getElementById('phones').innerHTML = Object.keys(titles).map((id) => `<section class="phone-column"><div class="phone-caption"><span>${titles[id]}</span><span>${captions[id]}</span></div><div id="phone-${id}" class="phone" aria-label="${titles[id]}原型">${statusBar}<div class="screen"></div><div class="gesture"></div></div></section>`).join('');
  Object.keys(titles).forEach((id) => { const phone = document.getElementById('phone-' + id); phoneStates.set(phone.id, { id: phone.id, page: id, filter: 'all', range: '30d', inspection: 19, period: 'week', day: null, notes: {}, chat: [], draft: '' }); });
  const params = new URLSearchParams(location.search), requested = params.get('mode');
  setMode(requested === 'focus' || (!requested && innerWidth < 650) ? 'focus' : 'overview', titles[params.get('page')] ? params.get('page') : 'today');
  window.__nv = { phoneStates, render, setMode, shared, setTheme, theme, syncTheme, sheet, closeSheet, toast, refresh, updateSheet, stateFor, openChat: (phone) => chat(phone) };
})();
