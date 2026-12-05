// Extension platform layer (prototype): host API v1 and the new contribution types.
//   Host API v1 — a per-extension facade; every call is checked against that extension's grants:
//     query (read-only, date-bounded), facts (publish), storage (namespaced), hooks (foreground only).
//   Contributions — importer (statement formats into the existing review), fact provider (facts the
//     Review reading may cite, with provenance), suggestion cards (Today, dismissible), object detail
//     sections (account pages), and a hook after an import is committed (suggests, never writes).
// Extensions never write business data: importers produce review drafts, hooks produce suggestions.
const NXP = (() => {
  'use strict';
  const D = NXData, API = '1.0';
  const store = { subs: { dismissed: {}, hookSeen: {} } };

  // ---------- Host API v1 ----------
  function api(id) {
    const ok = (perm) => NX.active(id) && NX.granted(id, perm);
    return {
      version: API,
      can: ok,
      query: { transactions: ({ days = 90 } = {}) => (ok('read-finance') ? NW.days.flatMap((d) => d.records.filter((r) => r.kind === 'money').map((r) => ({ day: d.key, payee: r.title, minor: r.minor, account: r.note.split(' · ')[0] }))) : null) },
      storage: { get: (k) => store[id]?.[k], set: (k, v) => { (store[id] = store[id] || {})[k] = v; } },
      publishes: () => ok('publish-facts')
    };
  }
  const acctName = (id) => NW.accounts.find((a) => a.id === id)?.name || '—';
  const until = (day) => (day >= 5 ? day - 5 : day + 31 - 5);  // demo calendar: today is 12月5日
  const cfg = () => NX.ext('subs')?.settings || { leadDays: 3 };

  // ---------- Subscription tracker (script; pure over its storage and the host API) ----------
  const subsScript = {
    facts(a) {
      if (!a.can('read-finance') || !a.publishes()) return {};
      const total = D.subs.reduce((s, x) => s + x.minor, 0), next = D.subs.slice().sort((x, y) => until(x.day) - until(y.day))[0];
      const by = `扩展「订阅追踪」v${NX.ext('subs').version} · 只读交易`;
      return {
        'ext:subs.monthly': { label: '订阅每月合计', v: NV.money(total), src: [D.subs.map((x) => `${x.name} ${NV.money(x.minor)}`).join(' + '), `= ${NV.money(total)}`], by },
        'ext:subs.next': { label: '下次续费', v: `${next.name} · ${until(next.day)} 天后`, src: [`${next.name} 每月 ${next.day} 日 · ${NV.money(next.minor)} · ${acctName(next.account)}`], by }
      };
    },
    suggestions(a) {
      if (!a.can('read-finance')) return [];
      const out = D.subs.filter((x) => until(x.day) <= cfg().leadDays && !store.subs.dismissed[x.id]).map((x) => ({ key: x.id, title: `${x.name} ${until(x.day)} 天后续费`, sub: `${NV.money(x.minor)} · ${acctName(x.account)}`, actions: [['sub-dismiss', '知道了', x.id]] }));
      Object.entries(store.subs.hookSeen).forEach(([sid, h]) => { if (h.open) out.push({ key: `hook-${sid}`, title: `${h.name} 换了扣款账户？`, sub: `账单里用「${h.to}」支付，订阅里记的是「${h.from}」`, actions: [['sub-hook-ignore', '忽略', sid], ['sub-hook-apply', '更新', sid]] }); });
      return out;
    },
    accountSection(a, accountId) {
      if (!a.can('read-finance')) return null;
      const mine = D.subs.filter((x) => x.account === accountId); if (!mine.length) return null;
      return { type: 'card', title: '订阅扣款', by: '订阅追踪', children: [{ type: 'list', items: mine.map((x) => ({ title: x.name, sub: `每月 ${x.day} 日`, value: NV.money(x.minor) })) }, { type: 'text', tone: 'muted', text: `每月合计 ${NV.money(mine.reduce((s, x) => s + x.minor, 0))}` }] };
    },
    settingsView() {
      const max = Math.max(...D.subs.map((x) => x.minor));
      return { type: 'stack', children: [
        { type: 'bars', items: D.subs.slice().sort((x, y) => y.minor - x.minor).map((x) => ({ label: x.name, value: x.minor, max, display: NV.money(x.minor) })) },
        { type: 'choice', label: '提前提醒', ext: 'subs', key: 'leadDays', value: cfg().leadDays, options: [[1, '1 天'], [3, '3 天'], [7, '7 天']] }
      ] };
    },
    // Hook: after an import is committed. Only produces a suggestion card.
    importCommitted(a, rows) {
      if (!a.can('read-finance')) return;
      rows.forEach((r) => { const sub = D.subs.find((x) => x.name === r.payee); if (sub && r.accountId && sub.account !== r.accountId && !store.subs.hookSeen[sub.id]) store.subs.hookSeen[sub.id] = { open: true, name: sub.name, from: acctName(sub.account), to: acctName(r.accountId), toId: r.accountId }; });
    }
  };

  // ---------- CCB importer (script: picked CSV → rows for the existing review) ----------
  const ccbScript = {
    parse() {
      return [
        { id: 'b1', key: '2026-12-01', time: '09:00', payee: '工资', minor: 1200000, method: '建设银行储蓄卡(0457)', cat: '收入' },
        { id: 'b2', key: '2026-12-02', time: '10:15', payee: '物业费', minor: -32000, method: '建设银行储蓄卡(0457)', cat: '住房' },
        { id: 'b3', key: '2026-12-03', time: '20:40', payee: '水电燃气', minor: -18640, method: '建设银行储蓄卡(0457)', cat: '住房' },
        { id: 'b4', key: '2026-12-04', time: '18:05', payee: '中石化加油', minor: -30000, method: '建设银行储蓄卡(0457)', cat: '交通' },
        { id: 'b5', key: '2026-12-05', time: '00:10', payee: '结息', minor: 312, method: '建设银行储蓄卡(0457)', cat: '收入' },
        { id: 'bs1', key: '2026-12-03', time: '11:00', payee: '冲正', minor: 0, method: '建设银行储蓄卡(0457)', skip: '冲正行 · 与原交易抵消，不导入' }
      ];
    }
  };

  // ---------- Host side of each contribution ----------
  const facts = () => (NX.active('subs') ? subsScript.facts(api('subs')) : {});
  const importers = () => (NX.active('ccb') ? [{ src: 'ext-ccb', ext: 'ccb', title: '建设银行储蓄卡 CSV', sub: '由扩展「建设银行导入」解析', file: '建设银行交易明细.csv', docTitle: '建设银行储蓄卡 · 12月1日—5日', method: { name: '建设银行储蓄卡(0457)', wallet: '建设银行储蓄卡', type: '银行账户', icon: 'bank' }, parse: () => ccbScript.parse(api('ccb')) }] : []);
  function suggestions() {
    if (!NX.active('subs')) return '';
    const items = subsScript.suggestions(api('subs')); if (!items.length) return '';
    return items.map((s) => `<section class="ext-suggest" aria-label="扩展建议"><div class="ext-suggest-main">${icon('history')}<span class="row-main"><span class="row-title">${s.title}</span><span class="row-sub">${s.sub}</span></span><em class="ext-badge">订阅追踪</em></div>
      <div class="ext-suggest-actions">${s.actions.map(([a, l, id], i) => `<button class="${i === s.actions.length - 1 && s.actions.length > 1 ? 'tonal-button' : 'ghost-button quiet'}" data-ext="${a}" data-id="${id}">${l}</button>`).join('')}</div></section>`).join('');
  }
  function accountSection(accountId) {
    if (!NX.active('subs')) return '';
    const v = subsScript.accountSection(api('subs'), accountId);
    return v ? `<div class="ext-mounted ext-detail-section">${NX.view(v)}</div>` : '';
  }
  const settingsView = (id) => (id === 'subs' ? NX.view(subsScript.settingsView()) : '');
  const hook = (name, payload) => { if (name === 'import.committed' && NX.active('subs')) { subsScript.importCommitted(api('subs'), payload); NX.audit('subs', `导入后检查 · ${payload.length} 笔 · 只产生建议`); } };

  function click(phone, b) {
    const d = b.dataset, h = window.__nv;
    switch (d.ext) {
      case 'sub-dismiss': store.subs.dismissed[d.id] = true; NX.audit('subs', `续费提醒已知 · ${D.subs.find((x) => x.id === d.id).name}`); h.refresh(); break;
      case 'sub-hook-ignore': store.subs.hookSeen[d.id].open = false; h.refresh(); break;
      case 'sub-hook-apply': { const x = store.subs.hookSeen[d.id], s = D.subs.find((y) => y.id === d.id); s.account = x.toId; x.open = false; NX.audit('subs', `你确认更新扣款账户 · ${s.name} → ${x.to}（只改扩展自己的数据）`); NSUI.refreshAll(phone); h.toast(phone, `已更新 · ${s.name} 记在「${x.to}」`); break; }
      case 'setting': { const e = NX.ext(d.id); e.settings[d.key] = Number(d.v); NX.audit(d.id, `设置 · ${d.key} = ${d.v}`); NSUI.refreshAll(phone); break; }
      default: return false;
    }
    return true;
  }
  return { api, facts, importers, suggestions, accountSection, settingsView, hook, click, API };
})();
