// V5 Review page (AI-native): reading and questions from the model, numbers from the ledger, charts folded by domain.
(() => {
  'use strict';
  const { money, moneyMarkup, pct, tone, fmtInt, pageHeader } = NV;
  // Goal and budget are read live: they can be edited in context (Today, Review) or in Settings.
  const goal = () => NW.health.goalKcal;
  const weekBudget = () => Math.round(NW.review.month.budget * 7 / 30);
  const avg = (a) => a.reduce((s, x) => s + x, 0) / a.length;

  function categories(r, month) {
    const max = Math.max(...r.cats.flatMap(([, a, b]) => [a, b]));
    const budget = month ? NW.review.month.budget : weekBudget(), used = r.spend / budget * 100;
    return `<section class="review-section" aria-label="支出分类">
      <div class="foreground-header"><h3>支出分类</h3><span class="currency">与${month ? '10月' : '上周'}对比</span></div>
      <div class="budget-line"><button class="inline-edit" data-set="budget" aria-label="修改月度预算">${month ? '月度预算' : '预算'} ${money(budget)}${month ? '' : ' · 按月折算'}${icon('pencil')}</button><span class="number ${used > 100 ? 'warn' : ''}">已用 ${used.toFixed(0)}%</span></div>
      <div class="goal-track budget ${used > 100 ? 'over' : ''}"><span style="width:${Math.min(used, 100)}%"></span></div>
      <div class="cat-list">${r.cats.map(([name, cur, prev]) => {
        const d = cur - prev;
        return `<div class="cat-row"><span class="cat-name">${name}</span><span class="cat-bar" aria-hidden="true"><span style="width:${cur / max * 100}%"></span><i style="left:${prev / max * 100}%"></i></span><span class="cat-amount number">${money(cur)}</span><span class="cat-delta number ${d > 0 ? 'warn' : d < 0 ? 'gain' : ''}">${d === 0 ? '持平' : (d > 0 ? '+' : '−') + money(Math.abs(d)).slice(1)}</span></div>`;
      }).join('')}</div>
      <p class="chart-legend"><i class="bar"></i>${month ? '本月' : '本周'}<i class="tick"></i>${month ? '10月' : '上周'}</p>
    </section>`;
  }

  function netWorth(r) {
    return `<section class="review-section" aria-label="净资产变化">
      <div class="foreground-header"><h3>净资产变化</h3><span class="number ${tone(r.netChange)} section-figure">${money(r.netChange, true)}</span></div>
      <div class="change-row"><span>持仓市值</span><span class="number ${tone(r.holdingsChange)}">${money(r.holdingsChange, true)}</span></div>
      ${r.holdingMoves.map(([n, v]) => `<div class="change-row nested"><span>${n}</span><span class="number ${tone(v)}">${money(v, true)}</span></div>`).join('')}
      <div class="change-row"><span>账户余额<small>收入减支出</small></span><span class="number ${tone(r.accountsChange)}">${money(r.accountsChange, true)}</span></div>
    </section>`;
  }

  function weekIntake(r, state) {
    const scale = 0.18, base = 34;
    const sel = state.day, a = avg(r.intake);
    const readLeft = sel === null ? `日均 ${fmtInt(a)} kcal` : `11月${r.intakeStartDay + sel}日 · ${fmtInt(r.intake[sel])} kcal`;
    const off = sel === null ? a - goal() : r.intake[sel] - goal();
    const readRight = `${off > 0 ? '高于' : '低于'}目标 ${fmtInt(Math.abs(off))}`;
    return `<div class="intake-readout"><span data-intake-label>${readLeft}</span><span class="number ${off > 0 ? 'warn' : ''}" data-intake-value>${readRight}</span></div>
      <div class="deviation-plot" role="group" aria-label="本周每天摄入相对目标 ${goal()} kcal 的偏差"><span class="goal-rule" style="top:${base}px"><em>目标 ${fmtInt(goal())}</em></span>
      ${r.intake.map((v, i) => { const d = v - goal(), h = Math.max(3, Math.abs(d) * scale); return `<button class="dev-col ${sel === i ? 'selected' : ''}" data-intake-day="${i}" aria-label="11月${r.intakeStartDay + i}日，${v} kcal，${d > 0 ? '高于' : '低于'}目标 ${Math.abs(d)}"><span class="${d > 0 ? 'over' : 'under'}" style="${d > 0 ? `bottom:calc(100% - ${base}px)` : `top:${base}px`};height:${h}px"></span></button>`; }).join('')}</div>
      <div class="nutrition-days">${['一', '二', '三', '四', '五', '六', '日'].map((s) => `<span>${s}</span>`).join('')}</div>`;
  }

  function monthIntake(r) {
    const a = avg(r.intake), over = r.intake.filter((v) => v > goal()).length;
    const cells = r.intake.map((v, i) => { const d = v - goal(), k = Math.min(Math.abs(d) / 300, 1); return `<span class="${d > 0 ? 'over' : 'under'}" style="--heat:${(0.1 + k * 0.42).toFixed(2)}" title="11月${i + 1}日 ${v} kcal">${i + 1}</span>`; }).join('');
    return `<div class="intake-readout"><span>日均 ${fmtInt(a)} kcal · ${over} 天高于目标</span><span class="number">低于目标 ${fmtInt(goal() - a)}</span></div>
      <div class="month-calendar" role="img" aria-label="11月每日摄入相对目标。日均 ${fmtInt(a)} kcal，${over} 天高于目标。"><div class="month-weekdays">${['一', '二', '三', '四', '五', '六', '日'].map((x) => `<span>${x}</span>`).join('')}</div><div class="month-days">${'<span></span>'.repeat(6)}${cells}</div></div>
      <p class="chart-legend"><i class="dot under"></i>低于目标<i class="dot over"></i>高于目标 · 颜色越深偏差越大</p>`;
  }

  function sparkline(ws) {
    const lo = Math.min(...ws) - 0.1, hi = Math.max(...ws) + 0.1;
    const pts = ws.map((w, i) => `${(i / (ws.length - 1) * 300).toFixed(1)},${(44 - (w - lo) / (hi - lo) * 40).toFixed(1)}`);
    return `<svg class="spark" viewBox="0 0 300 48" preserveAspectRatio="none" aria-hidden="true"><polyline points="${pts.join(' ')}" fill="none" stroke="#c1dcff" stroke-width="1.6" vector-effect="non-scaling-stroke"/><circle cx="300" cy="${pts.at(-1).split(',')[1]}" r="3" fill="#e0efff"/></svg>`;
  }

  // AI-native Review: period strip, the model's reading with ledger-bound numbers, an ask bar, and the
  // existing charts folded into three domains (finance, body, events).
  NV.reviewPage = function reviewPage(state) {
    if (typeof NST !== 'undefined' && NST.is('empty')) return NST.emptyReview(pageHeader('review'));
    const head = `${pageHeader('review')}${typeof NST !== 'undefined' ? NST.bannerFor('review') : ''}${NRV.strip(state)}`;
    if (state.period === 'current') return `${head}<div class="rv-top">${NRV.current()}</div>`;
    const month = state.period === 'month', r = NW.review[state.period], wChange = (r.weights.at(-1) - r.weights[0]).toFixed(1);
    const open = state.rvOpen || (state.rvOpen = {}), used = Math.round(r.spend / (month ? NW.review.month.budget : weekBudget()) * 100);
    const ev = typeof NXData !== 'undefined' ? (month ? NXData.reviewMonth.counts : { coffee: NXData.reviewWeek.counts.coffee.reduce((a, b) => a + b, 0), headache: NXData.reviewWeek.counts.headache.filter(Boolean).length }) : null;
    const domain = (id, title, summary, body) => (body.trim() ? `<section class="rv-domain${open[id] ? ' open' : ''}"><button class="rv-domain-head" data-rv-domain="${id}" aria-expanded="${!!open[id]}"><span class="row-main"><span class="row-title">${title}</span><span class="row-sub number">${summary}</span></span>${icon('chevron', 'chevron')}</button>${open[id] ? `<div class="rv-domain-body">${body}</div>` : ''}</section>` : '');
    return `${head}<div class="rv-top">${NRV.figures(state.period)}${NRV.reading(state, state.period)}${NRV.ask(state, state.period)}</div>
      <section class="foreground review-foreground">
        ${domain('finance', '财务', `支出 ${money(r.spend)} · 预算用了 ${used}%`, `${categories(r, month)}${typeof NCF !== 'undefined' ? NCF.section(r, state) : ''}${netWorth(r)}`)}
        ${domain('body', '身体', `体重 ${wChange.replace('-', '−')} kg · 日均 ${fmtInt(avg(r.intake))} kcal`, `
<section class="review-section" aria-label="饮食摄入"><div class="foreground-header"><h3>${month ? '这个月' : '这一周'}的摄入</h3><span class="currency">kcal · 相对目标</span></div>${month ? monthIntake(r) : weekIntake(r, state)}
          <div class="macro-line">${r.macros.map(([k, v]) => `<span>${k}<b>${v}</b></span>`).join('')}<span class="macro-tag">日均</span></div></section>
        <section class="review-section" aria-label="Garmin 平均"><div class="foreground-header"><h3>Garmin 平均</h3><span class="currency">${icon('watch')}</span></div>
          <div class="garmin-grid">${r.garmin.map(([k, v, u]) => `<div><div class="eyeline">${k}</div><div class="number">${v}${u ? `<small>${u}</small>` : ''}</div></div>`).join('')}</div></section>
        <section class="review-section weight-brief" aria-label="体重趋势"><div class="foreground-header"><h3>体重趋势</h3><span class="number section-figure">${wChange.replace('-', '−')} <small>kg</small></span></div>${sparkline(r.weights)}<p class="spark-caption"><span>${r.weights[0]} kg</span><span>${r.weightDays}</span><span>${r.weights.at(-1)} kg</span></p></section>`)}
        ${domain('events', '事件', ev ? `咖啡 ${ev.coffee} 杯 · 头疼 ${ev.headache} ${month ? '次' : '天'}` : '', typeof NX !== 'undefined' ? NX.mount('review.section', { period: state.period }) : '')}
        ${NRV.note(state, state.period)}
      </section>`;
  };
  NV.reviewIntake = (state) => NW.review[state.period].intake;
})();
