// Settings and management (prototype): status-first Settings, a Data flow page, connections,
// settings edited in context with auto-save, and Assets' "+" and list-foot links replacing Manage.
// Rule shown throughout: settings save automatically; business data saves only on an explicit Save.
const NSUI = (() => {
  'use strict';
  const host = () => window.__nv;
  const { money, fmtInt } = NV;
  const NS = {
    attention: [{ id: 'garmin', text: 'Garmin 密钥已过期', detail: '显示的是 12月3日 的数据；重新连接后自动补齐' }],
    garmin: { ok: false, last: '12月3日 21:40', history: '近 90 天' },
    model: { protocol: 'anthropic', provider: 'Anthropic', url: 'https://api.anthropic.com', model: 'claude-sonnet-5-5', key: '••••3f9a', keyValue: 'sk-ant-demo-key-3f9a', configured: true, tested: '' },
    webdav: { url: 'https://dav.example.com/navi/', user: 'owner', last: '今天 09:12', auto: true },
    askBeforeSend: true,
    profile: { height: 175, birth: '1991年4月12日 · 35 岁', sex: '男', algorithm: '标准' },
    targetWeight: '66.0',
    memories: [
      { text: '早餐一般在 7:30 左右，工作日多为燕麦和鸡蛋', source: '12月2日 的对话' },
      { text: '咖啡只喝美式，不加糖', source: '11月28日 的对话' },
      { text: '招行信用卡每月 18 日还款', source: '11月30日 的对话' },
      { text: '目标是年底体重降到 66 kg', source: '11月27日 的对话' }
    ],
    closed: [{ name: '中证红利 ETF', note: '清仓于 9月12日', minor: 342000 }, { name: '黄金 ETF', note: '清仓于 6月3日', minor: 118000 }]
  };
  const fields = new Map();
  const disc = (name) => `<span class="row-icon">${icon(name)}</span>`;
  const dot = (tone) => `<i class="state-dot ${tone}"></i>`;
  const group = (title, rows, note = '') => `${title ? `<h4 class="set-group-title">${title}</h4>` : ''}<div class="detail-group set-group">${rows.join('')}</div>${note ? `<p class="set-note">${note}</p>` : ''}`;
  const row = C.row;  // shared component
  const sw = (on, attrs, label) => `<button class="switch" role="switch" aria-checked="${on}" aria-label="${label}" ${attrs}><i></i></button>`;
  const extOn = () => NXData.extensions.filter((e) => e.enabled).length;

  // ---------- Sub-page stack (full-screen, slides in, back returns) ----------
  const builders = {};
  function openPage(phone, id, title, action = '') {
    const page = document.createElement('section');
    page.className = 'sub-page'; page.dataset.pageId = id; page.setAttribute('aria-label', title);
    page.innerHTML = `<header class="sub-head"><button class="icon-button" data-set="back" aria-label="返回">${icon('back')}</button><h2>${title}</h2>${action || '<span class="sub-head-spacer"></span>'}</header><div class="sub-body">${builders[id]()}</div>`;
    phone.append(page); phone.classList.add('paged'); host().syncTheme();
    page.querySelector('[data-set="back"]').focus();
  }
  function back(phone) {
    const pages = phone.querySelectorAll('.sub-page:not(.leaving)'), top = pages[pages.length - 1]; if (!top) return;
    top.classList.add('leaving'); setTimeout(() => { top.remove(); if (!phone.querySelector('.sub-page')) phone.classList.remove('paged'); }, 260);
  }
  function refreshPages(phone) {
    phone.querySelectorAll('.sub-page').forEach((p) => { const b = p.querySelector('.sub-body'), top = b.scrollTop; b.innerHTML = builders[p.dataset.pageId](); b.scrollTop = top; });
    host().syncTheme();
  }
  const refreshAll = (phone) => { host().refresh(); refreshPages(phone); };

  // ---------- Settings root ----------
  builders.settings = () => {
    const issues = NS.attention, g = NS.garmin;
    const status = `<section class="status-card ${issues.length ? 'attention' : ''}">
      <div class="status-head">${dot(issues.length ? 'warn' : 'gain')}<b>${issues.length ? `${issues.length} 项需要处理` : '一切正常'}</b></div>
      <p>${[NS.model.configured && `${NS.model.provider} 可用`, g.ok && `Garmin ${g.last}同步`, `${NS.webdav.last} 已备份`, `${extOn()} 个扩展运行中`].filter(Boolean).join(' · ')}</p></section>`;  // healthy only; problems are the attention rows
    const attention = issues.map((i) => `<button class="attention-row" data-set="fix" data-id="${i.id}">${icon('info')}<span class="row-main"><span class="row-title">${i.text}</span><span class="row-sub">${i.detail}</span></span>${icon('chevron', 'chevron')}</button>`).join('');
    return `${status}${attention}
      ${group('你', [row({ ic: 'user', title: '身体档案 · 目标 · 预算', sub: `${fmtInt(NW.health.goalKcal)} kcal · 目标 ${NS.targetWeight} kg · 月预算 ${money(NW.review.month.budget)}`, attrs: 'data-set="open" data-page="you"' })])}
      ${group('连接', [
        row({ ic: 'brain', title: 'AI 模型', value: NS.model.configured ? NS.model.provider : '未设置', tone: NS.model.configured ? 'gain' : 'warn', attrs: 'data-set="conn" data-id="model"' }),
        row({ ic: 'globe', title: '网页搜索', value: 'Brave', tone: 'gain', attrs: 'data-set="conn" data-id="search"' }),
        row({ ic: 'watch', title: 'Garmin', value: g.ok ? g.last : '密钥已过期', tone: g.ok ? 'gain' : 'warn', attrs: 'data-set="conn" data-id="garmin"' }),
        row({ ic: 'weight', title: '体脂秤', value: '今天 14:20', tone: 'gain', attrs: 'data-set="conn" data-id="scale"' }),
        row({ ic: 'cloud', title: 'WebDAV 备份', value: NS.webdav.url ? NS.webdav.last : '未设置', tone: NS.webdav.url ? 'gain' : '', attrs: 'data-set="conn" data-id="webdav"' }),
        row({ ic: 'link', title: '数据去向', sub: '每个连接发送或接收什么、何时发生', attrs: 'data-set="open" data-page="dataflow"' })
      ])}
      ${group('AI 与扩展', [
        `<div class="set-row static">${disc('shield')}<span class="row-main"><span class="row-title">每次发送前询问</span><span class="row-sub">文字、图片与账户名称发送给模型前确认</span></span>${sw(NS.askBeforeSend, 'data-set="ask"', '每次发送前询问')}</div>`,
        row({ ic: 'brain', title: '已保存的记忆', value: `${NS.memories.length} 条`, attrs: 'data-set="open" data-page="memories"' }),
        row({ ic: 'puzzle', title: '扩展', value: `${extOn()} 个运行中`, attrs: 'data-ext="manage"' })
      ])}
      ${group('通用', [
        `<div class="set-row static stacked">${disc('palette')}<span class="row-main"><span class="row-title">外观</span><span class="appearance-picker" role="group" aria-label="外观">${[['system', '跟随系统'], ['light', '亮色'], ['dark', '暗色']].map(([id, label]) => `<button data-theme-choice="${id}" aria-pressed="false">${label}</button>`).join('')}</span></span></div>`,
        row({ ic: 'import', title: '版本更新', value: 'v0.30.1 · 已是最新', attrs: 'data-set="toast" data-msg="已检查 · v0.30.1 是最新版本"' }),
        row({ ic: 'info', title: '关于 NaviWealth', sub: '个人、本地优先 · 无账号、无服务器、无同步', attrs: 'data-set="toast" data-msg="NaviWealth NSH v0.30.1 (build 52)"' })
      ], '所有设置修改后自动保存；账户、交易等业务数据需点「保存」才会写入。')}`;
  };

  // ---------- You: profile, goals, budget ----------
  builders.you = () => `
    ${group('身体档案', [
      row({ ic: 'user', title: '身高', value: `${NS.profile.height} cm`, attrs: 'data-set="field" data-key="height"' }),
      row({ ic: 'today', title: '出生日期', value: NS.profile.birth, attrs: 'data-nf="you-birth"' }),
      row({ ic: 'user', title: '性别', value: NS.profile.sex, attrs: 'data-nf="you-sex"' }),
      row({ ic: 'weight', title: '体脂秤估算算法', value: NS.profile.algorithm, attrs: 'data-nf="you-alg"' })
    ], '身高用于 BMI；体成分估算还需要出生日期和性别。')}
    ${group('目标', [
      row({ ic: 'energy', title: '每日热量目标', value: `${fmtInt(NW.health.goalKcal)} kcal`, attrs: 'data-set="field" data-key="goal"' }),
      row({ ic: 'weight', title: '目标体重', value: `${NS.targetWeight} kg`, attrs: 'data-set="field" data-key="targetWeight"' })
    ])}
    ${group('预算', [row({ ic: 'wallet', title: '月度预算', value: money(NW.review.month.budget), attrs: 'data-set="field" data-key="budget"' })],
      '也可以在「今日」点热量目标、在「回顾」点预算直接修改。')}`;

  // ---------- Data flow ----------
  const flow = (ic, name, dir, what, when, conn, extra = '') => `<article class="flow-card">
    <header>${disc(ic)}<span class="row-main"><span class="row-title">${name}</span><span class="flow-dir ${dir.cls}">${dir.label}</span></span>${conn ? `<button class="ghost-button compact" data-set="conn" data-id="${conn}">调整</button>` : ''}</header>
    <dl><dt>内容</dt><dd>${what}</dd><dt>时机</dt><dd>${when}</dd>${extra}</dl></article>`;
  const OUT = { cls: 'out', label: '↑ 发送' }, IN = { cls: 'in', label: '↓ 接收' }, BOTH = { cls: 'both', label: '↕ 发送与接收' }, LOCAL = { cls: 'local', label: '● 仅本机' };
  builders.dataflow = () => {
    const netExt = NXData.extensions.filter((e) => e.permissions.some((p) => p.id === 'network' && p.granted)).length;
    return `<section class="flow-hub">${icon('phone')}<div><div class="row-title">这台手机</div><p>账本、餐食、体重、对话与记忆保存在本机 SQLite 中。没有 NaviWealth 服务器、账号或同步。</p></div></section>
      <div class="flow-spine">
        ${flow('brain', `AI 模型 · ${NS.model.provider}`, OUT, '你发送的文字和图片；助手按需读取的记录（限定日期）；已批准的记忆', `只在你点击发送后${NS.askBeforeSend ? '，发送前先询问' : ''}`, 'model')}
        ${flow('globe', '网页搜索 · Brave', BOTH, '发送：搜索词。接收：公开网页（按不可信内容处理）', '助手需要搜索时', 'search')}
        ${flow('watch', 'Garmin', IN, '每日汇总、睡眠、身体电量（只读）', '打开 App 时同步', 'garmin')}
        ${flow('weight', '体脂秤 · 蓝牙', IN, '体重与阻抗', '你测量时', 'scale')}
        ${flow('cloud', 'WebDAV 备份', OUT, '加密备份文件；备份密码只在本机', '每天一次，或手动备份', 'webdav')}
        ${flow('puzzle', `扩展 · ${extOn()} 个运行中`, LOCAL, '在本机沙箱中运行，只读取已授权的数据', `${netExt ? netExt + ' 个扩展有网络权限' : '没有扩展拥有网络权限'}`, null)}
      </div>`;
  };

  // ---------- Memories ----------
  builders.memories = () => `${group('', NS.memories.map((m, i) => row({ ic: 'brain', title: m.text, sub: `来自 ${m.source}`, attrs: `data-set="mem" data-i="${i}"` })))}
    <div class="sheet-actions single"><button class="ghost-button" data-set="mem" data-i="-1">${icon('plus')}添加记忆</button></div>
    <p class="set-note">记忆只有你确认后才会保存，并随对话一起进入加密备份。删除对话不会删除已确认的记忆。</p>`;

  // ---------- Smart scale: one foreground measurement → confirm → atomic weight + composition ----------
  const SCALE = { weight: '68.3', fat: '21.2', muscle: '51.6', water: '55.8' };
  function scaleMeasure(phone) {
    const h = host();
    h.updateSheet(phone, `<div class="scale-wait" role="status">${icon('weight')}<b>请赤脚站上体脂秤</b><span>保持站立直到读数稳定 · 约 5 秒</span><i class="scale-pulse"></i></div><div class="sheet-actions single"><button class="ghost-button quiet" data-action="close-sheet">取消</button></div>`);
    clearTimeout(phone._scaleTimer);
    phone._scaleTimer = setTimeout(() => { if (!phone.querySelector('.scale-wait')) return;
      h.updateSheet(phone, `${NDUI.T.hero({ ic: 'weight', title: '测量完成', sub: `体脂秤 · ${NS.profile.algorithm}`, figure: `<span class="number">${SCALE.weight}</span><small>kg</small>` })}${C.kvList([['体脂率', `${SCALE.fat}%`], ['肌肉量', `${SCALE.muscle} kg`], ['水分', `${SCALE.water}%`]])}${C.note('保存后写入今天的体重与身体成分，来源为体脂秤。')}<div class="sheet-actions"><button class="ghost-button" data-set="scale-measure">重新测量</button><button class="solid-button" data-set="scale-save">保存</button></div>`);
    }, 1600);
  }
  function scaleSave(phone) {
    const h = host(), now = NW.today.now;
    NW.days[0].records.push({ id: `scale-${Date.now()}`, kind: 'body', title: '记录体重', time: now, note: `体脂秤 · 体脂 ${SCALE.fat}%`, value: `${SCALE.weight} kg`, icon: 'weight' });
    NW.health.weight = SCALE.weight;
    h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { refreshAll(phone); h.toast(phone, `已保存 · ${SCALE.weight} kg · 体脂 ${SCALE.fat}%`); });
  }

  // ---------- Assets: list foot, archived, closed, rates ----------
  function assetsLinks(kind) {
    // Archives and the valuation source live under the list they belong to, as quiet text lines.
    const link = (attrs, text, cls = '') => `<button class="asset-link ${cls}" ${attrs}><span>${text}</span>${icon('chevron', 'chevron')}</button>`;
    const off = NW.accounts.filter((a) => a.archived), offSum = off.reduce((s, a) => s + NV.accountCny(a), 0);
    if (kind === 'accounts') return off.length ? `<div class="asset-links">${link('data-set="open" data-page="archived"', `已停用 ${off.length} 个${offSum ? ` · ${NV.money(offSum)}` : ''}`)}</div>` : '';
    const fx = (c) => (NV.FX[c] / 10000).toFixed(4);
    return `<div class="asset-links">${link('data-set="open" data-page="rates" aria-label="价格与汇率"', `<span class="number">12月5日收盘 · 美元 ${fx('USD')} · 港元 ${fx('HKD')}</span>`, 'source')}${NS.closed.length ? link('data-set="open" data-page="closed"', `已清仓 ${NS.closed.length} 个`) : ''}</div>`;
  }
  builders.rates = () => `${group('汇率 · 兑人民币', [
      row({ ic: 'rate', title: '1 美元', sub: '今天 10:00 · 公开行情', value: '7.1820', chevron: false, attrs: '' }),
      row({ ic: 'rate', title: '1 港元', sub: '今天 10:00 · 公开行情', value: '0.9210', chevron: false, attrs: '' })])}
    ${group('最新收盘', NW.holdings.map((h) => row({ ic: 'holding', title: h.name, sub: `${h.priceDate} · 公开行情`, value: `¥${(h.price / 10000).toFixed(4)}`, chevron: false, attrs: '' })),
      '手动价格不会被同日或更早的行情覆盖；缺少汇率时不计入净资产并会明确提示。')}`;
  builders.archived = () => { const off = NW.accounts.filter((a) => a.archived); return off.length ? group('', off.map((a) => `<div class="set-row"><button class="set-row-main" data-account="${a.id}">${disc(a.icon)}<span class="row-main"><span class="row-title">${a.name}</span><span class="row-sub">${a.type.split(' · ')[0]} · 停用于 ${a.archived}</span></span><span class="row-value number">${NV.moneyIn(a.minor, NV.curOf(a))}</span></button><button class="ghost-button compact" data-set="unarchive" data-id="${a.id}">恢复使用</button></div>`), '停用的账户保留全部流水；余额仍计入净资产，但不出现在资产列表和账户选择中。') : C.note('没有停用的账户。'); };
  builders.closed = () => group('', NS.closed.map((c) => row({ ic: 'holding', title: c.name, sub: c.note, value: `<span class="gain">${money(c.minor, true)}</span>`, chevron: false, attrs: '' })), '数值为累计实现收益。再次买入后会重新出现在持仓中。');

  // ---------- Connection sheets ----------
  const detail = (k, v) => `<div class="detail-row"><span>${k}</span><span>${v}</span></div>`;
  function connection(phone, id) {
    if (id === 'model') return NSec.openModel(phone);  // full pages for the high-risk connections
    if (id === 'webdav') return NSec.openBackup(phone);
    const h = host();
    const hero = (ic, name, sub, state, toneName) => NDUI.T.hero({ ic, title: name, sub, figure: `${dot(toneName)}<span>${state}</span>`, figureClass: 'is-status' });
    if (id === 'model') return h.sheet(phone, 'AI 模型', `${hero('brain', NS.model.provider, NS.model.model, '已连接', 'gain')}<p class="sheet-note">${icon('shield')}密钥只保存在本机，只会发送到下面的服务地址。</p>${detail('接口协议', NS.model.provider)}${detail('服务地址', NS.model.url)}${detail('模型', NS.model.model)}${detail('API 密钥', NS.model.key)}${NS.model.tested ? `<p class="set-note gain">${NS.model.tested}</p>` : ''}<div class="sheet-actions"><button class="ghost-button" data-set="conn-test">测试连接</button><button class="ghost-button" data-action="close-sheet">完成</button></div>`);
    if (id === 'search') return h.sheet(phone, '网页搜索', `${hero('globe', 'Brave Search', '网页搜索', '已就绪', 'gain')}<p class="sheet-note">${icon('globe')}只发送搜索词；网页内容按不可信资料处理，不会成为指令。</p>${detail('服务', 'Brave Search')}${detail('状态', `${dot('gain')}已就绪`)}${detail('API 密钥', '••••a71c')}<div class="sheet-actions single"><button class="ghost-button" data-action="close-sheet">完成</button></div>`);
    if (id === 'garmin') {
      if (!NS.garmin.ok) return h.sheet(phone, 'Garmin', `${hero('watch', 'Garmin', '个人 API · 只读', '密钥已过期', 'warn')}<p class="sheet-note warn">${icon('info')}Garmin 不接受当前密钥，可能已过期。显示的是 ${NS.garmin.last} 的数据。</p>
        <div class="field"><label for="garmin-key">个人 API 密钥</label><div class="field-input"><input id="garmin-key" type="password" value="gk_live_demo_key" autocomplete="off"></div><p class="field-hint">在 Garmin Connect 网页版 设置 → 个人 API 中重新创建。只读。</p></div>
        <div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">稍后</button><button class="solid-button" data-set="garmin-reconnect">重新连接</button></div>`);
      return h.sheet(phone, 'Garmin', `${hero('watch', 'Garmin', '个人 API · 只读', NS.garmin.last + '同步', 'gain')}${detail('状态', `${dot('gain')}已连接 · ${NS.garmin.last}`)}${detail('历史', `已覆盖${NS.garmin.history}`)}<div class="sheet-actions"><button class="ghost-button" data-set="garmin-backfill">同步近 1 年</button><button class="solid-button" data-set="toast" data-msg="已同步 · 刚刚">立即同步</button></div>`);
    }
    if (id === 'scale') return h.sheet(phone, '体脂秤', `${hero('weight', '体脂秤', '蓝牙', '可用', 'gain')}${detail('连接', '蓝牙 · 测量时自动连接')}${detail('上次测量', '今天 14:20 · 68.4 kg')}${detail('估算算法', NS.profile.algorithm)}<div class="sheet-actions single"><button class="solid-button" data-set="scale-measure">开始测量</button></div>`);
    if (id === 'webdav') return h.sheet(phone, 'WebDAV 备份', `${hero('cloud', 'WebDAV 备份', NS.webdav.url, NS.webdav.last + '已备份', 'gain')}<p class="sheet-note">${icon('shield')}备份在本机加密后才上传，备份密码只保存在本机。</p>${detail('文件夹', NS.webdav.url)}${detail('账号', NS.webdav.user)}${detail('自动备份', '每天 · 已开启')}${detail('上次备份', `${NS.webdav.last} · 含照片`)}<div class="sheet-actions"><button class="ghost-button" data-set="restore">恢复…</button><button class="solid-button" data-set="backup-now">立即备份</button></div>`);
  }

  // ---------- Fields: settings auto-save ----------
  const FIELDS = {
    goal: { title: '每日热量目标', unit: 'kcal', hint: '500–10000 千卡，可留空不设目标。', get: () => String(NW.health.goalKcal), parse: (t) => /^\d{3,5}$/.test(t) && +t >= 500 && +t <= 10000 ? +t : null, apply: (v) => { NW.health.goalKcal = v; }, error: '请输入 500–10000 之间的整数。' },
    budget: { title: '月度预算', unit: 'CNY', hint: '人民币，最多两位小数。回顾里的周预算按月折算。', get: () => (NW.review.month.budget / 100).toFixed(2), parse: (t) => { const m = /^(\d{1,7})(?:\.(\d{1,2}))?$/.exec(t); return m && +m[1] > 0 ? +m[1] * 100 + +(m[2] || '0').padEnd(2, '0') : null; }, apply: (v) => { NW.review.month.budget = v; }, error: '请输入大于 0 的金额，最多两位小数。' },
    targetWeight: { title: '目标体重', unit: 'kg', hint: '可选。今日显示当天与目标的差距。', get: () => NS.targetWeight, parse: (t) => /^\d{2,3}(\.\d)?$/.test(t) && +t >= 20 && +t <= 400 ? (+t).toFixed(1) : null, apply: (v) => { NS.targetWeight = v; }, error: '请输入 20–400 之间的体重，最多一位小数。' },
    height: { title: '身高', unit: 'cm', hint: '80–230 厘米。', get: () => String(NS.profile.height), parse: (t) => /^\d{2,3}$/.test(t) && +t >= 80 && +t <= 230 ? +t : null, apply: (v) => { NS.profile.height = v; }, error: '请输入 80–230 之间的整数。' }
  };
  function openField(phone, key) {
    const f = FIELDS[key]; fields.set(phone.id, key);
    host().sheet(phone, f.title, `<div class="field big"><div class="field-input"><input data-field="${key}" inputmode="decimal" value="${f.get()}" aria-label="${f.title}"><span class="field-unit">${f.unit}</span></div><p class="field-hint">${f.hint}</p><p class="field-status" aria-live="polite"></p></div><div class="sheet-actions single"><button class="ghost-button" data-action="close-sheet">完成</button></div>`);
    const input = phone.querySelector(`[data-field="${key}"]`); input.focus(); input.select();
  }
  document.addEventListener('input', (e) => {
    const input = e.target, key = input.dataset?.field; if (!key) return;
    const phone = input.closest('.phone'), f = FIELDS[key], status = phone.querySelector('.field-status'), v = f.parse(input.value.trim());
    input.closest('.field').classList.toggle('invalid', v === null);
    if (v === null) { status.className = 'field-status warn'; status.textContent = f.error; return; }
    f.apply(v); refreshAll(phone); status.className = 'field-status gain'; status.innerHTML = `${icon('check')}已自动保存`;
  });


  // ---------- Memories: explicit save ----------
  function memorySheet(phone, i) {
    const m = NS.memories[i];
    host().sheet(phone, i >= 0 ? '编辑记忆' : '添加记忆', `<div class="field"><label for="mem-text">记忆内容</label><textarea id="mem-text" class="field-textarea" maxlength="280">${m ? m.text : ''}</textarea><p class="field-error" data-err="mem"></p></div>
      <div class="sheet-actions">${i >= 0 ? `<button class="ghost-button danger" data-set="mem-delete" data-i="${i}">删除</button>` : '<button class="ghost-button quiet" data-action="close-sheet">取消</button>'}<button class="solid-button" data-set="mem-save" data-i="${i}">保存</button></div>`);
  }

  // ---------- Router ----------
  function click(phone, b) {
    const d = b.dataset, h = host();
    switch (d.set) {
      case 'back': back(phone); break;
      case 'open': openPage(phone, d.page, { you: '身体档案 · 目标 · 预算', dataflow: '数据去向', memories: '已保存的记忆', rates: '价格与汇率', archived: '已停用账户', closed: '清仓记录' }[d.page]); break;
      case 'conn': connection(phone, d.id); break;
      case 'fix': if (d.id === 'garmin') connection(phone, 'garmin'); else if (d.id === 'model') NSec.openModel(phone); break;
      case 'garmin-reconnect': {
        b.disabled = true; b.textContent = '正在连接…';
        setTimeout(() => { NS.garmin = { ok: true, last: '刚刚' }; NS.attention = NS.attention.filter((i) => i.id !== 'garmin');
          h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { refreshAll(phone); h.toast(phone, 'Garmin 已重新连接 · 补齐 2 天数据'); }); }, 700);
        break;
      }
      case 'conn-test': { b.disabled = true; b.textContent = '正在测试…'; setTimeout(() => { NS.model.tested = '连接正常 · 0.8 秒 · 支持图片输入'; connection(phone, 'model'); }, 600); break; }
      case 'backup-now': { b.disabled = true; b.textContent = '正在备份…'; setTimeout(() => { NS.webdav.last = '刚刚'; h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { refreshPages(phone); h.toast(phone, '已备份 · 刚刚'); }); }, 700); break; }
      case 'ask': NS.askBeforeSend = !NS.askBeforeSend; refreshPages(phone); h.toast(phone, NS.askBeforeSend ? '发送前询问 · 已开启' : '发送前询问 · 已关闭'); break;
      case 'field': case 'goal': case 'budget': openField(phone, d.set === 'field' ? d.key : d.set); break;
      case 'add': h.sheet(phone, '添加', `<div class="detail-group">${row({ ic: 'sparkle', title: '告诉 AI 要添加什么', sub: '说一句话，AI 整理成卡片，你确认后才保存', attrs: 'data-action="chat" data-prefill=""' })}${row({ ic: 'import', title: '导入账单', sub: '从文件导入，结果先成为待确认草稿', attrs: 'data-imp="start"' })}</div>
        ${C.section('可以这样说')}<div class="chat-suggestions add-examples"><button data-action="chat" data-prefill="加一个交通银行信用卡，账单日 18 号，额度 3 万">加一个交通银行信用卡，账单日 18 号</button><button data-action="chat" data-prefill="昨天买了 1000 份中证500ETF，5.912，招行付的，手续费 5 块">昨天买了 1000 份中证500ETF，5.912</button><button data-action="chat" data-prefill="加一个现金账户，余额 500 元">加一个现金账户，余额 500 元</button></div>`); break;
      case 'unarchive': { const a = NW.accounts.find((x) => x.id === d.id); delete a.archived; refreshAll(phone); h.toast(phone, `已恢复使用 · ${a.name}`); break; }
      case 'restore': h.closeSheet(phone.querySelector('.sheet-backdrop'), () => NSec.openBackup(phone)); break;
      case 'scale-measure': scaleMeasure(phone); break;
      case 'garmin-backfill': h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { h.toast(phone, '正在补齐近 1 年…'); setTimeout(() => { NS.garmin.history = '近 1 年 · 365 天'; refreshAll(phone); h.toast(phone, '已补齐近 1 年 · 新增 275 天'); }, 1200); }); break;
      case 'scale-save': scaleSave(phone); break;
      case 'mem': memorySheet(phone, Number(d.i)); break;
      case 'mem-save': {
        const text = phone.querySelector('#mem-text').value.trim(), i = Number(d.i);
        if (!text) { const el = phone.querySelector('[data-err="mem"]'); el.textContent = '请填写记忆内容。'; el.closest('.field').classList.add('invalid'); break; }
        if (i >= 0) NS.memories[i].text = text; else NS.memories.unshift({ text, source: '你手动添加' });
        h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { refreshPages(phone); h.toast(phone, '记忆已保存'); }); break;
      }
      case 'mem-delete': { const i = Number(d.i); h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { NS.memories.splice(i, 1); refreshPages(phone); h.toast(phone, '记忆已删除'); }); break; }
      case 'toast': h.toast(phone, d.msg); break;
      default: break;
    }
  }

  // Detail pages register their own builders (account:<id>, holding:<id>) and an optional header action.
  const openDetail = (phone, id, title, build, action) => { builders[id] = build; openPage(phone, id, title, action); };
  return { click, openSettings: (phone) => openPage(phone, 'settings', '设置'), openDetail, back, assetsLinks, refreshPages, refreshAll, row, group, state: NS };
})();
