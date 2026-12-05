// Object detail template (prototype) and the account and holding detail pages.
// Anatomy shared by every detail: identity → primary figure with its basis → optional sparkline →
// 2–3 primary actions → key facts → history → quiet low-frequency/destructive actions at the foot.
// Rich objects (account, holding) are full pages; single records use the same anatomy in a sheet.
const NDUI = (() => {
  'use strict';
  const host = () => window.__nv;
  const { money, moneyMarkup, fmtInt, pct, tone, price4 } = NV;
  const dayLabel = (key) => NW.days.find((d) => d.key === key)?.label || `${+key.slice(5, 7)}月${+key.slice(8)}日`;

  // ---------- Template parts ----------
  const T = {
    hero: ({ ic, title, sub, figure, figureClass = '', line = '' }) => `<section class="dt-hero"><div class="dt-id"><span class="row-icon">${icon(ic)}</span><div><div class="dt-title">${title}</div><div class="row-sub">${sub}</div></div></div>${figure ? `<div class="dt-figure ${figureClass}">${figure}</div>` : ''}${line ? `<div class="dt-line">${line}</div>` : ''}</section>`,
    spark(values, label) {
      const lo = Math.min(...values), hi = Math.max(...values), span = hi - lo || 1;
      if (hi === lo) return '';  // no movement yet (a new holding): a flat line says nothing
      const pts = values.map((v, i) => `${(i / (values.length - 1) * 300).toFixed(1)},${(52 - (v - lo) / span * 44).toFixed(1)}`);
      return `<div class="dt-spark" role="img" aria-label="${label}"><svg viewBox="0 0 300 56" preserveAspectRatio="none"><polyline points="${pts.join(' ')}" fill="none" vector-effect="non-scaling-stroke"/><circle cx="300" cy="${pts.at(-1).split(',')[1]}" r="3"/></svg></div>`;
    },
    actions: (items) => `<div class="dt-actions">${items.map((a) => `<button class="dt-action" ${a.attrs}>${icon(a.ic)}<span>${a.label}</span></button>`).join('')}</div>`,
    section: (title, body, aside = '') => `${C.section(title, aside)}${body}`,
    facts: (rows) => C.kvList(rows),
    // History uses the same compact record row as Today: glyph, title, date · time · detail, amount.
    history: (items, empty) => items.length ? `<div class="detail-group set-group c-history">${items.map((h) => C.row({ ic: h.ic, title: h.title, sub: [`${h.date} ${h.time || ''}`.trim(), h.sub].filter(Boolean).join(' · '), value: h.value, valueClass: `row-value ${h.tone || ''}`, attrs: h.attrs || '', cls: 'dt-hist-row' })).join('')}</div>` : C.note(empty),
    quiet: (items) => `<div class="dt-quiet">${items.map((q) => `<button class="dt-quiet-btn ${q.danger ? 'danger' : ''}" ${q.attrs} ${q.disabled ? 'aria-disabled="true"' : ''}>${q.label}</button>${q.note ? `<p class="set-note">${q.note}</p>` : ''}`).join('')}</div>`
  };

  // ---------- Fixtures beyond the shared data ----------
  const ACC = {
    cmb: { opening: 11000000, openedOn: '1月1日', checks: [{ key: '2026-12-03', time: '23:59', diff: 0 }], spark: [11508000, 11530000, 11612000, 11590000, 11645000, 11702000, 11688000, 11760000, 11742000, 11801000, 11786000, 11832000] },
    alipay: { opening: 3500000, openedOn: '1月1日', checks: [], spark: [4320000, 4298000, 4310000, 4255000, 4270000, 4230000, 4245000, 4210000, 4188000, 4201000, 4176000, 4168000] },
    card: { opening: 0, openedOn: '3月1日', checks: [{ key: '2026-11-18', time: '21:10', diff: -230 }], spark: [-2100000, -2080000, -2125000, -2060000, -2010000, -1985000, -1960000, -1940000, -1900000, -1870000, -1830000, -1800000] }
  };
  const HOLD = {
    csi300: { dividends: 125000, realized: 0, spark: [41800, 42150, 42600, 42300, 42900, 43400, 43100, 43800, 44200, 43900, 44500, 44800, 44600, 45100, 45300, 45000, 45500, 45700, 45600, 45832],
      trades: [{ key: '2026-11-18', type: '买入', q: 12500, p: 44200, fee: 0 }, { key: '2026-07-10', type: '分红', amount: 125000 }, { key: '2026-06-03', type: '买入', q: 50000, p: 41150, fee: 0 }] },
    ndx100: { dividends: 0, realized: 0, spark: [16900, 16820, 16950, 16700, 16610, 16740, 16550, 16480, 16600, 16390, 16300, 16420, 16250, 16180, 16300, 16120, 16060, 16150, 16030, 16000],
      trades: [{ key: '2026-03-14', type: '买入', q: 125000, p: 16800, fee: 0 }] }
  };
  const forms = new Map();
  const netNow = () => NV.netWorth();  // CNY, converting native holdings and accounts
  // Every business write runs through here so net worth and today's trend point move together.
  function write(mutate) { const before = netNow(); mutate(); const d = netNow() - before; if (d) NW.ranges.forEach((r) => { r.values[r.values.length - 1] += d; }); }
  const parseMoney = (t, allowNeg = false) => { const m = (allowNeg ? /^(-?)(\d{1,9})(?:\.(\d{1,2}))?$/ : /^()(\d{1,9})(?:\.(\d{1,2}))?$/).exec(t.trim()); return m ? (+m[2] * 100 + +(m[3] || '0').padEnd(2, '0')) * (m[1] ? -1 : 1) : null; };
  const parsePrice = (t) => { const m = /^(\d{1,6})(?:\.(\d{1,4}))?$/.exec(t.trim()); const v = m ? +m[1] * 10000 + +(m[2] || '0').padEnd(4, '0') : null; return v > 0 ? v : null; };
  const fieldErr = (phone, k, msg) => { const el = phone.querySelector(`[data-err="${k}"]`); if (el) { el.textContent = msg || ''; el.closest('.field')?.classList.toggle('invalid', !!msg); } return !msg; };
  const field = (id, label, value, unit, hint = '', attrs = '') => `<div class="field"><label for="${id}">${label}</label><div class="field-input"><input id="${id}" data-dtf="${id}" inputmode="decimal" value="${value}" autocomplete="off" ${attrs}>${unit ? `<span class="field-unit">${unit}</span>` : ''}</div>${hint ? `<p class="field-hint">${hint}</p>` : ''}<p class="field-error" data-err="${id}"></p></div>`;
  const chips = (attr, items, sel) => `<div class="choice-chips" role="radiogroup">${items.map(([v, l]) => `<button role="radio" aria-checked="${v === sel}" class="${v === sel ? 'selected' : ''}" data-dt="${attr}" data-v="${v}">${l}</button>`).join('')}</div>`;

  // ---------- Account ----------
  const acct = (id) => NW.accounts.find((a) => a.id === id);
  const isDebt = (a) => a.id === 'card' || a.type.startsWith('信用卡') || a.type.startsWith('负债');
  function activity(a) {
    const items = [];
    NW.days.forEach((day) => day.records.forEach((r) => { if (r.kind === 'money' && r.note.split(' · ')[0] === a.name) items.push({ ic: r.icon, key: day.key, time: r.time, date: day.label, title: r.title, sub: r.note.split(' · ')[1], value: money(r.minor, true), tone: r.minor > 0 ? 'gain' : '', attrs: `data-record="${r.id}"` }); }));
    (ACC[a.id]?.checks || []).forEach((c) => items.push({ ic: 'shield', key: c.key, time: c.time, date: dayLabel(c.key), title: '余额核对', sub: c.diff ? `调整 ${money(c.diff, true)} · 计入权益` : '核对时相符', value: c.diff ? money(c.diff, true) : '✓' }));
    return items.sort((x, y) => (y.key + y.time).localeCompare(x.key + x.time));
  }
  function accountBody(id) {
    const a = acct(id); if (!a) return '<p class="set-note">这个账户已停用，流水保留在「已停用账户」中。</p>';
    const x = ACC[a.id] || (ACC[a.id] = { opening: a.minor, openedOn: '12月5日', checks: [], spark: [a.minor, a.minor] });
    const debt = isDebt(a), first = x.spark[0], change = a.minor - first;
    const lastCheck = x.checks[0];
    const line = debt ? `较 30 天前欠款${change >= 0 ? '减少' : '增加'} ${money(Math.abs(change))}` : `较 30 天前 <span class="${tone(change)}">${money(change, true)}</span>`;
    return `${T.hero({ ic: a.icon, title: a.name, sub: `${a.type.split(' · ')[0]} · ${a.type.includes('USD') ? 'USD' : a.type.includes('HKD') ? 'HKD' : 'CNY'}${a.archived ? ` · 已停用` : ''}`, figure: `<span class="money">${moneyMarkup(debt ? -a.minor : a.minor)}</span>${debt ? '<small>欠款</small>' : ''}`,
      line: `${line} · ${lastCheck ? `${dayLabel(lastCheck.key)}核对` : '<span class="warn">余额未核对</span>'}` })}
      ${T.spark(x.spark, `${a.name}近 30 天余额走势`)}
      ${T.actions([{ ic: 'shield', label: '核对余额', attrs: `data-dt="check" data-id="${a.id}"` }, { ic: 'chat', label: '记一笔', attrs: `data-dt="log" data-id="${a.id}"` }])}
      ${T.section('信息', T.facts([[debt ? '起始欠款' : '期初余额', `${money(debt ? -x.opening : x.opening)} · ${x.openedOn}`], ['余额来源', '由流水推导，核对差额计入权益'], ['上次核对', lastCheck ? `${dayLabel(lastCheck.key)} · ${lastCheck.diff ? '已调整' : '相符'}` : '还没有核对']]))}
      ${typeof NXP !== 'undefined' ? NXP.accountSection(a.id) : ''}
      ${T.section('流水与核对', T.history(activity(a), '暂无流水。记一笔或核对余额后会出现在这里。'))}
      ${a.archived ? T.quiet([{ label: '恢复使用', attrs: `data-set="unarchive" data-id="${a.id}"`, note: `停用于 ${a.archived}；余额仍计入净资产。` }]) : T.quiet([{ label: '停用账户', attrs: `data-dt="archive" data-id="${a.id}"`, note: '停用后不再出现在资产列表和账户选择中；余额与流水保留。' }])}`;
  }
  function openAccount(phone, id) {
    const a = acct(id); if (!a) return;
    NSUI.openDetail(phone, `account:${id}`, a.name, () => accountBody(id), `<button class="text-button" data-dt="edit-account" data-id="${id}">编辑</button>`);
  }
  function checkSheet(phone, id) {
    const a = acct(id), debt = isDebt(a);
    host().sheet(phone, `核对 · ${a.name}`, `<p class="sheet-note">${icon('shield')}按今天结束时的${debt ? '欠款' : '余额'}核对；差额计入权益，并在流水中留下记录。</p>
      ${field('actual', debt ? '实际欠款' : '实际余额', ((debt ? -a.minor : a.minor) / 100).toFixed(2), 'CNY', debt ? '欠款填正数，溢缴款填负数。' : '')}
      <div class="dt-preview" data-preview></div>
      <div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button" data-dt="check-save" data-id="${id}">确认余额</button></div>`);
    forms.set(phone.id, { kind: 'check', id }); updateCheckPreview(phone);
    phone.querySelector('[data-dtf="actual"]').select();
  }
  function updateCheckPreview(phone) {
    const f = forms.get(phone.id), input = phone.querySelector('[data-dtf="actual"]'), el = phone.querySelector('[data-preview]');
    if (f?.kind !== 'check' || !input || !el) return;  // the form state outlives its sheet; only act while it is open
    const a = acct(f.id), debt = isDebt(a), v = parseMoney(input.value, true);
    if (v === null) { el.innerHTML = ''; fieldErr(phone, 'actual', '请输入有效金额，最多两位小数。'); return; }
    fieldErr(phone, 'actual', '');
    const actual = debt ? -v : v, diff = actual - a.minor;
    el.innerHTML = `<div class="detail-row"><span>账面</span><span class="number">${money(debt ? -a.minor : a.minor)}</span></div><div class="detail-row"><span>实际</span><span class="number">${money(v)}</span></div><div class="detail-row"><span>${diff ? '需要调整' : '结果'}</span><span class="number ${diff ? 'warn' : 'gain'}">${diff ? money(diff, true) : '与账面一致'}</span></div>`;
  }
  function saveCheck(phone, id) {
    const a = acct(id), debt = isDebt(a), v = parseMoney(phone.querySelector('[data-dtf="actual"]').value, true); if (v === null) return;
    const actual = debt ? -v : v, diff = actual - a.minor;
    write(() => { a.minor = actual; const x = ACC[id]; x.checks.unshift({ key: '2026-12-05', time: NW.today.now, diff }); x.spark[x.spark.length - 1] = actual; });
    host().closeSheet(phone.querySelector('.sheet-backdrop'), () => { NSUI.refreshAll(phone); host().toast(phone, diff ? `余额已核对 · 调整 ${money(diff, true)}` : '余额已核对 · 与账面一致'); });
  }
  function editAccountSheet(phone, id) {
    const a = acct(id);
    host().sheet(phone, '编辑账户', `<div class="field"><label for="acct-rename">账户名称</label><div class="field-input"><input id="acct-rename" data-dtf="rename" value="${a.name}" autocomplete="off"></div><p class="field-error" data-err="rename"></p></div>
      ${T.facts([['类型', a.type.split(' · ')[0]], ['币种', '不可更改 · 已有流水']])}
      <div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button" data-dt="rename-save" data-id="${id}">保存</button></div>`);
  }
  function saveRename(phone, id) {
    const a = acct(id), name = phone.querySelector('[data-dtf="rename"]').value.trim();
    if (!fieldErr(phone, 'rename', !name || name.length > 40 || /[:：]/.test(name) ? '请填写 1–40 字的账户名称，不含冒号。' : NW.accounts.some((x) => x !== a && x.name === name) ? '已有同名账户，请使用其他名称。' : '')) return;
    const old = a.name;
    NW.days.forEach((d) => d.records.forEach((r) => { if (r.kind === 'money' && r.note.split(' · ')[0] === old) r.note = r.note.replace(old, name); }));
    a.name = name;
    host().closeSheet(phone.querySelector('.sheet-backdrop'), () => { const t = phone.querySelector(`.sub-page[data-page-id="account:${id}"] .sub-head h2`); if (t) t.textContent = name; NSUI.refreshAll(phone); host().toast(phone, '账户已更新'); });
  }

  // ---------- Holding ----------
  const hold = (id) => NW.holdings.find((h) => h.id === id);
  function holdingBody(id) {
    const h = hold(id), x = HOLD[id], pnl = NV.holdingPnl(h), cur = NV.curOf(h), u = h.unit || '份';
    const m = (v, sign) => NV.moneyIn(v, cur, sign), p4 = (v) => NV.priceIn(v, cur);  // native currency throughout
    const trades = x.trades.map((t) => ({ ic: t.type === '分红' ? 'wallet' : t.type === '买入' ? 'plus' : 'holding', key: t.key, date: dayLabel(t.key), title: t.type, sub: t.type === '分红' ? '现金分红' : `${fmtInt(t.q)} ${u} · ${p4(t.p)}${t.fee ? ` · 手续费 ${m(t.fee)}` : ''}`, value: t.type === '分红' ? m(t.amount, true) : t.type === '已有持仓' ? m(Math.round(t.q * t.p / 100)) : m(Math.round(t.q * t.p / 100) * (t.type === '买入' ? -1 : 1), true), tone: t.type === '买入' || t.type === '已有持仓' ? '' : 'gain' }));
    return `${T.hero({ ic: h.icon, title: h.name, sub: `${h.code} · ${fmtInt(h.qty)} ${u}`, figure: `<span class="money">${moneyMarkup(NV.holdingValue(h)).replace('¥', NV.SYM[cur])}</span>`, line: h.unpriced ? `未定价 · 按成本计入 · 可手动录入价格` : `${cur !== 'CNY' ? `≈ ${NV.moneyIn(NV.holdingCny(h))} · ` : ''}浮动盈亏 <span class="${tone(pnl)}">${m(pnl, true)} · ${pct(h.price - h.cost, h.cost)}</span> · ${h.priceDate}` })}
      ${T.spark(x.spark, `${h.name}近 20 个交易日价格`)}
      ${T.actions([{ ic: 'chat', label: '记录交易', attrs: `data-dt="trade-chat" data-id="${id}"` }, { ic: 'pencil', label: '更新价格', attrs: `data-dt="price" data-id="${id}"` }])}
      ${T.section('持仓', T.facts([['数量', `${fmtInt(h.qty)} ${u}`], ['单位成本', p4(h.cost)], ['持仓成本', m(Math.round(h.cost * h.qty / 100))], ['现价', `${p4(h.price)} · ${h.priceDate}`, 'data-set="open" data-page="rates"'], ['累计分红', m(x.dividends)], ['已实现盈亏', `<span class="${tone(x.realized)}">${m(x.realized, true)}</span>`]]))}
      ${T.section('交易记录', T.history(trades, '暂无交易。'))}
      ${h.manual ? T.quiet([{ label: '恢复代码关联', attrs: `data-dt="relink" data-id="${id}"`, note: '恢复后从下一个收盘价开始自动更新；手动价格保留在历史中。' }]) : T.quiet([{ label: '解除代码关联', attrs: `data-dt="unlink" data-id="${id}"`, note: '代码关联用于自动获取每日收盘价；手动价格不会被同日或更早的行情覆盖。' }])}`;
  }
  const openHolding = (phone, id) => NSUI.openDetail(phone, `holding:${id}`, hold(id).name, () => holdingBody(id), `<button class="text-button" data-dt="edit-holding" data-id="${id}">编辑</button>`);

  function priceSheet(phone, id) {
    const h = hold(id);
    host().sheet(phone, `更新价格 · ${h.name}`, `${field('newprice', '价格', (h.price / 10000).toFixed(4), 'CNY', '记为今天的手动价格，不会被同日或更早的行情覆盖。')}
      <div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button" data-dt="price-save" data-id="${id}">保存价格</button></div>`);
  }
  function savePrice(phone, id) {
    const p = parsePrice(phone.querySelector('[data-dtf="newprice"]').value); if (!fieldErr(phone, 'newprice', p === null ? '请输入大于 0 的价格，最多 4 位小数。' : '')) return;
    const h = hold(id);
    write(() => { h.price = p; h.priceDate = '今天 · 手动'; HOLD[id].spark[HOLD[id].spark.length - 1] = p; });
    host().closeSheet(phone.querySelector('.sheet-backdrop'), () => { NSUI.refreshAll(phone); host().toast(phone, '价格已更新'); });
  }

  // ---------- Router ----------
  function click(phone, b) {
    const d = b.dataset, h = host();
    switch (d.dt) {
      case 'check': checkSheet(phone, d.id); break;
      case 'check-save': saveCheck(phone, d.id); break;
      case 'log': { h.stateFor(phone).draft = `用${acct(d.id).name}支付了 `; h.openChat(phone); break; }
      case 'edit-account': editAccountSheet(phone, d.id); break;
      case 'rename-save': saveRename(phone, d.id); break;
      case 'archive': {
        const a = acct(d.id);
        h.sheet(phone, `停用「${a.name}」？`, `${C.kvList([['余额', `${NV.moneyIn(a.minor, NV.curOf(a))} · 仍计入净资产`], ['流水与核对', '全部保留'], ['账单付款方式', '记住的映射会释放，可重新映射']])}${C.note('停用后不出现在资产列表和账户选择中；可以在「已停用账户」恢复使用。')}<div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button" data-dt="archive-ok" data-id="${a.id}">停用</button></div>`);
        break;
      }
      case 'unlink': h.sheet(phone, '解除代码关联？', `${C.note('解除后不再自动获取收盘价，之后用「更新价格」手动录入；已有的价格历史保留。')}<div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button" data-dt="unlink-ok" data-id="${d.id}">解除</button></div>`); break;
      case 'unlink-ok': { const hh = NW.holdings.find((x) => x.id === d.id); hh.manual = true; hh.priceDate = `手动 · ${hh.priceDate.replace(/^手动 · /, '')}`; h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { NSUI.refreshAll(phone); h.toast(phone, '已解除 · 价格改为手动录入'); }); break; }
      case 'relink': { const hh = NW.holdings.find((x) => x.id === d.id); delete hh.manual; hh.priceDate = hh.priceDate.replace(/^手动 · /, ''); NSUI.refreshAll(phone); h.toast(phone, '已恢复代码关联'); break; }
      case 'edit-holding': { const hh = NW.holdings.find((x) => x.id === d.id);
        h.sheet(phone, '编辑持仓', `<div class="field"><label for="hold-rename">名称</label><div class="field-input"><input id="hold-rename" data-dtf="hrename" value="${hh.name}" autocomplete="off"></div><p class="field-error" data-err="hrename"></p></div>${T.facts([['代码', `${hh.code} · 关联证券目录，不可更改`], ['币种', NV.curOf(hh)]])}<div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button" data-dt="hrename-save" data-id="${d.id}">保存</button></div>`); break; }
      case 'hrename-save': { const hh = NW.holdings.find((x) => x.id === d.id), name = phone.querySelector('[data-dtf="hrename"]').value.trim();
        if (!fieldErr(phone, 'hrename', !name || name.length > 40 ? '请填写 1–40 字的名称。' : '')) break;
        hh.name = name; h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { NSUI.refreshAll(phone); h.toast(phone, `已保存 · ${name}`); }); break; }
      case 'archive-ok': {
        const a = acct(d.id); a.archived = '12月5日'; if (typeof NIMP !== 'undefined') NIMP.release(a.id);
        h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { NSUI.back(phone); setTimeout(() => { NSUI.refreshAll(phone); h.toast(phone, `已停用 · ${a.name}`); }, 280); });
        break;
      }
      // The holding name first; the user continues with 买了 / 卖了 / 分红.
      case 'trade-chat': { const hh = NW.holdings.find((x) => x.id === d.id); h.stateFor(phone).draft = `${hh.name}：`; h.openChat(phone); break; }
      case 'price': priceSheet(phone, d.id); break;
      case 'price-save': savePrice(phone, d.id); break;
      default: if (typeof NDRec !== 'undefined') NDRec.click(phone, b); break;
    }
  }
  document.addEventListener('input', (e) => { if (!e.target.dataset?.dtf) return; const phone = e.target.closest('.phone'); updateCheckPreview(phone); });

  return { T, click, openAccount, openHolding, write, parseMoney, parsePrice, field, chips, fieldErr, ACC, HOLD, acct };
})();
