// Asset allocation (prototype; Product Scope "allocation ribbon" with By type / By currency breakdown).
// Positive convertible assets only: liabilities are reported beside the figure and deducted from net
// worth, never drawn as a share. The Assets page shows a segmented capsule bar with a ranked legend;
// the breakdown page adds a Sankey from type or currency to the accounts and holdings behind it.
// No targets, deviations or rebalancing (retired features).
const NAL = (() => {
  'use strict';
  const host = () => window.__nv;
  const CUR = { CNY: '人民币', USD: '美元', HKD: '港元' };
  const AXES = [['type', '按类型'], ['currency', '按币种']];

  // ---------- Model ----------
  const typeOf = (h) => h.assetClass || (h.unpriced ? '其他' : NV.curOf(h) === 'HKD' ? '港股' : NV.curOf(h) === 'USD' ? '美股' : /纳指|标普|海外|QDII/.test(h.name) ? '海外指数' : 'A股基金');
  function items() {
    const acc = NW.accounts.filter((a) => a.minor > 0).map((a) => ({ key: `a-${a.id}`, name: a.name, minor: NV.accountCny(a), type: '现金与账户', cur: NV.curOf(a), attrs: `data-account="${a.id}"` }));
    const hold = NW.holdings.map((h) => ({ key: `h-${h.id}`, name: h.name, minor: NV.holdingCny(h), type: typeOf(h), cur: NV.curOf(h), attrs: `data-holding="${h.id}"` })).filter((x) => x.minor > 0);
    return [...acc, ...hold];
  }
  // Shares to one decimal that add up to exactly 100.0 (largest remainder).
  function shares(values) {
    const total = values.reduce((s, v) => s + v, 0) || 1, raw = values.map((v) => (v * 1000) / total), base = raw.map(Math.floor);
    let left = 1000 - base.reduce((s, v) => s + v, 0);
    raw.map((v, i) => [v - base[i], i]).sort((a, b) => b[0] - a[0]).forEach(([, i]) => { if (left > 0) { base[i] += 1; left -= 1; } });
    return base.map((v) => `${(v / 10).toFixed(1)}%`);
  }
  // Buckets for an axis, largest first; more than four merge the tail into 其他.
  function buckets(axis) {
    const map = new Map();
    items().forEach((it) => { const id = axis === 'type' ? it.type : it.cur, label = axis === 'type' ? it.type : CUR[it.cur] || it.cur; if (!map.has(id)) map.set(id, { key: `b-${id}`, label, minor: 0, members: [] }); const b = map.get(id); b.minor += it.minor; b.members.push(it); });
    let list = [...map.values()].sort((a, b) => b.minor - a.minor);
    if (list.length > 4) { const tail = list.slice(3); list = [...list.slice(0, 3), { key: 'b-other', label: '其他', minor: tail.reduce((s, b) => s + b.minor, 0), members: tail.flatMap((b) => b.members) }]; }
    list.forEach((b) => b.members.sort((x, y) => y.minor - x.minor));
    const pct = shares(list.map((b) => b.minor));
    return list.map((b, i) => ({ ...b, tone: i + 1, pct: pct[i] }));
  }
  const totals = () => {
    const positive = items().reduce((s, x) => s + x.minor, 0), debt = -NW.accounts.filter((a) => a.minor < 0).reduce((s, a) => s + NV.accountCny(a), 0);
    return { positive, debt };
  };
  // Scope: the ribbon appears once two or more types or currencies exist.
  const visible = () => buckets('type').length > 1 || buckets('currency').length > 1;
  const axisOf = (state) => state.allocAxis || 'type';

  // ---------- Pieces ----------
  const axisToggle = (state) => `<div class="alloc-axis" role="group" aria-label="分配维度">${AXES.map(([v, l]) => `<button class="${axisOf(state) === v ? 'selected' : ''}" aria-pressed="${axisOf(state) === v}" data-al="axis" data-v="${v}">${l}</button>`).join('')}</div>`;
  function bar(list, attrs = '') {
    const label = list.map((b) => `${b.label} ${b.pct}`).join('，');
    const sem = attrs ? `aria-label="查看资产分配明细：${label}"` : `role="img" aria-label="资产分配：${label}"`;
    return `<${attrs ? 'button' : 'div'} class="alloc-bar" ${attrs} ${sem}>${list.map((b) => `<span class="tone-${b.tone}" style="flex:${b.minor}"></span>`).join('')}</${attrs ? 'button' : 'div'}>`;
  }
  const legend = (list, focus) => `<div class="alloc-legend">${list.map((b) => `<button class="alloc-key${focus === b.key ? ' on' : focus ? ' dim' : ''}" data-al="focus" data-key="${b.key}"><i class="tone-${b.tone}"></i><span class="alloc-name">${b.label}</span><b class="number">${b.pct}</b><span class="alloc-amt number">${NV.money(b.minor)}</span></button>`).join('')}</div>`;
  const single = (list, axis) => (list.length === 1 ? `<p class="alloc-note">${axis === 'currency' ? `全部为${list[0].label}资产；添加港元或美元持仓后会按币种拆分。` : `全部为${list[0].label}。`}</p>` : '');

  // Assets page module: replaces the two-tone ribbon; tapping the bar or a key opens the breakdown.
  function module(state) {
    const t = totals();
    const foot = `<p class="alloc-foot"><span>总资产 <b class="number">${NV.money(t.positive)}</b></span><span>负债 <b class="number">${NV.money(t.debt)}</b></span></p>`;
    if (!visible()) return `<section class="alloc">${foot}</section>`;
    const axis = axisOf(state), list = buckets(axis);
    return `<section class="alloc" aria-label="资产分配"><div class="alloc-head"><h4>资产分配</h4>${axisToggle(state)}</div>
      ${bar(list, 'data-al="open"')}${legend(list).replaceAll('data-al="focus"', 'data-al="open"')}${single(list, axis)}${foot}</section>`;
  }

  // ---------- Breakdown page ----------
  function sankey(state) {
    const list = buckets(axisOf(state)), all = list.reduce((s, b) => s + b.members.length, 0), collapse = all > 6 && !state.allocAll;
    const right = [], links = [];
    list.forEach((b, bi) => {
      let members = b.members;
      if (collapse && members.length > 3) { const rest = members.slice(2); members = [...members.slice(0, 2), { key: `${b.key}-rest`, name: `其他 ${rest.length} 项`, minor: rest.reduce((s, x) => s + x.minor, 0), attrs: 'data-al="expand"' }]; }
      members.forEach((m) => { links.push({ s: [0, bi], t: [1, right.length], v: m.minor, tone: b.tone }); right.push({ key: m.key, label: m.name, sub: NV.money(m.minor), value: m.minor, tone: b.tone, attrs: m.attrs }); });
    });
    const left = list.map((b) => ({ key: b.key, label: b.label, sub: b.pct, value: b.minor, tone: b.tone, attrs: `data-al="focus" data-key="${b.key}" aria-pressed="${state.allocFocus === b.key}"` }));
    return NSK.render({ cols: [{ x: 0.34, side: 'left', nodes: left }, { x: 0.6, side: 'right', nodes: right }], links, focus: state.allocFocus, valueHeight: 240, aria: `资产分配明细，${axisOf(state) === 'type' ? '按类型' : '按币种'}` });
  }
  function body(phone) {
    const state = host().stateFor(phone), t = totals(), axis = axisOf(state), list = buckets(axis);
    if (state.allocFocus && !list.some((b) => b.key === state.allocFocus)) state.allocFocus = null;
    return `${NDUI.T.hero({ ic: 'assets', title: '正资产', sub: '账户与持仓 · 外币按当前汇率折算', figure: `<span class="money">${NV.moneyMarkup(t.positive)}</span>` })}
      <div class="alloc-page">${axisToggle(state)}${bar(list)}${legend(list, state.allocFocus)}${single(list, axis)}
      ${C.section('构成')}${sankey(state)}
      ${C.note(`点一个${axis === 'type' ? '类型' : '币种'}突出它的去向，点账户或持仓查看详情。百分比只计正资产；负债 ${NV.money(t.debt)} 在净资产中扣除。`)}</div>`;
  }
  function open(phone) { const s = host().stateFor(phone); s.allocFocus = null; NSUI.openDetail(phone, 'alloc', '资产分配', () => body(phone)); }

  function click(phone, b) {
    const d = b.dataset, s = host().stateFor(phone), inPage = !!b.closest('.sub-page');
    switch (d.al) {
      case 'axis': s.allocAxis = d.v; s.allocFocus = null; if (inPage) NSUI.refreshPages(phone); else host().refresh(); break;
      case 'open': open(phone); break;
      case 'focus': s.allocFocus = s.allocFocus === d.key ? null : d.key; NSUI.refreshPages(phone); break;
      case 'expand': s.allocAll = true; NSUI.refreshPages(phone); break;
      default: break;
    }
  }
  return { module, open, click, buckets, totals };
})();
