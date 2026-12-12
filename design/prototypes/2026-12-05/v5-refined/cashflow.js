// Monthly cash flow (prototype; Review, authorized 2026-12-05): where this month's money went.
// Sources (income, or drawing on savings when spending and buys exceed income) flow into the month's
// money, which flows out to spending categories, holding buys and what was kept. Every figure comes
// from confirmed records; exact minor units, and both sides of the diagram add up to the same total.
const NCF = (() => {
  'use strict';
  const { money } = NV;
  function model(r) {
    const income = (r.income || []).map(([label, minor]) => ({ label, minor }));
    const incomeTotal = income.reduce((s, x) => s + x.minor, 0), out = r.spend + (r.invested || 0), kept = incomeTotal - out;
    const sources = kept < 0 ? [...income, { label: '动用结余', minor: -kept, draw: true }] : income;
    const outputs = [...r.cats.map(([label, minor]) => ({ label, minor, tone: 3 })), ...(r.invested ? [{ label: '买入持仓', minor: r.invested, tone: 2 }] : []), ...(kept > 0 ? [{ label: '留存', minor: kept, tone: 1, kept: true }] : [])];
    return { sources, outputs, incomeTotal, total: Math.max(incomeTotal, out), kept };
  }
  function section(r, state) {
    if (state.period !== 'month') return `<section class="review-section cashflow-link"><button class="quiet-link" data-period="month">资金流向按月查看${icon('chevron', 'chevron')}</button></section>`;
    if (!r.income) return '';
    const m = model(r);
    // A focus from an earlier state (e.g. 留存 after the month turns into drawing on savings) is dropped.
    const keys = [...m.sources.map((_, i) => `s${i}`), ...m.outputs.map((_, i) => `o${i}`)], f = keys.includes(state.cfFocus) ? state.cfFocus : null;
    if (!f) state.cfFocus = null;
    const cols = [
      { x: 0.25, side: 'left', nodes: m.sources.map((s, i) => ({ key: `s${i}`, label: s.label, sub: money(s.minor), value: s.minor, tone: s.draw ? 'draw' : 4, attrs: `data-cf="focus" data-key="s${i}"` })) },
      { x: 0.46, side: 'top', nodes: [{ key: 'm', label: '本月', value: m.total, tone: 4 }] },
      { x: 0.66, side: 'right', nodes: m.outputs.map((o, i) => ({ key: `o${i}`, label: o.label, sub: money(o.minor), value: o.minor, tone: o.tone, attrs: `data-cf="focus" data-key="o${i}"` })) }
    ];
    const links = [...m.sources.map((s, i) => ({ s: [0, i], t: [1, 0], v: s.minor, tone: s.draw ? 'draw' : 4 })), ...m.outputs.map((o, i) => ({ s: [1, 0], t: [2, i], v: o.minor, tone: o.tone }))];
    const summary = m.kept >= 0 ? `收入 ${money(m.incomeTotal)} · 留存 ${money(m.kept)}` : `支出与买入超过收入 ${money(-m.kept)}`;
    return `<section class="review-section cashflow" aria-label="本月资金流向"><div class="foreground-header"><h3>本月资金流向</h3></div><p class="cf-summary number ${m.kept < 0 ? 'warn' : ''}">${summary}</p>
      ${NSK.render({ cols, links, focus: f || null, valueHeight: 250, aria: `本月资金流向：${summary}` })}
      <p class="spark-caption">来自已确认的收支与交易记录；转账不计入。点一项突出它的来去。</p></section>`;
  }
  function click(phone, b) {
    const s = window.__nv.stateFor(phone), key = b.dataset.key || null;
    s.cfFocus = s.cfFocus === key ? null : key; window.__nv.render(phone, s.page, true, true);
  }
  return { section, model, click };
})();
