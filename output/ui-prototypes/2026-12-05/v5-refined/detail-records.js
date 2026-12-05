// Single-record detail sheets (prototype) on the shared detail template: transactions, meals and body
// records. Edit opens an explicit-save form; delete is undoable; related records at the same time
// (a meal and its payment) link to each other. Money edits move the account balance and net worth.
const NDRec = (() => {
  'use strict';
  const host = () => window.__nv;
  const { money, fmtInt } = NV;
  const { T } = NDUI;
  const CATS = ['餐饮', '日用', '交通', '娱乐', '其他'];
  const forms = new Map();
  let undo = null;

  function find(id) {
    for (const day of NW.days) { const i = day.records.findIndex((r) => r.id === id); if (i >= 0) return { day, i, r: day.records[i] }; }
    const dr = NW.drafts.find((x) => x.id === id && NV.shared.confirmed.has(id));
    return dr ? { day: NW.days[0], i: -1, r: { ...dr, confirmed: true }, draft: true } : null;
  }
  const accountOf = (r) => NW.accounts.find((a) => a.name === r.note.split(' · ')[0]);
  const minutes = (t) => { const [h, m] = t.split(':').map(Number); return h * 60 + m; };
  function related(day, r) {
    const all = [...day.records, ...NW.drafts.filter((x) => NV.shared.confirmed.has(x.id))];
    return all.filter((o) => o.id !== r.id && o.kind !== r.kind && (o.kind === 'money' || o.kind === 'food') && Math.abs(minutes(o.time) - minutes(r.time)) <= 15);
  }
  const relatedRows = (day, r) => { const rel = related(day, r); return rel.length ? T.section('同一时间', T.facts(rel.map((o) => [o.title, `${o.time} · ${NV.recordValue(o)}`, `data-record="${o.id}"`]))) : ''; };

  function macroBar(macros) {
    const [p, c, f] = macros.match(/\d+/g).map(Number), kp = p * 4, kc = c * 4, kf = f * 9, sum = kp + kc + kf;
    return `<div class="dt-macros"><div class="dt-macro-bar"><span style="flex:${kp}"></span><span style="flex:${kc}"></span><span style="flex:${kf}"></span></div>
      <div class="dt-macro-legend"><span><i></i>蛋白质 ${p} g · ${Math.round(kp / sum * 100)}%</span><span><i></i>碳水 ${c} g · ${Math.round(kc / sum * 100)}%</span><span><i></i>脂肪 ${f} g · ${Math.round(kf / sum * 100)}%</span></div></div>`;
  }

  function body(id) {
    const hit = find(id); if (!hit) return '<p class="set-note">这条记录已删除。</p>';
    const { day, r } = hit, when = `${day.label} ${r.time}`, editable = !hit.draft;
    const foot = editable ? T.quiet([{ label: '删除这条记录', danger: true, attrs: `data-dt="rec-delete" data-id="${id}"`, note: r.kind === 'money' ? '删除后账户余额与净资产会一起重新计算，可撤销。' : '删除后可撤销。' }]) : '<p class="set-note">这条记录刚从照片识别确认，可在记录页的回执中撤销。</p>';
    const actions = editable ? T.actions([{ ic: 'pencil', label: '编辑', attrs: `data-dt="rec-edit" data-id="${id}"` }, ...(r.kind === 'food' ? [{ ic: 'sparkle', label: '设为常吃', attrs: 'data-set="toast" data-msg="已加入常吃 · 下次可一键记录"' }] : [])]) : '';
    if (r.kind === 'money') {
      const a = accountOf(r);
      return `${T.hero({ ic: r.icon, title: r.title, sub: r.note.replace(' · ', ' · '), figure: `<span class="money ${r.minor > 0 ? 'gain' : ''}">${money(r.minor, true)}</span>`, line: `${when} · ${r.source || '手动记录'}${r.confirmed ? ' · 已确认' : ''}` })}
        ${actions}${T.section('详情', T.facts([['账户', a ? a.name : r.note.split(' · ')[0], a ? `data-dt="rec-account" data-id="${a.id}"` : ''], ['分类', r.note.split(' · ')[1] || '—'], ['类型', r.minor > 0 ? '收入' : '支出']]))}
        ${relatedRows(day, r)}${foot}`;
    }
    if (r.kind === 'food') {
      return `${r.photo ? '<div class="food-photo dt-photo" role="img" aria-label="餐食照片"></div>' : ''}
        ${T.hero({ ic: 'meal', title: r.note, sub: `${r.title} · ${when}`, figure: `<span class="number">${fmtInt(r.kcal)}</span><small>kcal</small>`, line: r.source ? `${r.source} · 已确认` : '手动记录' })}
        ${actions}${r.macros ? T.section('营养构成', macroBar(r.macros)) : ''}${relatedRows(day, r)}${foot}`;
    }
    const facts = r.note.split(' · ').map((part, i) => i === 0 ? ['来源', part] : [part.split(' ')[0], part.split(' ').slice(1).join(' ') || part]);
    return `${T.hero({ ic: r.icon, title: r.title, sub: when, figure: `<span class="number">${r.value.split(' ')[0]}</span><small>${r.value.split(' ')[1] || ''}</small>` })}
      ${T.section('详情', T.facts(facts))}${foot}`;
  }
  // The sheet title names the kind; the record's own name lives once, in the identity block.
  const kindTitle = (r) => (!r ? '记录' : r.kind === 'money' ? (r.minor > 0 ? '收入' : '支出') : r.kind === 'food' ? '餐食' : '身体');
  const open = (phone, id) => host().sheet(phone, kindTitle(find(id)?.r), body(id));

  function editSheet(phone, id) {
    const { r } = find(id);
    if (r.kind === 'money') {
      const f = { id, cat: r.note.split(' · ')[1] || '其他', acct: accountOf(r)?.id }; forms.set(phone.id, f);
      const accts = NW.accounts.filter((a) => a.minor >= 0).map((a) => [a.id, a.name]);
      host().sheet(phone, `编辑 · ${r.title}`, `${NDUI.field('amount', r.minor > 0 ? '收入金额' : '支出金额', (Math.abs(r.minor) / 100).toFixed(2), 'CNY')}
        <div class="field"><label>分类</label>${NDUI.chips('rec-cat', CATS.map((c) => [c, c]), f.cat)}</div>
        <div class="field"><label>账户</label>${NDUI.chips('rec-acct', accts, f.acct)}</div>
        <div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button" data-dt="rec-save" data-id="${id}">保存</button></div>`);
    } else if (r.kind === 'food') {
      const [p, c, fat] = (r.macros || '0g / 0g / 0g').match(/\d+/g);
      host().sheet(phone, `编辑 · ${r.title}`, `${NDUI.field('kcal', '热量', r.kcal, 'kcal')}<div class="dt-field-row">${NDUI.field('p', '蛋白质', p, 'g')}${NDUI.field('c', '碳水', c, 'g')}${NDUI.field('f', '脂肪', fat, 'g')}</div>
        <div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button" data-dt="rec-save" data-id="${id}">保存</button></div>`);
    }
  }
  function save(phone, id) {
    const { r } = find(id), val = (k) => phone.querySelector(`[data-dtf="${k}"]`).value.trim();
    if (r.kind === 'money') {
      const f = forms.get(phone.id), amt = NDUI.parseMoney(val('amount'));
      if (!NDUI.fieldErr(phone, 'amount', amt > 0 ? '' : '请输入大于 0 的金额，最多两位小数。')) return;
      const sign = r.minor > 0 ? 1 : -1, oldA = accountOf(r), newA = NW.accounts.find((a) => a.id === f.acct);
      NDUI.write(() => { if (oldA) oldA.minor -= r.minor; r.minor = sign * amt; r.note = `${newA.name} · ${f.cat}`; newA.minor += r.minor; });
    } else {
      const ints = ['kcal', 'p', 'c', 'f'].map((k) => (/^\d{1,4}$/.test(val(k)) ? +val(k) : null)), labels = { kcal: '0–5000 kcal 的整数。', p: '整数克。', c: '整数克。', f: '整数克。' };
      const ok = ['kcal', 'p', 'c', 'f'].map((k, i) => NDUI.fieldErr(phone, k, ints[i] === null || (k === 'kcal' && ints[i] > 5000) ? `请输入 ${labels[k]}` : '')).every(Boolean);
      if (!ok) return;
      r.kcal = ints[0]; r.macros = `${ints[1]}g / ${ints[2]}g / ${ints[3]}g`;
    }
    host().closeSheet(phone.querySelector('.sheet-backdrop'), () => { NSUI.refreshAll(phone); host().toast(phone, '已保存'); });
  }
  function remove(phone, id) {
    const hit = find(id); if (!hit || hit.draft) return;
    const { day, i, r } = hit, a = r.kind === 'money' ? accountOf(r) : null;
    NDUI.write(() => { day.records.splice(i, 1); if (a) a.minor -= r.minor; });
    undo = { day, i, r, a };
    host().closeSheet(phone.querySelector('.sheet-backdrop'), () => {
      NSUI.refreshAll(phone);
      phone.querySelector('.toast')?.remove();
      const t = document.createElement('div'); t.className = 'toast'; t.setAttribute('role', 'status');
      t.innerHTML = `${icon('check')}<span>已删除 · ${r.title}</span><button class="toast-action" data-dt="rec-undo">撤销</button>`;
      phone.append(t); setTimeout(() => { t.classList.add('leaving'); setTimeout(() => t.remove(), 240); }, 4000);
    });
  }
  function restore(phone, b) {
    if (!undo) return; const { day, i, r, a } = undo; undo = null;
    NDUI.write(() => { day.records.splice(i, 0, r); if (a) a.minor += r.minor; });
    b.closest('.toast')?.remove(); NSUI.refreshAll(phone); host().toast(phone, '已撤销');
  }

  function click(phone, b) {
    const d = b.dataset, h = host();
    switch (d.dt) {
      case 'rec-edit': editSheet(phone, d.id); break;
      case 'rec-cat': case 'rec-acct': {
        const f = forms.get(phone.id); f[d.dt === 'rec-cat' ? 'cat' : 'acct'] = d.v;
        b.parentElement.querySelectorAll('button').forEach((x) => { const on = x === b; x.classList.toggle('selected', on); x.setAttribute('aria-checked', String(on)); }); break;
      }
      case 'rec-save': save(phone, d.id); break;
      case 'rec-delete': remove(phone, d.id); break;
      case 'rec-undo': restore(phone, b); break;
      case 'rec-account': { const id = d.id; h.closeSheet(phone.querySelector('.sheet-backdrop'), () => NDUI.openAccount(phone, id)); break; }
      default: break;
    }
  }
  return { open, click };
})();
