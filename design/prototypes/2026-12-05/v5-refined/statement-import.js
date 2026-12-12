// Statement import review (prototype; Product Scope "Statement import (primary)").
// A picked statement becomes a local draft: payment methods map to own accounts (asked once,
// remembered), rows are new / possible duplicate / needing a decision / skipped, nothing posts before
// confirmation, the draft survives leaving the page, and a confirmed batch is undoable.
const NIMP = (() => {
  'use strict';
  const host = () => window.__nv, { money } = NV;
  const DAYS = { '2026-12-05': '12月5日', '2026-12-04': '12月4日', '2026-12-03': '12月3日', '2026-12-02': '12月2日', '2026-12-01': '12月1日' };
  const WEEK = { '2026-12-02': '周三', '2026-12-01': '周二' };
  const CATS = ['餐饮', '日用', '交通', '娱乐', '住房', '其他'];
  // Payment method → own account; '余额' and the debit card are remembered from earlier imports.
  const methods = { '余额': { account: 'alipay', remembered: true }, '招商银行储蓄卡(6214)': { account: 'cmb', remembered: true }, '花呗': { account: null, liability: true }, '零钱': { account: null, wallet: '微信零钱' }, '招行信用卡(8899)': { account: 'card', remembered: true, liability: true } };
  const RAW = [
    { id: 'r1', key: '2026-12-05', time: '08:12', payee: '地铁出行', minor: -600, method: '余额', cat: '交通' },
    { id: 'r2', key: '2026-12-05', time: '10:05', payee: '便利店', minor: -8250, method: '余额', cat: '日用' },
    { id: 'r3', key: '2026-12-04', time: '12:20', payee: '午餐', minor: -3600, method: '余额', cat: '餐饮' },
    { id: 'r4', key: '2026-12-04', time: '20:31', payee: 'Apple Music', minor: -1100, method: '花呗', cat: '娱乐' },
    { id: 'r5', key: '2026-12-04', time: '21:05', payee: '美团外卖', minor: -4280, method: '花呗', cat: '餐饮' },
    { id: 'r6', key: '2026-12-03', time: '09:40', payee: '盒马鲜生', minor: -15630, method: '招商银行储蓄卡(6214)', cat: '日用' },
    { id: 'r7', key: '2026-12-03', time: '14:22', payee: '退款-网购', minor: 5900, method: '招商银行储蓄卡(6214)', cat: '其他' },
    { id: 'r8', key: '2026-12-02', time: '19:15', payee: '电影票', minor: -7800, method: '余额', cat: '娱乐' },
    { id: 'r9', key: '2026-12-02', time: '08:10', payee: '地铁出行', minor: -600, method: '余额', cat: '交通' },
    { id: 'r10', key: '2026-12-01', time: '12:30', payee: '咖啡', minor: -2800, method: '余额', cat: '餐饮' },
    { id: 'r11', key: '2026-12-01', time: '18:00', payee: '转账-房租', minor: -350000, method: '招商银行储蓄卡(6214)', cat: '住房', ambiguous: true },
    { id: 'r12', key: '2026-12-01', time: '10:00', payee: '余额宝收益', minor: 321, method: '余额', cat: '收入' },
    { id: 's1', key: '2026-12-02', time: '11:02', payee: '网购订单', minor: -19900, method: '余额', skip: '交易关闭 · 原购买已全额退款' },
    { id: 's2', key: '2026-12-03', time: '16:40', payee: '红包', minor: 0, method: '余额', skip: '零金额' },
    { id: 's3', key: '—', time: '', payee: '第 23 行', minor: 0, method: '', skip: '行格式无效，无法读取日期与金额' }
  ];
  // WeChat Pay (XLSX) and the CMB credit card statement (text). Foreign-currency rows carry the statement
  // conversion; repayments are transfers recorded on the paying account's side.
  const WECHAT = [
    { id: 'w1', key: '2026-12-05', time: '07:58', payee: '早餐-包子铺', minor: -1200, method: '零钱', cat: '餐饮' },
    { id: 'w2', key: '2026-12-04', time: '19:20', payee: '微信红包（收）', minor: 20000, method: '零钱', cat: '收入' },
    { id: 'w3', key: '2026-12-04', time: '18:40', payee: '超市', minor: -12680, method: '招商银行储蓄卡(6214)', cat: '日用' },
    { id: 'w4', key: '2026-12-03', time: '15:30', payee: '滴滴出行', minor: -2850, method: '零钱', cat: '交通' },
    { id: 'w5', key: '2026-12-02', time: '21:00', payee: '零钱提现', minor: -10000, method: '零钱', cat: '其他', ambiguous: true },
    { id: 'ws1', key: '2026-12-01', time: '13:10', payee: '拼团订单', minor: -5990, method: '零钱', skip: '已全额退款' }
  ];
  const CMBCARD = [
    { id: 'c1', key: '2026-12-05', time: '09:30', payee: '星巴克', minor: -3800, method: '招行信用卡(8899)', cat: '餐饮' },
    { id: 'c2', key: '2026-12-04', time: '22:10', payee: '京东商城', minor: -29900, method: '招行信用卡(8899)', cat: '日用' },
    { id: 'c3', key: '2026-12-03', time: '10:00', payee: 'AMAZON.COM', minor: -11484, fx: 'US$15.99 · 账单汇率 7.1820', method: '招行信用卡(8899)', cat: '其他' },
    { id: 'c4', key: '2026-12-01', time: '00:00', payee: '分期手续费', minor: -1200, method: '招行信用卡(8899)', cat: '其他' },
    { id: 'cs1', key: '2026-12-02', time: '08:00', payee: '还款', minor: 180000, method: '招行信用卡(8899)', skip: '还款是转账 · 由储蓄卡一侧记录，避免重复' }
  ];
  const SOURCES = {
    alipay: { title: '支付宝账单 · 12月1日—5日', file: 'alipay_202612.csv', rows: RAW },
    wechat: { title: '微信支付账单 · 12月1日—5日', file: '微信支付账单_202612.xlsx', rows: WECHAT },
    cmb: { title: '招行信用卡账单 · 12月', file: '招商银行信用卡对账单.txt', rows: CMBCARD }
  };
  let draft = null;

  // ---------- Draft model ----------
  const account = (r) => NW.accounts.find((a) => a.id === methods[r.method]?.account);
  function duplicateOf(r) {
    const a = account(r); if (!a) return null;
    const day = NW.days.find((d) => d.key === r.key);
    return day?.records.find((x) => x.kind === 'money' && x.minor === r.minor && x.note.split(' · ')[0] === a.name && !x.imported) || null;
  }
  // Extension importers contribute sources: their script parses the picked file into the same rows.
  const extSource = (src) => (typeof NXP !== 'undefined' ? NXP.importers().find((x) => x.src === src) : null);
  function start(src = 'alipay') {
    if (draft && draft.status === 'review') return draft.src === src;  // one import at a time
    const X = extSource(src);
    if (X && !methods[X.method.name]) methods[X.method.name] = { account: null, wallet: X.method.wallet, type: X.method.type, icon: X.method.icon };
    const S = X ? { title: X.docTitle, file: X.file, rows: X.parse(), by: X.ext } : SOURCES[src];
    draft = { status: 'review', src, by: S.by, title: S.title, file: S.file, filter: 'all', rows: S.rows.map((r) => ({ ...r })), imported: [] };
    draft.rows.forEach((r) => { r.dup = !r.skip && !!duplicateOf(r); r.selected = !r.skip && !r.dup && !r.ambiguous; });
    return true;
  }
  const unmapped = (r) => !r.skip && !methods[r.method]?.account;
  const state = (r) => (r.skip ? 'skipped' : r.dup ? 'dup' : r.ambiguous || unmapped(r) ? 'pending' : 'new');
  const selectable = (r) => !r.skip;
  const blockers = () => draft.rows.filter((r) => r.selected && (unmapped(r) || r.ambiguous));
  const counts = () => { const c = { all: draft.rows.length, pending: 0, dup: 0, skipped: 0 }; draft.rows.forEach((r) => { const s = state(r); if (c[s] !== undefined) c[s] += 1; }); return c; };
  const totals = () => draft.rows.filter((r) => r.selected).reduce((t, r) => { if (r.minor < 0) t.spend -= r.minor; else t.income += r.minor; t.n += 1; return t; }, { spend: 0, income: 0, n: 0 });

  // ---------- Review page ----------
  function rowView(r) {
    const s = state(r), a = account(r), dup = r.dup ? duplicateOf(r) : null;
    const tag = s === 'skipped' ? `<em class="tag">跳过</em>` : s === 'dup' ? '<em class="tag warn">疑似重复</em>' : r.ambiguous ? '<em class="tag warn">需确认类型</em>' : unmapped(r) ? '<em class="tag warn">待映射</em>' : '';
    const sub = s === 'skipped' ? r.skip : s === 'dup' ? `与已有「${dup?.title}」${DAYS[r.key]} ${dup?.time} 相同` : `${DAYS[r.key] || ''} ${r.time} · ${r.method}${a ? ` → ${a.name}` : ''} · ${r.ambiguous ? '支出还是转账？' : r.fx ? r.fx : r.cat}`;
    return `<div class="imp-row ${s}"><button class="imp-check" role="checkbox" aria-checked="${!!r.selected}" aria-label="选择${r.payee}" data-imp="toggle" data-id="${r.id}" ${selectable(r) ? '' : 'aria-disabled="true"'}>${r.selected ? icon('check') : ''}</button>
      <button class="imp-main" data-imp="row" data-id="${r.id}" ${s === 'skipped' ? 'aria-disabled="true"' : ''}><span class="row-main"><span class="row-title">${r.payee}${tag}</span><span class="row-sub">${sub}</span></span><span class="row-value number ${r.minor > 0 ? 'gain' : ''}">${s === 'skipped' && !r.minor ? '—' : money(r.minor, true)}</span></button></div>`;
  }
  function body() {
    if (!draft) return C.note('没有进行中的导入。');
    const T = NDUI.T, c = counts(), t = totals();
    if (draft.status === 'imported') return `${T.hero({ ic: 'check', title: '已导入', sub: `${draft.file}`, figure: `<i class="state-dot gain"></i><span>${draft.imported.length} 条已写入</span>`, figureClass: 'is-status', line: `支出 ${money(draft.spend)} · 收入 ${money(draft.income)}` })}
      ${C.note('疑似重复与跳过的行没有写入。')}<div class="sheet-actions"><button class="ghost-button" data-imp="undo">${icon('undo')}撤销这次导入</button><button class="solid-button" data-set="back">完成</button></div>`;
    const methodRows = Object.entries(methods).filter(([m]) => draft.rows.some((r) => r.method === m && !r.skip)).map(([m, v]) => {
      const a = NW.accounts.find((x) => x.id === v.account);
      if (a) return C.row({ ic: v.liability ? 'card' : 'wallet', title: m, sub: v.remembered ? '已记住' : '已映射', value: `→ ${a.name}` });
      const options = NW.accounts.filter((x) => !x.archived && (v.liability ? x.minor < 0 || /信用|花呗|负债/.test(x.type) : x.minor >= 0)).map((x) => `<button data-imp="map" data-m="${m}" data-v="${x.id}">${x.name}</button>`).join('');
      return `<div class="imp-map">${C.row({ ic: v.liability ? 'card' : 'wallet', title: m, sub: v.liability ? '消费信贷 · 记为负债' : '自有账户', value: '<span class="warn">待映射</span>' })}<div class="choice-chips">${options}<button data-imp="map-new" data-m="${m}">${icon('plus')}新建「${v.wallet || m}」</button></div></div>`;
    });
    const filters = [['all', `全部 ${c.all}`], ['pending', `待处理 ${c.pending}`], ['dup', `疑似重复 ${c.dup}`], ['skipped', `跳过 ${c.skipped}`]];
    const shown = draft.rows.filter((r) => draft.filter === 'all' || state(r) === draft.filter);
    const block = blockers(), reason = block.length ? (block.some(unmapped) ? `先映射付款方式「${[...new Set(block.filter(unmapped).map((r) => r.method))].join('、')}」` : `先确认「${block.find((r) => r.ambiguous).payee}」的类型`) : '';
    return `${T.hero({ ic: 'file', title: draft.title, sub: `${draft.file} · ${draft.rows.length} 行${draft.by ? ` · 由扩展「${NX.ext(draft.by).name}」解析` : ''}`, figure: `<i class="state-dot warn"></i><span>待确认 · 已选 ${t.n} 条</span>`, figureClass: 'is-status', line: '确认前不会写入；离开页面后草稿仍保留' })}
      ${C.section('付款方式')}${C.list(methodRows.filter((x) => !x.startsWith('<div class="imp-map">')))}${methodRows.filter((x) => x.startsWith('<div class="imp-map">')).join('')}
      ${C.section('交易')}<div class="filters imp-filters" role="group" aria-label="筛选">${filters.map(([id, l]) => `<button class="${draft.filter === id ? 'selected' : ''}" aria-pressed="${draft.filter === id}" data-imp="filter" data-v="${id}">${l}</button>`).join('')}</div>
      <div class="detail-group imp-list">${shown.map(rowView).join('') || C.note('当前筛选下没有记录。')}</div>
      ${C.note('疑似重复：同一自有账户一天内的相同金额。默认不选，可以逐条确认后再选。')}
      <div class="imp-bar"><div><b class="number">已选 ${t.n} 条</b><span class="number">支出 ${money(t.spend)} · 收入 ${money(t.income)}</span>${reason ? `<span class="warn">${reason}</span>` : ''}</div>
        <button class="ghost-button quiet" data-imp="discard">放弃</button><button class="solid-button" data-imp="confirm" ${t.n && !block.length ? '' : 'aria-disabled="true"'}>导入 ${t.n} 条</button></div>`;
  }
  const refresh = (phone) => NSUI.refreshPages(phone);
  // Opens the review; a different source while a draft is open asks to finish that one first.
  function open(phone, src) { if (src && !start(src)) { host().toast(phone, `先完成或放弃当前的导入（${draft.title}）`); return; } if (!src) start(); NSUI.openDetail(phone, 'import', '导入账单', body); }

  // ---------- Row edit ----------
  function rowSheet(phone, r) {
    const dup = r.dup ? duplicateOf(r) : null, a = account(r);
    const facts = C.kvList([['日期', `${DAYS[r.key]} ${r.time}`], ['金额', money(r.minor, true)], ['付款方式', `${r.method}${a ? ` → ${a.name}` : '（待映射）'}`]]);
    const dupBlock = dup ? `${C.section('已有的记录')}${C.kvList([['名称', dup.title], ['时间', `${DAYS[r.key]} ${dup.time}`], ['账户 · 分类', dup.note]])}${C.note('同一自有账户、同一天、相同金额。确认不是同一笔后再导入。')}` : '';
    const type = r.ambiguous ? `${C.section('这笔是')}<div class="choice-chips">${[['expense', '支出 · 住房'], ['transfer', '转账到自己的账户']].map(([v, l]) => `<button data-imp="type" data-id="${r.id}" data-v="${v}">${l}</button>`).join('')}</div>` : '';
    const cats = !r.ambiguous && r.minor < 0 ? `${C.section('分类')}<div class="choice-chips">${CATS.map((c) => `<button class="${c === r.cat ? 'selected' : ''}" data-imp="cat" data-id="${r.id}" data-v="${c}">${c}</button>`).join('')}</div>${C.note('同一商户的分类会被记住，用于以后的导入。')}` : '';
    const actions = dup ? `<div class="sheet-actions"><button class="ghost-button quiet" data-imp="keep-skip" data-id="${r.id}">保持不导入</button><button class="tonal-button" data-imp="import-anyway" data-id="${r.id}">仍然导入</button></div>` : '<div class="sheet-actions single"><button class="ghost-button" data-action="close-sheet">完成</button></div>';
    host().sheet(phone, r.payee, `${facts}${dupBlock}${type}${cats}${actions}`);
  }

  // ---------- Commit and undo ----------
  function commit(phone) {
    const rows = draft.rows.filter((r) => r.selected && !r.skip), t = totals();
    NDUI.write(() => rows.forEach((r) => {
      let day = NW.days.find((d) => d.key === r.key);
      if (!day) { day = { key: r.key, label: DAYS[r.key], weekday: WEEK[r.key] || '', records: [] }; NW.days.push(day); NW.days.sort((x, y) => y.key.localeCompare(x.key)); }
      const a = account(r), id = `imp-${r.id}`;
      day.records.push({ id, kind: 'money', title: r.payee, time: r.time, note: `${a.name} · ${r.minor > 0 ? '收入' : r.cat}`, minor: r.minor, icon: 'wallet', source: '账单导入', imported: true });
      a.minor += r.minor;
      draft.imported.push({ id, key: r.key });
    }));
    Object.assign(draft, { status: 'imported', spend: t.spend, income: t.income });
    if (typeof NXP !== 'undefined') NXP.hook('import.committed', rows.map((r) => ({ payee: r.payee, minor: r.minor, accountId: account(r)?.id })));
  }
  function undo() {
    NDUI.write(() => draft.imported.forEach(({ id, key }) => {
      const day = NW.days.find((d) => d.key === key), i = day?.records.findIndex((x) => x.id === id) ?? -1; if (i < 0) return;
      const r = day.records[i], a = NW.accounts.find((x) => x.name === r.note.split(' · ')[0]); if (a) a.minor -= r.minor; day.records.splice(i, 1);
    }));
    draft = null;
  }
  function pinned() {
    if (!draft || draft.status !== 'review') return '';
    return `<section class="pinned-drafts imp-pinned" aria-label="导入草稿"><div class="pinned-head"><h3>导入草稿</h3><span>确认前不会写入</span></div>${C.row({ ic: 'file', title: draft.title, sub: `已选 ${totals().n} 条 · ${counts().pending} 条待处理`, attrs: 'data-imp="open"' })}</section>`;
  }

  function click(phone, b) {
    const d = b.dataset, h = host(), r = d.id ? draft?.rows.find((x) => x.id === d.id) : null;
    switch (d.imp) {
      case 'start': h.sheet(phone, '导入账单', `${C.notice('file', '用系统文件选择器选取账单文件。PDF 不解析。')}${C.list([C.row({ ic: 'wallet', title: '支付宝账单', sub: 'CSV · 演示 alipay_202612.csv', attrs: 'data-imp="pick" data-src="alipay"' }), C.row({ ic: 'chat', title: '微信支付账单', sub: 'XLSX · 演示 微信支付账单_202612.xlsx', attrs: 'data-imp="pick" data-src="wechat"' }), C.row({ ic: 'card', title: '招商银行信用卡账单', sub: '账单文本 · 演示 对账单.txt', attrs: 'data-imp="pick" data-src="cmb"' }), ...(typeof NXP !== 'undefined' ? NXP.importers().map((x) => C.row({ ic: 'puzzle', title: x.title, sub: x.sub, attrs: `data-imp="pick" data-src="${x.src}"` })) : [])])}`); break;
      case 'pick': h.closeSheet(phone.querySelector('.sheet-backdrop'), () => open(phone, d.src || 'alipay')); break;
      case 'open': open(phone); break;
      case 'filter': draft.filter = d.v; refresh(phone); break;
      case 'toggle': if (!r || r.skip) break; if (r.dup && !r.selected) { rowSheet(phone, r); break; } r.selected = !r.selected; refresh(phone); break;
      case 'row': if (r && !r.skip) rowSheet(phone, r); break;
      case 'map': methods[d.m].account = d.v; refresh(phone); h.toast(phone, `已记住 · ${d.m} → ${NW.accounts.find((a) => a.id === d.v).name}`); break;
      case 'map-new': {
        const v = methods[d.m], name = v.wallet || d.m, acc = v.liability ? { id: `acct-${Date.now()}`, name, type: '消费信贷 · 负债', icon: 'card', minor: 0 } : { id: `acct-${Date.now()}`, name, type: v.type || '数字钱包', icon: v.icon || 'wallet', minor: 0 };
        NW.accounts.push(acc); v.account = acc.id; NSUI.refreshAll(phone); h.toast(phone, `已新建${v.liability ? '负债' : ''}账户「${name}」并记住映射`); break;
      }
      case 'type': {
        r.ambiguous = false;
        // A transfer needs both own accounts; it is skipped here and recorded from the receiving account's statement.
        if (d.v === 'transfer') { r.skip = '转账到自己的账户 · 由收款账户的账单记录'; r.selected = false; } else { r.cat = '住房'; r.selected = true; }
        h.closeSheet(phone.querySelector('.sheet-backdrop'), () => refresh(phone)); break;
      }
      case 'cat': r.cat = d.v; b.parentElement.querySelectorAll('button').forEach((x) => x.classList.toggle('selected', x === b)); refresh(phone); break;
      case 'import-anyway': r.selected = true; h.closeSheet(phone.querySelector('.sheet-backdrop'), () => refresh(phone)); break;
      case 'keep-skip': r.selected = false; h.closeSheet(phone.querySelector('.sheet-backdrop'), () => refresh(phone)); break;
      case 'confirm': {
        if (b.getAttribute('aria-disabled') === 'true') { const block = blockers(); h.toast(phone, block.length ? '还有需要处理的行' : '没有选中的记录'); break; }
        const t = totals(), outside = draft.rows.filter((x) => x.selected && draft.filter !== 'all' && state(x) !== draft.filter).length;
        h.sheet(phone, `导入 ${t.n} 条？`, `${C.kvList([['支出', money(t.spend)], ['收入', money(t.income)], ['写入账户', [...new Set(draft.rows.filter((x) => x.selected).map((x) => account(x)?.name))].join('、')]])}${outside ? C.notice('info', `包括当前筛选以外的 ${outside} 条已选记录。`, 'warn') : ''}${C.note('导入后可以撤销整批。')}<div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button" data-imp="commit">导入</button></div>`);
        break;
      }
      case 'commit': h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { commit(phone); NSUI.refreshAll(phone); h.toast(phone, `已导入 ${draft.imported.length} 条`); }); break;
      case 'undo': undo(); NSUI.refreshAll(phone); h.toast(phone, '已撤销这次导入'); NSUI.back(phone); break;
      case 'discard': h.sheet(phone, '放弃这次导入？', `${C.notice('info', '尚未写入任何交易；草稿与选择会被删除。付款方式的映射会保留。')}<div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">继续核对</button><button class="solid-button danger-solid" data-imp="discard-ok">放弃</button></div>`); break;
      case 'discard-ok': draft = null; h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { NSUI.back(phone); setTimeout(() => NSUI.refreshAll(phone), 280); }); break;
      default: break;
    }
  }
  // Deactivating an account releases the payment methods remembered for it (they can be mapped again).
  const release = (id) => Object.values(methods).forEach((m) => { if (m.account === id) { m.account = null; m.remembered = false; } });
  return { click, open, pinned, release, hasDraft: () => !!draft && draft.status === 'review' };
})();
