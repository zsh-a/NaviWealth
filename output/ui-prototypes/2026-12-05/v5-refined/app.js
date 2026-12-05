// V5 page rendering. Interaction wiring lives in interact.js.
const NV = (() => {
  'use strict';
  const titles = { today: '今日', records: '记录', assets: '资产', review: '回顾' };
  const captions = { today: '摄入与支出，续费提醒来自扩展', records: '时间线与待确认草稿，账单可一次导入', assets: '净资产、资产分配与账户持仓', review: 'AI 解读本期，数字来自账本可追问' };
  const shared = { confirmed: new Set(), dismissed: new Set() };

  const fmtInt = (n) => Math.round(n).toLocaleString('en-US');
  const money = (minor, sign = false) => {
    const abs = Math.abs(minor), whole = Math.floor(abs / 100).toLocaleString('en-US'), dec = String(abs % 100).padStart(2, '0');
    return `${minor < 0 ? '−' : sign && minor > 0 ? '+' : ''}¥${whole}.${dec}`;
  };
  const moneyMarkup = (minor, sign = false) => { const [a, b] = money(minor, sign).split('.'); return `${a}<span class="decimal">.${b}</span>`; };
  const price4 = (u) => `¥${Math.floor(u / 10000)}.${String(u % 10000).padStart(4, '0')}`;
  const pct = (num, den, sign = true) => { const v = num / den * 100; return `${sign && v > 0 ? '+' : v < 0 ? '−' : ''}${Math.abs(v).toFixed(1)}%`; };
  const tone = (minor) => (minor > 0 ? 'gain' : minor < 0 ? 'loss' : '');
  const detailRow = (label, value, cls = '') => `<div class="detail-row"><span>${label}</span><span class="number ${cls}">${value}</span></div>`;

  const pendingDrafts = () => NW.drafts.filter((d) => !shared.confirmed.has(d.id) && !shared.dismissed.has(d.id));
  const confirmedDrafts = () => NW.drafts.filter((d) => shared.confirmed.has(d.id)).map((d) => ({ ...d, confirmed: true }));
  function dayRecords(day) {
    const base = day.key === NW.today.key ? [...day.records, ...confirmedDrafts()] : [...day.records];
    const list = [...base, ...(typeof NX !== 'undefined' ? NX.eventsFor(day.key) : [])];
    return list.sort((a, b) => b.time.localeCompare(a.time));
  }
  const allRecords = () => NW.days.flatMap(dayRecords).concat(NW.drafts);
  function totals(records) {
    let spend = 0, income = 0, kcal = 0;
    records.forEach((r) => { if (r.kind === 'money') { if (r.minor < 0) spend -= r.minor; else income += r.minor; } if (r.kind === 'food') kcal += r.kcal; });
    return { spend, income, kcal };
  }
  const recordValue = (r) => (r.kind === 'money' ? money(r.minor, true) : r.kind === 'food' ? `${fmtInt(r.kcal)} kcal` : r.value);  // body and extension events carry a formatted value
  const valueClass = (r) => (r.kind === 'money' && r.minor > 0 ? 'gain' : '');

  function pageHeader(page) {
    let actions = '';
    if (page === 'today') actions = `<button class="icon-button" data-action="settings" aria-label="设置">${icon('settings')}</button>`;
    if (page === 'records') actions = `<button class="icon-button" data-action="calendar" aria-label="跳到日期">${icon('today')}</button>`;
    if (page === 'assets') actions = `<button class="icon-button" data-set="add" aria-label="添加账户、持仓或账单">${icon('plus')}</button>`;
    return `<header class="page-header"><h2>${titles[page]}</h2><div class="header-actions">${actions}</div></header>`;
  }

  // ---------- Today ----------
  function draftBanner() {
    const p = pendingDrafts();
    if (!p.length) return '';
    return `<button class="draft-banner" data-action="drafts"><span class="draft-banner-icon">${icon('camera')}</span><span class="row-main"><span class="row-title">${p.length} 条待确认</span><span class="row-sub">${p.map((d) => d.title).join('、')} · 确认后才会保存</span></span><span class="draft-banner-cta">检查${icon('chevron', 'chevron')}</span></button>`;
  }
  function todayPage() {
    const day = NW.days[0], recs = dayRecords(day), t = totals(recs), h = NW.health;
    const ratio = Math.min(t.kcal / h.goalKcal, 1), left = h.goalKcal - t.kcal;
    const meal = recs.find((r) => r.photo), moneyRows = recs.filter((r) => r.kind === 'money' || r.kind === 'event').slice(0, 4);
    if (typeof NST !== 'undefined' && NST.is('empty')) return NST.emptyToday(pageHeader('today'), `<p class="date-line">${NW.today.label}，${NW.today.weekday}</p>`);
    return `${pageHeader('today')}<p class="date-line">${NW.today.label}，${NW.today.weekday}</p>${typeof NST !== 'undefined' ? NST.bannerFor('today') : ''}${draftBanner()}${typeof NRV !== 'undefined' ? NRV.todayCard() : ''}${typeof NXP !== 'undefined' ? NXP.suggestions() : ''}
      <section class="today-summary" aria-label="今日摘要">
        <div class="primary-pair">
          <div><div class="eyeline">饮食摄入</div><div class="intake-number number">${fmtInt(t.kcal)}<span class="unit">kcal</span></div></div>
          <div class="spend-block"><div class="eyeline">今日支出</div><div class="spend-number money">${moneyMarkup(t.spend)}</div></div>
        </div>
        <div class="intake-goal"><div class="goal-track ${left < 0 ? 'over' : ''}" role="meter" aria-label="饮食摄入目标" aria-valuenow="${t.kcal}" aria-valuemin="0" aria-valuemax="${h.goalKcal}"><span style="width:${ratio * 100}%"></span></div>
          <div class="goal-labels"><button class="inline-edit" data-set="goal" aria-label="修改每日热量目标">目标 ${fmtInt(h.goalKcal)} kcal${icon('pencil')}</button><span class="${left < 0 ? 'warn' : ''}">${left < 0 ? `超出 ${fmtInt(-left)}` : `还余 ${fmtInt(left)}`} kcal</span></div></div>
        <div class="macro-line">${h.macros.map(([k, v]) => `<span>${k}<b>${v}</b></span>`).join('')}</div>
        ${typeof NST !== 'undefined' && NST.is('loading') ? NST.vitalsSkeleton() : `        <div class="body-grid">
          <div><div class="eyeline">体重</div><div class="number">${h.weight}<small>kg</small></div></div>
          <div><div class="eyeline">昨夜睡眠</div><div class="number">${h.sleep[0]}<small>时</small>${h.sleep[1]}<small>分</small></div></div>
          <div><div class="eyeline">身体电量</div><div class="number">${h.bodyBattery}</div></div>
          <div><div class="eyeline">活动消耗</div><div class="number">${fmtInt(h.burnedKcal)}<small>kcal</small></div></div>
        </div>
        <p class="garmin-note">${icon('watch')}Garmin · 截至 ${h.burnedAsOf}</p>`}
      </section>${typeof NX !== 'undefined' ? NX.mount('today.quick') : ''}
      <section class="foreground today-foreground"><div class="foreground-header"><h3>今天的记录</h3><button class="quiet-button" data-page="records">全部记录</button></div>
        ${meal ? `<button class="meal-feature" data-record="${meal.id}"><span class="food-photo" role="img" aria-label="${meal.note}，演示餐食照片"></span><span class="meal-copy"><span class="meal-time">${meal.time} · ${meal.title}</span><span class="meal-title">${meal.note}</span><span class="meal-calories number">${meal.kcal}<small>kcal</small></span></span>${icon('chevron', 'chevron')}</button>` : ''}
        ${moneyRows.map((r) => `<button class="record-row" data-record="${r.id}"><span class="row-icon">${icon(r.icon)}</span><span class="row-main"><span class="row-title">${r.title}${r.confirmed ? '<em class="tag">刚确认</em>' : ''}</span><span class="row-sub">${r.time} · ${r.note.split(' · ')[0]}</span></span><span class="row-value number ${valueClass(r)}">${recordValue(r)}</span></button>`).join('')}
        ${typeof NX !== 'undefined' ? NX.mount('today.card') : ''}
      </section>`;
  }

  // ---------- Records ----------
  function draftCard(d) {
    return `<article class="draft-card"><button class="draft-card-main" data-draft-review="${d.id}"><span class="row-icon">${icon(d.icon)}</span><span class="row-main"><span class="row-title">${d.title}</span><span class="row-sub">${d.time} · ${d.source} · ${d.note.split(' · ')[0]}</span></span><span class="row-value number">${recordValue(d)}</span></button>
      <div class="draft-actions"><button class="ghost-button quiet" data-draft-dismiss="${d.id}">放弃</button><button class="tonal-button" data-draft-review="${d.id}">检查并保存</button></div></article>`;
  }
  function timelineItem(r) {
    const tag = r.confirmed ? '<em class="tag">刚确认</em>' : '';
    if (r.photo) return `<article class="timeline-item"><div class="timeline-time number">${r.time}</div><div class="timeline-body"><div class="timeline-top"><span class="row-title">${r.title}</span></div><button class="timeline-meal" data-record="${r.id}"><div class="food-photo" role="img" aria-label="${r.note}"></div><div class="timeline-caption"><span>${r.note}</span><span class="number">${recordValue(r)}</span></div></button></div></article>`;
    return `<article class="timeline-item"><div class="timeline-time number">${r.time}</div><div class="timeline-body"><button class="timeline-top" data-record="${r.id}"><span class="row-title">${r.title}${tag}</span><span class="number ${valueClass(r)}">${recordValue(r)}</span></button><div class="row-sub">${r.note}</div></div></article>`;
  }
  function recordsPage(state) {
    if (typeof NST !== 'undefined' && NST.is('empty')) return NST.emptyRecords(pageHeader('records'));
    const p = pendingDrafts(), match = (r) => state.filter === 'all' || r.kind === state.filter;
    const pinned = p.filter(match);
    const groups = NW.days.map((day) => {
      const recs = dayRecords(day), t = totals(recs), shown = recs.filter(match);
      if (!shown.length) return '';
      const sum = [`支出 <b class="number">${money(t.spend)}</b>`, t.income ? `收入 <b class="number gain">${money(t.income)}</b>` : '', `摄入 <b class="number">${fmtInt(t.kcal)} kcal</b>`].filter(Boolean).join('<i></i>');
      return `<section class="day-group" aria-label="${day.label}"><header class="day-heading"><div><span class="records-day">${day.label}</span><small>${day.weekday}</small></div><div class="day-summary">${sum}</div></header><div class="timeline">${shown.map(timelineItem).join('')}</div></section>`;
    }).join('');
    return `${pageHeader('records')}${typeof NST !== 'undefined' ? NST.bannerFor('records') : ''}
      <div class="filters" role="group" aria-label="记录类型">${[['all', '全部'], ['money', '收支'], ['food', '饮食'], ['body', '身体'], ['event', '事件']].map(([id, label]) => `<button class="${state.filter === id ? 'selected' : ''}" data-filter="${id}" aria-pressed="${state.filter === id}">${label}</button>`).join('')}</div>
      ${typeof NIMP !== 'undefined' ? NIMP.pinned() : ''}
      ${pinned.length ? `<section class="pinned-drafts" aria-label="待确认"><div class="pinned-head"><h3>待确认 · ${pinned.length}</h3><span>识别结果确认后才写入</span></div>${pinned.map(draftCard).join('')}</section>` : ''}
      <div class="records-scroll">${groups || '<p class="filter-empty">最近三天没有此类记录。</p>'}<p class="timeline-end">更早的记录 · 继续向下加载</p></div>`;
  }

  // ---------- Assets ----------
  // Prices are 1/10000 yuan; values round half-up to whole fen so money stays integral after trades.
  const holdingValue = (h) => Math.round(h.qty * h.price / 100);
  const holdingPnl = (h) => Math.round((h.price - h.cost) * h.qty / 100);
  // Currency: holdings and accounts keep native amounts; totals convert to CNY at the dated reference
  // rate (1/10000 units, as on the Prices and rates page), rounding half-up to whole fen.
  const FX = { CNY: 10000, USD: 71820, HKD: 9210 };
  const SYM = { CNY: '¥', USD: 'US$', HKD: 'HK$' };
  const curOf = (x) => x.currency || (/USD/.test(x.type || '') ? 'USD' : /HKD/.test(x.type || '') ? 'HKD' : 'CNY');
  const toCny = (minor, cur) => (cur === 'CNY' ? minor : Math.round(minor * FX[cur] / 10000));
  const moneyIn = (minor, cur = 'CNY', sign = false) => money(minor, sign).replace('¥', SYM[cur]);
  const priceIn = (u, cur = 'CNY') => price4(u).replace('¥', SYM[cur]);
  const holdingCny = (h) => toCny(holdingValue(h), curOf(h));
  const accountCny = (a) => toCny(a.minor, curOf(a));
  const netWorth = () => NW.accounts.reduce((s, a) => s + accountCny(a), 0) + NW.holdings.reduce((s, h) => s + holdingCny(h), 0);
  const dateOf = ([y, m, d]) => new Date(Date.UTC(y, m - 1, d));
  const cnDate = (dt, withYear = false) => `${withYear ? dt.getUTCFullYear() + '年' : ''}${dt.getUTCMonth() + 1}月${dt.getUTCDate()}日`;
  function pointDate(range, index) {
    const start = dateOf(range.start).getTime(), end = Date.UTC(2026, 11, 5), n = range.values.length - 1;
    const dt = new Date(start + Math.round((end - start) / 86400000 * index / n) * 86400000);
    return cnDate(dt, dt.getUTCFullYear() !== 2026);
  }
  function linePath(points) {
    let d = `M${points[0][0]},${points[0][1]}`;
    for (let i = 0; i < points.length - 1; i++) {
      const a = points[Math.max(0, i - 1)], b = points[i], c = points[i + 1], z = points[Math.min(points.length - 1, i + 2)];
      d += `C${b[0] + (c[0] - a[0]) / 6},${b[1] + (c[1] - a[1]) / 6} ${c[0] - (z[0] - b[0]) / 6},${c[1] - (z[1] - b[1]) / 6} ${c[0]},${c[1]}`;
    }
    return d;
  }
  const rangeOf = (state) => NW.ranges.find((r) => r.id === state.range);
  const trendPoint = (values, i) => { const lo = Math.min(...values), hi = Math.max(...values); return [i / (values.length - 1) * 330, 92 - (values[i] - lo) / (hi - lo) * 80]; };
  function trendChart(state, id) {
    const range = rangeOf(state), v = range.values, points = v.map((_, i) => trendPoint(v, i)), path = linePath(points), sel = points[state.inspection], g = `fill-${id}`;
    return `<div class="trend"><span class="trend-axis top number">${money(Math.max(...v))}</span><span class="trend-axis bottom number">${money(Math.min(...v))}</span><svg class="trend-svg" viewBox="0 0 330 100" preserveAspectRatio="none" tabindex="0" role="slider" aria-label="净资产趋势，左右方向键查看日期" aria-valuemin="0" aria-valuemax="${v.length - 1}" aria-valuenow="${state.inspection}" aria-valuetext="${pointDate(range, state.inspection)} ${money(v[state.inspection])}"><defs><linearGradient id="${g}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#bbd9ff" stop-opacity=".2"/><stop offset="1" stop-color="#bbd9ff" stop-opacity="0"/></linearGradient></defs><path d="${path}L330 100H0Z" fill="url(#${g})"/><path d="${path}" stroke="#c1dcff" stroke-width="1.8" fill="none" vector-effect="non-scaling-stroke"/><line class="inspection-guide" x1="${sel[0]}" x2="${sel[0]}" y1="4" y2="100" stroke="#c5dfff" stroke-opacity=".3" stroke-dasharray="2 4" vector-effect="non-scaling-stroke"/><circle class="inspection-point" cx="${sel[0]}" cy="${sel[1]}" r="3.2" fill="#e0efff"/></svg></div>
      <div class="trend-dates"><span>${pointDate(range, 0)}</span><span class="trend-readout number">${pointDate(range, state.inspection)} · ${money(v[state.inspection])}</span></div>`;
  }
  // Market badge for a holding: exchange from the code and currency; manual entries keep the generic icon.
  const marketBadge = (h) => {
    const c = curOf(h), m = c === 'HKD' ? '港' : c === 'USD' ? '美' : /^[56]/.test(h.code || '') ? '沪' : /^[013]/.test(h.code || '') ? '深' : '';
    return m && !h.unpriced ? `<span class="row-icon market-badge" aria-hidden="true">${m}</span>` : `<span class="row-icon">${icon(h.icon)}</span>`;
  };
  function assetsPage(state, id) {
    if (typeof NST !== 'undefined' && NST.is('empty')) return NST.emptyAssets(pageHeader('assets'));
    const range = rangeOf(state), v = range.values, delta = v.at(-1) - v[0];
    const net = netWorth();
    const accountRows = NW.accounts.filter((a) => !a.archived).map((a) => `<button class="asset-row" data-account="${a.id}"><span class="row-icon">${icon(a.icon)}</span><span class="row-main"><span class="row-title">${a.name}</span><span class="row-sub">${a.type}</span></span><span class="row-end"><span class="row-value number">${moneyIn(a.minor, curOf(a))}</span></span></button>`).join('');
    const holdingRows = NW.holdings.map((h) => {
      const pnl = holdingPnl(h), cur = curOf(h), pnlText = h.unpriced ? '未定价 · 按成本计入' : `${moneyIn(pnl, cur, true)} · ${pct(h.price - h.cost, h.cost)}`;
      return `<button class="asset-row" data-holding="${h.id}">${marketBadge(h)}<span class="row-main"><span class="row-title">${h.name}</span><span class="row-sub number">${fmtInt(h.qty)} ${h.unit || '份'} · 成本 ${priceIn(h.cost, cur)}${cur !== 'CNY' ? ` · ≈ ${money(holdingCny(h))}` : ''}</span></span><span class="row-end"><span class="row-value number">${moneyIn(holdingValue(h), cur)}</span><span class="row-pnl number ${h.unpriced ? '' : tone(pnl)}">${pnlText}</span></span></button>`;
    }).join('');
    const acctTotal = NW.accounts.filter((a) => !a.archived).reduce((s, a) => s + accountCny(a), 0), holdTotal = NW.holdings.reduce((s, h) => s + holdingCny(h), 0);
    const priced = NW.holdings.filter((h) => !h.unpriced), holdPnl = priced.reduce((s, h) => s + toCny(holdingPnl(h), curOf(h)), 0);
    const holdBasis = priced.reduce((s, h) => s + toCny(Math.round(h.cost * h.qty / 100), curOf(h)), 0);
    const head = (title, n, total, extra = '') => `<div class="foreground-header asset-group-head"><h3>${title}<span class="group-count">${n}</span></h3><span class="group-total"><span class="number">${money(total)}</span>${extra}</span></div>`;
    const links = (k) => (typeof NSUI !== 'undefined' ? NSUI.assetsLinks(k) : '');
    return `${pageHeader('assets')}${typeof NST !== 'undefined' ? NST.bannerFor('assets') : ''}<section class="assets-top"><div class="eyeline">净资产</div><div class="net-worth money">${moneyMarkup(net)}</div>
      <div class="wealth-delta"><span class="number ${tone(delta)}">${money(delta, true)} · ${pct(delta, v[0])}</span><span>自 ${pointDate(range, 0)}</span></div>${trendChart(state, id)}
      <div class="range-picker" role="group" aria-label="资产趋势范围">${NW.ranges.map((r) => `<button data-range="${r.id}" class="${state.range === r.id ? 'selected' : ''}" aria-pressed="${state.range === r.id}">${r.label}</button>`).join('')}</div>
      ${typeof NAL !== 'undefined' ? NAL.module(state) : ''}</section>
      <section class="foreground assets-foreground"><div class="asset-group">${head('账户', NW.accounts.filter((a) => !a.archived).length, acctTotal)}${accountRows}${links('accounts')}</div>
        <div class="asset-group">${head('持仓', NW.holdings.length, holdTotal, priced.length ? `<span class="number ${tone(holdPnl)}">${money(holdPnl, true)} · ${pct(holdPnl, holdBasis)}</span>` : '')}${holdingRows}${links('holdings')}</div></section>`;
  }

  return { titles, captions, shared, fmtInt, money, moneyMarkup, price4, pct, tone, detailRow, pendingDrafts, allRecords, recordValue, valueClass,
    holdingValue, holdingPnl, FX, SYM, curOf, toCny, moneyIn, priceIn, holdingCny, accountCny, netWorth, rangeOf, trendPoint, pointDate, pageHeader, todayPage, recordsPage, assetsPage };
})();
