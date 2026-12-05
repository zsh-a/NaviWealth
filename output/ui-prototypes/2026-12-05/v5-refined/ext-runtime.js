// Extension runtime (prototype): registry state, extension-owned events, capability checks,
// a declarative view renderer and the mount points the four pages call.
// Views are JSON trees rendered with host components, so every extension inherits the glass
// material, both themes, the type floor and 44px targets. Scripts are pure functions here,
// standing in for sandboxed JS that only receives host inputs and returns a view.
const NX = (() => {
  'use strict';
  const D = NXData;
  const TODAY = NW.today.key;
  let clock = 0;

  const ext = (id) => D.extensions.find((e) => e.id === id);
  const active = (id) => { const e = ext(id); return !!e && e.enabled && (!e.requires || active(e.requires)); };
  const granted = (id, perm) => !!ext(id)?.permissions.find((p) => p.id === perm)?.granted;
  const kind = (id) => D.kinds.find((k) => k.id === id);
  const liveKinds = () => D.kinds.filter((k) => active(k.ext));
  const fmtValue = (k, v) => k.value.type === 'quantity' ? `${v} ${k.value.unit}` : k.value.type === 'scale' ? `${v}/${k.value.max}` : '已记录';
  const fmtMin = (m) => `${Math.floor(m / 60)}小时${String(Math.round(m % 60)).padStart(2, '0')}分`;
  const audit = (extId, text) => D.audit.unshift({ time: `12月5日 ${NW.today.now}`, ext: extId, text });

  // ---------- Events (owned by extensions, surfaced as records) ----------
  function eventsFor(dayKey) {
    return D.events.filter((e) => e.day === dayKey && kind(e.kind) && active(kind(e.kind).ext)).map((e) => {
      const k = kind(e.kind), owner = ext(k.ext);
      return { id: e.id, kind: 'event', eventKind: k.id, ext: k.ext, title: k.name, time: e.time, icon: k.icon,
        value: fmtValue(k, e.value), note: `${owner.name}${e.note ? ' · ' + e.note : ''}`, rawNote: e.note, scale: e.value };
    });
  }
  function logEvent(kindId, value, via) {
    const k = kind(kindId); if (!k || !active(k.ext)) return null;
    const [h, m] = NW.today.now.split(':').map(Number), t = h * 60 + m + clock++;
    const e = { id: `ev-q${Date.now()}${clock}`, kind: kindId, day: TODAY, time: `${String(Math.floor(t / 60)).padStart(2, '0')}:${String(t % 60).padStart(2, '0')}` };
    if (k.value.type !== 'none') e.value = value ?? k.value.step ?? 1;
    D.events.unshift(e);
    audit(k.ext, `记录事件 · ${k.name} ${k.value.type === 'quantity' ? '+' + e.value + ' ' + k.value.unit : k.value.type === 'scale' ? e.value + '/' + k.value.max : ''}（${via}）`);
    return e;
  }
  function removeEvent(id) { const i = D.events.findIndex((e) => e.id === id); if (i >= 0) D.events.splice(i, 1); }

  // ---------- Declarative view renderer (host components only) ----------
  function view(node) {
    if (!node) return '';
    switch (node.type) {
      case 'stack': return (node.children || []).map(view).join('');
      case 'list': return `<div class="ext-list">${node.items.map((r) => `<div class="ext-list-row"><span class="row-main"><span class="row-title">${r.title}</span>${r.sub ? `<span class="row-sub">${r.sub}</span>` : ''}</span><span class="number">${r.value}</span></div>`).join('')}</div>`;
      case 'bars': return `<div class="ext-bars" role="img" aria-label="${node.items.map((x) => `${x.label} ${x.display}`).join('，')}">${node.items.map((x) => `<div class="ext-bar"><span class="ext-bar-label">${x.label}</span><span class="ext-bar-track"><i style="width:${(x.value / x.max) * 100}%"></i></span><span class="number">${x.display}</span></div>`).join('')}</div>`;
      case 'choice': return `<div class="ext-choice"><span>${node.label}</span><div class="choice-chips" role="radiogroup" aria-label="${node.label}">${node.options.map(([v, l]) => `<button role="radio" aria-checked="${v === node.value}" class="${v === node.value ? 'selected' : ''}" data-ext="setting" data-id="${node.ext}" data-key="${node.key}" data-v="${v}">${l}</button>`).join('')}</div></div>`;
      case 'card': return `<section class="ext-card"><header class="ext-card-head"><h4>${node.title}</h4><span class="ext-badge">${icon('puzzle')}${node.by}</span></header>${(node.children || []).map(view).join('')}${node.foot ? `<p class="ext-foot">${node.foot}</p>` : ''}</section>`;
      case 'metric': return `<div class="ext-metric"><span class="number ${node.tone || ''}">${node.value}<small>${node.unit || ''}</small></span>${node.note ? `<span class="ext-metric-note">${node.note}</span>` : ''}</div>`;
      case 'progress': return `<div class="goal-track ${node.over ? 'over' : ''}" role="meter" aria-label="${node.label}" aria-valuenow="${node.value}" aria-valuemin="0" aria-valuemax="${node.max}"><span style="width:${Math.min(node.value / node.max, 1) * 100}%"></span></div>`;
      case 'dots-head': return `<div class="ext-dots ext-dots-head" aria-hidden="true"><span></span><span class="ext-dots-row">${node.days.map((d) => `<b>${d}</b>`).join('')}</span><span></span></div>`;
      case 'dots': {
        const said = node.values.map((v, i) => `周${node.days?.[i] || i + 1} ${v ? (node.showCount ? `${v} ${node.unit}` : '有') : '无'}`).join('，');
        return `<div class="ext-dots"><span class="ext-dots-label">${node.label}</span><span class="ext-dots-row" role="img" aria-label="${node.label}：${said}">${node.values.map((v) => `<i class="${v ? 'on' : ''}">${v && node.showCount ? v : ''}</i>`).join('')}</span><span class="ext-dots-sum number">${node.summary}${node.vs ? `<small>${node.vs}</small>` : ''}</span></div>`;
      }
      case 'rows': return node.items.map((r) => `<div class="change-row"><span>${r.label}</span><span class="number ${r.tone || ''}">${r.value}${r.delta ? `<small class="ext-delta">${r.delta}</small>` : ''}</span></div>`).join('');
      case 'text': return `<p class="ext-text ${node.tone || ''}">${node.text}</p>`;
      default: return '';
    }
  }

  // ---------- Sandboxed scripts (pure: inputs in, view out) ----------
  const scripts = {
    caffeine: {
      todayCard({ cups, settings }) {
        const mg = cups * settings.mgPerCup, near = mg >= settings.limitMg * 0.8, over = mg > settings.limitMg;
        return { type: 'card', title: '今日咖啡因', by: '咖啡因估算', children: [
          { type: 'metric', value: `约 ${mg}`, unit: 'mg', tone: over ? 'warn' : '', note: `${cups} 杯 · 上限 ${settings.limitMg} mg` },
          { type: 'progress', value: mg, max: settings.limitMg, over, label: '今日咖啡因相对上限' },
          { type: 'text', tone: 'muted', text: over ? '已超过你设定的上限，今天建议不再摄入。' : near ? '接近上限，16:00 后建议不再摄入。' : '按每杯约 95 mg 估算 · 由扩展计算' }
        ] };
      }
    },
    events: {
      review({ period, week, month }) {
        if (period === 'month') {
          return { type: 'card', title: '事件 · 本月', by: '通用事件', children: [{ type: 'rows', items: Object.entries(month.counts).map(([k, n]) => {
            const d = n - month.prev[k]; return { label: kind(k)?.name || k, value: `${n} 次`, delta: d === 0 ? '与10月持平' : `比10月 ${d > 0 ? '+' : '−'}${Math.abs(d)}`, tone: '' };
          }) }], foot: '关联观察按周计算。' };
        }
        const total = (a) => a.reduce((s, x) => s + x, 0);
        // Quantity kinds count units (杯) and show each day's count; occurrence kinds count days.
        const children = [{ type: 'dots-head', days: week.days }, ...['coffee', 'headache'].map((k) => {
          const q = kind(k).value?.type === 'quantity', unit = q ? kind(k).value.unit : '天';
          const n = q ? total(week.counts[k]) : week.counts[k].filter(Boolean).length, d = n - week.prev[k];
          const vs = d === 0 ? '与上周持平' : `比上周${d > 0 ? '多' : '少'} ${Math.abs(d)}`;
          return { type: 'dots', label: `${kind(k).name}`, values: week.counts[k], days: week.days, unit, showCount: q, summary: `${n} ${unit}`, vs };
        })];
        // Deterministic co-occurrence: sleep the night before headache days vs other days; needs >= 2 samples per side.
        const hd = week.counts.headache.map((v, i) => (v ? week.sleepBefore[i] : null)).filter((v) => v !== null);
        const other = week.counts.headache.map((v, i) => (v ? null : week.sleepBefore[i])).filter((v) => v !== null);
        if (hd.length >= 2 && other.length >= 2) {
          const a = total(hd) / hd.length, b = total(other) / other.length;
          children.push({ type: 'text', text: `头疼的 ${hd.length} 天，前一晚平均睡眠 ${fmtMin(a)}，比其余日子少 ${fmtMin(b - a)}。` });
          children.push({ type: 'text', tone: 'muted', text: '样本较少，仅作观察，不代表因果。' });
        }
        return { type: 'card', title: '事件 · 本周', by: '通用事件', children };
      }
    },
    supplements: {
      review({ installedOn }) {
        return { type: 'card', title: '补剂 · 本周', by: '补剂打卡', children: [
          ...['vitd', 'fishoil'].map((k) => ({ type: 'dots', label: kind(k).name, values: [0, 0, 0, 0, 0, 0, 0], summary: '0/7' })),
          { type: 'text', tone: 'muted', text: `${installedOn}安装，之后的周会显示打卡情况。` }
        ] };
      },
      preview(sample) {
        return { type: 'card', title: '补剂 · 本周', by: '补剂打卡', children: ['vitd', 'fishoil'].map((k) => ({
          type: 'dots', label: k === 'vitd' ? '维生素D' : '鱼油', values: sample[k], summary: `${sample[k].reduce((s, x) => s + x, 0)}/7` })) };
      }
    }
  };

  // ---------- Mount points ----------
  function mount(point, ctx = {}) {
    if (point === 'today.quick') {
      const pinned = liveKinds().filter((k) => k.pinned); if (!pinned.length) return '';
      return `<section class="ext-quick" aria-label="快捷记录"><div class="ext-quick-row">${pinned.map((k) => `<button class="quick-chip" data-ext="log" data-kind="${k.id}">${icon(k.icon)}<span>${k.name}</span>${k.value.type === 'quantity' ? '<em>+1</em>' : ''}</button>`).join('')}</div></section>`;
    }
    if (point === 'today.card') {
      if (!active('caffeine') || !granted('caffeine', 'read-events')) return '';
      const cups = D.events.filter((e) => e.day === TODAY && e.kind === 'coffee').reduce((s, e) => s + (e.value || 0), 0);
      return view(scripts.caffeine.todayCard({ cups, settings: ext('caffeine').settings }));
    }
    if (point === 'review.section') {
      const out = [];
      if (active('events')) out.push(view(scripts.events.review({ period: ctx.period, week: D.reviewWeek, month: D.reviewMonth })));
      if (active('supplements') && ctx.period === 'week') out.push(view(scripts.supplements.review({ installedOn: '12月5日' })));
      return out.map((html) => `<section class="review-section ext-mounted">${html}</section>`).join('');
    }
    return '';
  }

  // ---------- Lifecycle ----------
  function install(p) {
    if (ext(p.id)) return;
    D.extensions.push({ id: p.id, name: p.name, icon: p.icon, version: p.version, publisher: p.publisher, source: p.source, enabled: true,
      description: p.description, mounts: p.mounts, permissions: p.permissions.map((x) => ({ ...x })), versions: [{ v: p.version, date: '12月5日', note: 'AI 生成' }], storageKb: 1 });
    p.kinds.forEach((k) => { if (!kind(k.id)) D.kinds.push({ ...k }); });
    p.installed = true; audit(p.id, '安装并启用 · 权限：自有数据空间、写入打卡记录');
  }
  function uninstall(id, keepData) {
    const i = D.extensions.findIndex((e) => e.id === id); if (i < 0) return;
    D.extensions.splice(i, 1);
    if (!keepData) {
      const ks = D.kinds.filter((k) => k.ext === id).map((k) => k.id);
      D.kinds = D.kinds.filter((k) => k.ext !== id);
      D.events = D.events.filter((e) => !ks.includes(e.kind));
    }
    if (id === D.proposal.id) D.proposal.installed = false;
  }
  const setEnabled = (id, on) => { const e = ext(id); if (e) { e.enabled = on; audit(id, on ? '已启用' : '已停用 · 数据保留'); } };

  return { ext, active, granted, kind, liveKinds, eventsFor, logEvent, removeEvent, view, scripts, mount, install, uninstall, setEnabled, audit, fmtMin };
})();
