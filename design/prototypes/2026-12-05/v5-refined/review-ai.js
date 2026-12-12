// AI-native Review (prototype; owner-authorized 2026-12-05). The model reads a period and writes the
// reading, picks the highlights and answers questions; it never writes a number. Its output references
// fact ids and the ledger supplies every figure, so each number is exact and can be traced to its
// calculation. Generation is explicit, stoppable and asks before sending; there is no rule-written
// fallback: without a model or a network the page says so and offers the fix.
const NRV = (() => {
  'use strict';
  const host = () => window.__nv, { money } = NV;
  const PERIODS = [['current', '本周', '进行中 · 12月1日—5日'], ['week', '上周', '11月23日—29日'], ['month', '11月', '11月1日—30日']];

  // ---------- Facts: the only source of numbers ----------
  function facts(p) {
    const r = NW.review[p], cat = (n) => r.cats.find(([x]) => x === n), month = p === 'month', prevName = month ? '10月' : '上周';
    const dSpend = r.spend - r.prevSpend, wk = typeof NXData !== 'undefined' ? NXData.reviewWeek : null;
    const f = {
      spend: { label: `${month ? '本月' : '本周'}支出`, v: money(r.spend), src: [`已确认支出合计 ${money(r.spend)}`] },
      spend_pct: { label: `支出比${prevName}`, v: `${Math.abs(dSpend / r.prevSpend * 100).toFixed(1)}%`, src: [`本期 ${money(r.spend)} − ${prevName} ${money(r.prevSpend)} = ${money(dSpend, true)}`, `÷ ${money(r.prevSpend)} = ${(dSpend / r.prevSpend * 100).toFixed(1)}%`] },
      weight_drop: { label: '体重变化', v: `${Math.abs(r.weights.at(-1) - r.weights[0]).toFixed(1)} kg`, src: [`${r.weights[0]} kg → ${r.weights.at(-1)} kg（${r.weightDays}）`] },
      net: { label: '净资产变化', v: money(r.netChange, true), src: [`持仓 ${money(r.holdingsChange, true)} + 账户 ${money(r.accountsChange, true)}`] }
    };
    const ent = cat('娱乐'); if (ent) f.ent_drop = { label: `娱乐比${prevName}`, v: money(Math.abs(ent[1] - ent[2])), src: [`本期 ${money(ent[1])} − ${prevName} ${money(ent[2])} = ${money(ent[1] - ent[2], true)}`] };
    r.holdingMoves.forEach(([n, v]) => { f[n.startsWith('沪深') ? 'csi_move' : 'ndx_move'] = { label: `${n} 市值变化`, v: money(v, true), src: [`期末市值 − 期初市值 = ${money(v, true)}（不含买卖）`] }; });
    if (month) f.kept = { label: '本月留存', v: money(r.accountsChange), src: [`收入 ${money(r.income.reduce((s, [, m]) => s + m, 0))} − 支出 ${money(r.spend)} − 买入 ${money(r.invested)}`] };
    if (wk && !month) {
      const hd = wk.counts.headache.map((v, i) => (v ? wk.sleepBefore[i] : null)).filter((v) => v !== null), other = wk.counts.headache.map((v, i) => (v ? null : wk.sleepBefore[i])).filter((v) => v !== null);
      const gap = Math.round(other.reduce((s, x) => s + x, 0) / other.length - hd.reduce((s, x) => s + x, 0) / hd.length);
      f.sleep_gap = { label: '头疼前一晚睡眠差', v: `${Math.floor(gap / 60)} 小时 ${gap % 60} 分`, src: [`头疼 ${hd.length} 天前一晚平均 vs 其余 ${other.length} 天平均`, '样本较少，仅作观察'] };
    }
    return Object.assign(f, typeof NXP !== 'undefined' ? NXP.facts() : {});  // fact providers (extensions)
  }
  // Scripted "model output": text segments with fact references, highlight picks and suggested questions.
  const OUTPUT = {
    week: {
      reading: ['上周你花得更省，身体也在变好。娱乐少花了 ', ['ent_drop'], '，整体支出少了 ', ['spend_pct'], '；体重轻了 ', ['weight_drop'], '。头疼的两天，前一晚都比平时少睡了 ', ['sleep_gap'], '。'],
      highlights: [
        { ic: 'wallet', claim: ['娱乐少花了 ', ['ent_drop']], note: '回到 4 周平均以下', ask: '娱乐支出为什么少了？' },
        { ic: 'sleep', claim: ['头疼前一晚少睡 ', ['sleep_gap']], note: '2 天样本，仅作观察', ask: '睡眠和头疼有关吗？' },
        { ic: 'holding', claim: ['沪深300 ETF ', ['csi_move']], note: '拉动净资产上涨', open: 'data-holding="csi300"' }
      ],
      questions: ['钱都花在哪了？', '睡眠和头疼有关吗？', '和上上周比呢？']
    },
    month: {
      reading: ['11月比10月省了 ', ['spend_pct'], '，留存了 ', ['kept'], '。纳指100 拖了持仓后腿（', ['ndx_move'], '），但净资产仍然 ', ['net'], '；体重轻了 ', ['weight_drop'], '。'],
      highlights: [
        { ic: 'wallet', claim: ['本月留存 ', ['kept']], note: '收入减支出与买入', ask: '这个月钱都去哪了？' },
        { ic: 'holding', claim: ['纳指100 ETF ', ['ndx_move']], note: '主要的回撤来源', open: 'data-holding="ndx100"' },
        { ic: 'weight', claim: ['体重轻了 ', ['weight_drop']], note: '连续 30 天有记录', ask: '体重下降和饮食有关吗？' }
      ],
      questions: ['这个月钱都去哪了？', '和10月比哪里变了？', '下个月要注意什么？']
    }
  };
  // Tappable fact (shows its calculation); inside another button it renders as plain emphasis instead,
  // because buttons cannot nest.
  const fact = (p, id, tap = true) => { const x = facts(p)[id]; if (!x) return ''; return tap ? `<button class="fact number" data-rv="fact" data-p="${p}" data-id="${id}">${x.v}</button>` : `<b class="fact-static number">${x.v}</b>`; };
  const render = (p, segs, tap = true) => segs.map((s) => (Array.isArray(s) ? fact(p, s[0], tap) : s)).join('');
  // Readings and notes belong to the period (one user), not to a phone frame.
  const store = { week: { status: 'none' }, month: { status: 'none' }, notes: {} };
  const st = () => store;

  // ---------- Page pieces ----------
  function strip(state) {
    return `<div class="rv-strip" role="tablist" aria-label="回顾周期">${PERIODS.map(([id, l, sub]) => `<button role="tab" aria-selected="${state.period === id}" class="${state.period === id ? 'selected' : ''}" data-period="${id}"><b>${l}</b><span>${sub}</span></button>`).join('')}</div>`;
  }
  function figures(p) {
    const r = NW.review[p], w = (r.weights.at(-1) - r.weights[0]).toFixed(1).replace('-', '−');
    return `<div class="rv-figures"><span><b class="number">${money(r.spend)}</b>支出</span><span><b class="number ${NV.tone(r.netChange)}">${money(r.netChange, true)}</b>净资产</span><span><b class="number">${w} kg</b>体重</span><span><b class="number">${NV.fmtInt(r.intake.reduce((s, x) => s + x, 0) / r.intake.length)}</b>日均 kcal</span></div>`;
  }
  function modelProblem() {
    if (!NSUI.state.model.configured) return { title: '还没有模型账户', text: '解读与提问需要你自己的模型账户。', code: 'MODEL-NONE', fix: [['model', '设置模型账户']] };
    const f = typeof NST !== 'undefined' && NST.chatFailure(); return f ? { title: f.title, text: f.code === 'NET-OFFLINE' ? '联网后可以生成解读；数字与明细照常可看。' : f.text, code: f.code, fix: f.code === 'NET-OFFLINE' ? [['generate', '重试']] : [['generate', '重试'], ['model', '打开模型设置']] } : null;
  }
  function reading(state, p) {
    // An error is re-checked on every render: fixed causes clear, changed causes show the current one.
    if (store[p].status === 'error') { const now = modelProblem(); store[p] = now ? { status: 'error', error: now } : { status: 'none' }; }
    const s = st(state)[p], by = `${NSUI.state.model.provider} · ${NSUI.state.model.model}`;
    if (s.status === 'running') return `<section class="rv-reading running" aria-busy="true"><div class="rv-by">${icon('sparkle')}正在读这一${p === 'month' ? '月' : '周'}…</div><div class="skeleton"><i style="width:92%"></i><i style="width:78%"></i><i style="width:64%"></i></div><button class="ghost-button quiet compact" data-rv="stop">停止</button></section>`;
    if (s.status === 'error') return `<section class="rv-reading">${C.notice('info', `<b>${s.error.title}</b> ${s.error.text}<span class="err-code">代码 ${s.error.code}</span>`, 'warn')}<div class="chat-error-actions">${s.error.fix.map(([a, l], i) => `<button class="${i === 0 ? 'tonal-button' : 'ghost-button'}" data-rv="${a}">${l}</button>`).join('')}</div></section>`;
    if (s.status !== 'done') return `<section class="rv-reading empty"><p class="rv-invite">让 AI 读一读这一${p === 'month' ? '月' : '周'}，说说哪里变了。</p><button class="tonal-button" data-rv="generate">${icon('sparkle')}生成解读</button><p class="rv-fine">发送本期汇总数字（支出分类、净资产变化、体重、事件次数），不含逐条记录。${s.stopped ? '上次已停止，未发送结果。' : ''}</p></section>`;
    const o = OUTPUT[p], ext = facts(p)['ext:subs.monthly'];
    const hl = ext ? [...o.highlights, { ic: 'history', claim: ['订阅每月 ', ['ext:subs.monthly']], note: '来自扩展「订阅追踪」', ask: '哪些订阅可以取消？' }] : o.highlights;
    return `<section class="rv-reading done"><p class="rv-text">${render(p, o.reading)}</p><div class="rv-by"><span>${icon('sparkle')}${by} · 数字来自你的记录，点数字看来源</span><button class="text-button" data-rv="generate">重新生成</button></div>
      <div class="rv-highlights">${hl.map((h) => `<button class="rv-card" ${h.open || `data-rv="ask" data-q="${h.ask}"`}>${C.disc(h.ic)}<span class="row-main"><span class="row-title">${render(p, h.claim, false)}</span><span class="row-sub">${h.note}</span></span><span class="rv-go">${h.open ? '查看' : '问问为什么'}</span></button>`).join('')}</div></section>`;
  }
  function ask(state, p) {
    const o = OUTPUT[p];
    return `<form class="composer rv-ask" data-rv-form="${p}"><input aria-label="问问这一期" placeholder="问问这一${p === 'month' ? '月' : '周'}，或说「记一下：…」" autocomplete="off"><button type="submit" class="rv-send" aria-label="发送">${icon('up')}</button></form>
      <div class="chat-suggestions rv-questions">${o.questions.map((q) => `<button data-rv="ask" data-q="${q}">${q}</button>`).join('')}</div>`;
  }
  function note(state, p) {
    const n = st(state).notes[p];
    if (!n) return '';  // shown only once a note exists; the ask bar's placeholder already says how
    return `<section class="review-section rv-note"><div class="foreground-header"><h3>这一${p === 'month' ? '月' : '周'}的一句话</h3></div><blockquote>${n}</blockquote><button class="text-button" data-rv="unnote" data-p="${p}">删除</button></section>`;
  }
  function current() {
    return `<section class="rv-reading empty"><p class="rv-invite">这一周还在进行中。</p><p class="rv-fine">周日结束后可以生成解读；现在可以看上周或 11 月。</p></section>`;
  }
  // Today: a quiet ritual card until last week's reading has been opened.
  let ritualSeen = false;
  function todayCard() {
    if (store.week.status === 'done' || ritualSeen) return '';
    return `<button class="rv-ritual" data-rv="open-week">${icon('sparkle')}<span class="row-main"><span class="row-title">上周回顾已就绪</span><span class="row-sub">让 AI 读一读 11月23日—29日</span></span>${icon('chevron', 'chevron')}</button>`;
  }

  // ---------- Conversation answers (scripted model; numbers via facts) ----------
  function answer(text) {
    if (!/[？?]|为什么|吗|呢|哪|多少|怎么|注意/.test(text)) return null;  // only questions
    const p = /月|10月/.test(text) && !/上周|这周|本周/.test(text) ? 'month' : 'week';
    if (/娱乐/.test(text)) return { rich: `娱乐少了 ${fact(p, 'ent_drop')}：上周没有电影和演出票，主要是外卖和会员订阅。整体支出也因此少了 ${fact(p, 'spend_pct')}。` };
    if (/睡眠|头疼/.test(text)) return { rich: `头疼的两天，前一晚平均比其余日子少睡 ${fact('week', 'sleep_gap')}。只有 2 天样本，可以继续观察，不代表因果。要不要提醒自己周四早点睡？` };
    if (/花在哪|去哪/.test(text)) return { rich: p === 'month' ? `11月支出 ${fact('month', 'spend')}，留存 ${fact('month', 'kept')}。餐饮是最大的一项，其次是日用。` : `上周支出 ${fact('week', 'spend')}，餐饮最多，其次是日用；娱乐少了 ${fact('week', 'ent_drop')}。` };
    if (/体重/.test(text)) return { rich: `这个月体重轻了 ${fact('month', 'weight_drop')}，日均摄入低于目标。饮食记录完整，趋势比较可信。` };
    if (/上上周|10月|变了|比/.test(text)) return { rich: `和之前比，支出少了 ${fact(p, 'spend_pct')}，净资产 ${fact(p, 'net')}。` };
    if (/订阅/.test(text) && facts('week')['ext:subs.monthly']) return { rich: `订阅每月合计 ${fact('week', 'ext:subs.monthly')}，最大的是健身房月卡。下次续费是 ${fact('week', 'ext:subs.next')}。` };
    if (/注意/.test(text)) return { rich: `纳指100 本月 ${fact('month', 'ndx_move')}，波动较大；饮食和支出都在目标内。` };
    return null;
  }

  function click(phone, b) {
    const d = b.dataset, h = host(), state = h.stateFor(phone), p = d.p || state.period, s = st(state);
    switch (d.rv) {
      case 'generate': {
        const problem = modelProblem(); if (problem) { s[p] = { status: 'error', error: problem }; h.render(phone, 'review', true); break; }
        if (NSUI.state.askBeforeSend && !state.consented) {
          h.sheet(phone, `发送给 ${NSUI.state.model.provider}？`, `${C.notice('shield', '确认后才发送；解读保存在本机。')}${C.kvList([['内容', '本期汇总数字'], ['不包含', '逐条记录、备注、照片'], ['模型', `${NSUI.state.model.provider} · ${NSUI.state.model.model}`]])}<div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button" data-rv="consent">发送</button></div>`);
          break;
        }
        s[p] = { status: 'running' }; h.render(phone, 'review', true);
        s[p].timer = setTimeout(() => { s[p] = { status: 'done' }; h.render(phone, 'review', true); }, 900);
        break;
      }
      case 'consent': state.consented = true; h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { s[p] = { status: 'running' }; h.render(phone, 'review', true); s[p].timer = setTimeout(() => { s[p] = { status: 'done' }; h.render(phone, 'review', true); }, 900); }); break;
      case 'stop': clearTimeout(s[p].timer); s[p] = { status: 'none', stopped: true }; h.render(phone, 'review', true); break;
      case 'model': NSec.openModel(phone); break;
      case 'fact': {
        const x = facts(d.p)[d.id];
        h.sheet(phone, x.label, `<div class="rv-fact-figure number">${x.v}</div>${x.by ? `<p class="rv-fact-by">${icon('puzzle')}来源：${x.by}</p>` : ''}${C.section('怎么算的')}${C.list(x.src.map((l) => `<div class="detail-row"><span>${l}</span></div>`))}${C.note('来自已确认的记录与价格；AI 只引用这个数字，不生成它。')}`);
        break;
      }
      case 'ask': NCUI.ask(phone, d.q); break;
      case 'unnote': delete s.notes[p]; h.render(phone, 'review', true); h.toast(phone, '已删除这句观察'); break;
      case 'open-week': ritualSeen = true; { const rv = document.getElementById('phone-review'); h.stateFor(rv).period = 'week'; h.render(rv, 'review'); if (phone !== rv) { h.stateFor(phone).period = 'week'; h.render(phone, 'review'); } } break;
      default: break;
    }
  }
  function submit(phone, form) {
    const h = host(), state = h.stateFor(phone), p = form.dataset.rvForm, text = form.querySelector('input').value.trim(); if (!text) return;
    const n = /^(?:记一下|记下|备注)[：:]\s*(.+)$/.exec(text);
    if (n) { st(state).notes[p] = n[1]; h.render(phone, 'review', true); h.toast(phone, '已记下这句观察'); return; }
    NCUI.ask(phone, text);
  }
  return { strip, figures, reading, ask, note, current, todayCard, answer, click, submit, facts };
})();
