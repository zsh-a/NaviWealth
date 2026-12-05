// Form components (prototype): date picker, option list and secure field, shared by every page.
//   NF.pickDate(phone, { title, value, min, max, marks, yearNav, onPick })
//   NF.pickOption(phone, { title, value, options: [{ value, label, sub }], note, onPick })
//   NF.secureField(id, label, value, hint)  — masked input with a reveal toggle
// Callbacks live in a per-phone map (functions cannot travel through the DOM).
const NF = (() => {
  'use strict';
  const host = () => window.__nv;
  const open = new Map();
  const WD = ['一', '二', '三', '四', '五', '六', '日'];
  const key = (y, m, d) => `${y}-${String(m).padStart(2, '0')}-${String(d).padStart(2, '0')}`;
  const parse = (k) => k.split('-').map(Number);
  const label = (k) => { const [y, m, d] = parse(k); return `${y}年${m}月${d}日`; };
  const shift = (k, days) => { const [y, m, d] = parse(k), t = new Date(Date.UTC(y, m - 1, d + days)); return key(t.getUTCFullYear(), t.getUTCMonth() + 1, t.getUTCDate()); };

  // ---------- Date picker ----------
  function dateBody(st) {
    const { y, m } = st.view, first = (new Date(Date.UTC(y, m - 1, 1)).getUTCDay() + 6) % 7, days = new Date(Date.UTC(y, m, 0)).getUTCDate();
    const cell = (d) => { const k = key(y, m, d), off = (st.max && k > st.max) || (st.min && k < st.min);
      return `<button class="dp-day ${k === st.sel ? 'selected' : ''} ${k === NW.today.key ? 'today' : ''} ${st.marks?.has(k) ? 'marked' : ''}" data-nf="day" data-k="${k}" ${off ? 'aria-disabled="true"' : ''} aria-label="${label(k)}${st.marks?.has(k) ? '，有记录' : ''}" aria-pressed="${k === st.sel}">${d}</button>`; };
    const quick = st.max === NW.today.key ? `<div class="choice-chips dp-quick">${[['今天', NW.today.key], ['昨天', shift(NW.today.key, -1)]].map(([l, k]) => `<button class="${k === st.sel ? 'selected' : ''}" data-nf="day" data-k="${k}">${l}</button>`).join('')}</div>` : '';
    return `${quick}<div class="dp-head">${st.yearNav ? `<button class="icon-button" data-nf="month" data-step="-12" aria-label="上一年">«</button>` : ''}<button class="icon-button" data-nf="month" data-step="-1" aria-label="上个月">${icon('chevronLeft')}</button>
      <b>${y}年${m}月</b><button class="icon-button" data-nf="month" data-step="1" aria-label="下个月">${icon('chevron')}</button>${st.yearNav ? `<button class="icon-button" data-nf="month" data-step="12" aria-label="下一年">»</button>` : ''}</div>
      <div class="dp-grid dp-week">${WD.map((w) => `<span>${w}</span>`).join('')}</div>
      <div class="dp-grid" role="grid">${'<span></span>'.repeat(first)}${Array.from({ length: days }, (_, i) => cell(i + 1)).join('')}</div>
      ${st.marks ? C.note('有圆点的日期有记录。') : ''}
      <div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button" data-nf="date-ok" ${st.sel ? '' : 'aria-disabled="true"'}>${st.sel ? `选择 ${parse(st.sel)[1]}月${parse(st.sel)[2]}日` : '选择日期'}</button></div>`;
  }
  function pickDate(phone, opts) {
    const [y, m] = parse(opts.value || opts.max || NW.today.key);
    const st = { kind: 'date', ...opts, sel: opts.value || null, view: { y, m } }; open.set(phone.id, st);
    host().sheet(phone, opts.title, dateBody(st));
  }
  const redrawDate = (phone, st) => host().updateSheet(phone, dateBody(st));

  // ---------- Option list ----------
  function optionBody(st) {
    return `${C.list(st.options.map((o) => `<button class="set-row opt-row" role="radio" aria-checked="${o.value === st.value}" data-nf="opt" data-v="${o.value}"><span class="row-main"><span class="row-title">${o.label}</span>${o.sub ? `<span class="row-sub">${o.sub}</span>` : ''}</span><span class="opt-check">${o.value === st.value ? icon('check') : ''}</span></button>`))}${st.note ? C.note(st.note) : ''}`;
  }
  function pickOption(phone, opts) { const st = { kind: 'opt', ...opts }; open.set(phone.id, st); host().sheet(phone, opts.title, optionBody(st)); }

  // ---------- Secure field ----------
  const secureField = (id, label, value, hint = '') => `<div class="field"><label for="${id}">${label}</label><div class="field-input"><input id="${id}" data-dtf="${id}" type="password" value="${value}" autocomplete="off" spellcheck="false"><button type="button" class="icon-button reveal" data-nf="reveal" data-for="${id}" aria-label="显示">${icon('eye')}</button></div>${hint ? `<p class="field-hint">${hint}</p>` : ''}<p class="field-error" data-err="${id}"></p></div>`;

  function click(phone, b) {
    const d = b.dataset, st = open.get(phone.id), h = host();
    switch (d.nf) {
      case 'month': { const t = new Date(Date.UTC(st.view.y, st.view.m - 1 + Number(d.step), 1)); st.view = { y: t.getUTCFullYear(), m: t.getUTCMonth() + 1 }; redrawDate(phone, st); break; }
      case 'day': if (b.getAttribute('aria-disabled') === 'true') break; st.sel = d.k; { const [y, m] = parse(d.k); st.view = { y, m }; } redrawDate(phone, st); phone.querySelector(`.dp-day[data-k="${d.k}"]`)?.focus(); break;
      case 'date-ok': if (!st.sel) break; { const k = st.sel; h.closeSheet(phone.querySelector('.sheet-backdrop'), () => st.onPick(k)); } break;
      case 'opt': {
        st.value = d.v; h.updateSheet(phone, optionBody(st));
        const v = d.v; setTimeout(() => h.closeSheet(phone.querySelector('.sheet-backdrop'), () => st.onPick(v)), 260); break;
      }
      case 'reveal': { const input = phone.querySelector(`#${d.for}`), show = input.type === 'password'; input.type = show ? 'text' : 'password'; b.innerHTML = icon(show ? 'eyeOff' : 'eye'); b.setAttribute('aria-label', show ? '隐藏' : '显示'); break; }
      default: if (typeof NSec !== 'undefined') NSec.click(phone, b); break;
    }
  }
  return { pickDate, pickOption, secureField, click, label, shift };
})();
