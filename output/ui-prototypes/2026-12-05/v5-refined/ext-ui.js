// Extension UI (prototype): management, permissions, AI-drafted proposals, quick logging and
// event actions. Every button carries data-ext and is routed here by interact.js.
const NXUI = (() => {
  'use strict';
  const host = () => window.__nv;
  const P = () => NXData.proposal;
  const disc = (name, cls = '') => `<span class="row-icon ${cls}">${icon(name)}</span>`;
  // Thin aliases over the shared components so proposal and install surfaces match everything else.
  const tags = C.tags;
  const section = (title, body) => `${C.section(title)}${body}`;
  const group = (rows) => C.list(rows);

  // ---------- Management and detail: full pages on the detail template ----------
  function managementBody() {
    const rows = NXData.extensions.map((e) => `<div class="set-row ext-row">
      <button class="ext-row-main" data-ext="detail" data-id="${e.id}">${disc(e.icon)}<span class="row-main"><span class="row-title">${e.name}</span><span class="row-sub">${e.publisher} · v${e.version} · ${e.mounts.length} 处挂载</span></span></button>
      ${C.sw(e.enabled, `data-ext="toggle" data-id="${e.id}"`, `启用${e.name}`)}</div>`);
    return `${C.notice('shield', '扩展只能在四个页面里挂载内容，在沙箱中运行；写入核心数据一律先成为草稿，由你确认。')}
      ${C.section(`已安装 · ${NXData.extensions.length}`)}${C.list(rows)}
      ${NDUI.T.actions([{ ic: 'sparkle', label: '用 AI 创建', attrs: 'data-ext="create"' }, { ic: 'import', label: '从文件导入', attrs: 'data-ext="import"' }])}`;
  }
  const openManagement = (phone) => NSUI.openDetail(phone, 'extensions', '扩展', managementBody);

  function detailBody(id) {
    const e = NX.ext(id); if (!e) return C.note('这个扩展已卸载。');
    const T = NDUI.T, depOff = e.requires && !NX.active(e.requires);
    const state = !e.enabled ? ['', '已停用'] : depOff ? ['warn', `依赖的「${NX.ext(e.requires)?.name || e.requires}」已停用`] : ['gain', '运行中'];
    const source = e.publisher === '由 AI 生成' ? e.source : `${e.publisher} · ${e.source}`;
    const perms = e.permissions.map((p) => C.row({ title: p.label, sub: p.detail, cls: 'ext-perm', trailing: p.required ? '<span class="set-value">始终开启</span>' : C.sw(p.granted, `data-ext="perm" data-id="${e.id}" data-perm="${p.id}"`, p.label) }));
    const versions = e.versions.map((v) => C.row({ ic: 'history', title: `v${v.v}`, sub: `${v.date} · ${v.note}`, cls: 'ext-perm', trailing: v.v === e.version ? '<em class="tag">当前</em>' : `<button class="ghost-button compact" data-ext="rollback" data-id="${e.id}" data-v="${v.v}">回滚</button>` }));
    const log = NXData.audit.filter((a) => a.ext === e.id).slice(0, 4).map((a) => C.row({ ic: 'history', title: a.text, sub: a.time, cls: 'ext-log' }));
    return `${T.hero({ ic: e.icon, title: e.name, sub: `${source} · v${e.version}`, figure: `<i class="state-dot ${state[0]}"></i><span>${state[1]}</span>`, figureClass: 'is-status', line: e.description })}
      ${T.actions([{ ic: e.enabled ? 'close' : 'check', label: e.enabled ? '停用' : '启用', attrs: `data-ext="toggle" data-id="${e.id}"` }, { ic: 'sparkle', label: '用 AI 修改', attrs: `data-ext="ai-edit" data-id="${e.id}"` }])}
      ${C.section('挂载位置')}${C.tags(e.mounts)}
      ${C.section('权限')}${C.list(perms)}
      ${NXP.settingsView(e.id) ? `${C.section('设置')}${NXP.settingsView(e.id)}` : e.settings ? `${C.section('设置')}${C.kvList([['每日上限', `${e.settings.limitMg} mg`], ['每杯估算', `${e.settings.mgPerCup} mg`]])}` : ''}
      ${e.published ? `${C.section('公开的事实')}${C.kvList(e.published.map((f) => [f.label, NX.granted(e.id, 'publish-facts') ? '回顾解读可引用' : '未公开']))}${C.note('其他扩展不能读取；跨扩展读取需要单独授权（尚未开放）。')}` : ''}
      ${e.api ? `${C.section('兼容与测试')}${C.kvList([['宿主 API', `v${e.api} · 与本机 v${NXP.API} 兼容`], ...e.tests.map(([t, ok]) => [t, ok ? '通过' : '<span class="warn">未通过</span>'])])}${C.section('预算')}${C.kvList(e.budget)}` : ''}
      ${C.section('数据')}${C.kvList([['占用', `约 ${e.storageKb} KB · 含在加密备份中`], ['导出扩展与数据', '', `data-ext="export" data-id="${e.id}"`]])}
      ${C.section('版本')}${C.list(versions)}
      ${C.section('最近调用')}${log.length ? C.list(log) : C.note('暂无调用。')}
      ${T.quiet([{ label: '卸载扩展', danger: true, attrs: `data-ext="uninstall" data-id="${e.id}"`, note: '卸载后挂载的内容会消失；可以选择保留数据。' }])}`;
  }
  const openDetail = (phone, id) => NSUI.openDetail(phone, `ext:${id}`, NX.ext(id).name, () => detailBody(id));

  // ---------- AI proposal ----------
  function proposalCard() {
    const p = P();
    const actions = p.installed ? `<p class="ext-done">${icon('check')}已安装 · 已出现在今日与回顾</p>`
      : p.dismissed ? '<p class="ext-text muted">已放弃这个提案。</p>'
      : `<div class="ext-actions"><button class="ghost-button quiet" data-ext="proposal-dismiss">放弃</button><button class="ghost-button" data-ext="proposal-edit">修改</button><button class="solid-button" data-ext="proposal-install">安装</button></div>`;
    return `<article class="ext-proposal">
      <header class="ext-hero">${disc(p.icon, 'large')}<div><div class="row-title">${p.name}<em class="tag warn">提案</em></div><div class="row-sub">v${p.version} · ${p.publisher}</div></div></header>
      <p class="ext-text">${p.description}</p>
      ${section('挂载位置', tags(p.mounts))}
      ${section('会使用', `<ul class="ext-list">${p.permissions.map((x) => `<li>${icon('check')}${x.label}<small>${x.detail}</small></li>`).join('')}</ul>`)}
      ${section('不会访问', tags(p.noAccess, 'muted'))}
      ${section('预览 · 示例数据', NX.view(NX.scripts.supplements.preview(p.sample)))}
      <details class="ext-code"><summary>${icon('code')}查看清单与代码</summary><pre>${p.manifest}</pre><pre>${p.script}</pre></details>
      ${actions}</article>`;
  }
  function installConfirm(phone) {
    const p = P();
    host().sheet(phone, `安装「${p.name}」`, `<p class="sheet-note">${icon('shield')}由 AI 生成的扩展与外来扩展一样按不可信处理：只获得下面列出的权限，在沙箱中运行。</p>
      ${group(p.permissions.map((x) => C.row({ title: x.label, sub: x.detail, cls: 'ext-perm', trailing: '<em class="tag">必需</em>' })))}
      ${section('不会访问', tags(p.noAccess, 'muted'))}
      <div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button" data-ext="proposal-confirm">安装并启用</button></div>`);
  }
  const refreshProposalCards = () => document.querySelectorAll('.chat-message.ext-card-message').forEach((m) => { m.innerHTML = proposalCard(); });

  function reply(text) {
    if (!/扩展/.test(text)) return null;
    return { text: '我按你的描述起草了一个扩展。安装前请检查它挂载在哪里、会使用哪些权限；它不会访问财务、健康数据和网络。', card: 'proposal' };
  }

  // ---------- Quick logging ----------
  function toastUndo(phone, text, eventId) {
    phone.querySelector('.toast')?.remove();
    const t = document.createElement('div'); t.className = 'toast'; t.setAttribute('role', 'status');
    t.innerHTML = `${icon('check')}<span>${text}</span><button class="toast-action" data-ext="undo" data-event="${eventId}">撤销</button>`;
    phone.append(t); setTimeout(() => { t.classList.add('leaving'); setTimeout(() => t.remove(), 240); }, 4000);
  }
  function quickLog(phone, kindId, value) {
    const k = NX.kind(kindId), e = NX.logEvent(kindId, value, '今日快捷记录'); if (!e) return;
    host().refresh();
    toastUndo(phone, `已记录 · ${k.name}${k.value.type === 'quantity' ? ' +' + e.value + ' ' + k.value.unit : k.value.type === 'scale' ? ' ' + e.value + '/' + k.value.max : ''}`, e.id);
  }
  function scalePicker(phone, kindId) {
    const k = NX.kind(kindId);
    host().sheet(phone, `${k.name} · 程度`, `<div class="ext-scale" role="group" aria-label="${k.name}程度">${Array.from({ length: k.value.max }, (_, i) => `<button data-ext="scale" data-kind="${k.id}" data-value="${i + 1}"><span class="number">${i + 1}</span></button>`).join('')}</div><p class="ext-scale-legend"><span>轻微</span><span>剧烈</span></p>`);
  }

  // ---------- Event detail and AI review ----------
  function eventDetail(phone, r) {
    const T = NDUI.T, aiOk = r.eventKind === 'headache' && NX.granted('events', 'ai');
    host().sheet(phone, '事件', `${T.hero({ ic: r.icon, title: r.title, sub: `${r.time} · 来自「${NX.ext(r.ext)?.name}」扩展`, figure: `<span class="number">${r.value}</span>` })}
      ${T.section('详情', T.facts([['时间', r.time], ['来源', `${NX.ext(r.ext)?.name} 扩展`], r.rawNote ? ['备注', r.rawNote] : null]))}
      ${aiOk ? `<button class="ext-action" data-ext="ai-review" data-event="${r.id}">${icon('sparkle')}<span class="row-main"><span class="row-title">AI 复盘</span><span class="row-sub">通用事件 · 读取前一晚睡眠与当天咖啡 · 1 次模型请求</span></span>${icon('chevron', 'chevron')}</button>` : ''}
      ${T.quiet([{ label: '删除这条记录', danger: true, attrs: `data-ext="delete-event" data-event="${r.id}"`, note: '只删除这条事件，不影响其他记录。' }])}`);
  }
  function aiReview(phone) {
    const state = host().stateFor(phone);
    state.chat.push({ role: 'user', text: '复盘 12月4日 16:30 的头疼' },
      { role: 'assistant', text: '这次头疼程度 3/5。前一晚睡了 7小时05分，比你近 30 天平均（7小时34分）少 29 分钟；当天上午喝了 2 杯咖啡；你备注了「下午盯屏幕时间长」。以上数字由「通用事件」扩展计算，我只做整理，这不是医疗判断。要不要以后记录头疼时顺便记下屏幕时间？' });
    NX.audit('events', 'AI 复盘 · 读取睡眠摘要 1 天、咖啡事件 1 天 · 1 次模型请求');
    host().closeSheet(phone.querySelector('.sheet-backdrop'), () => host().openChat(phone));
  }

  // ---------- Router ----------
  function click(phone, b) {
    const d = b.dataset, h = host();
    const pages = () => NSUI.refreshPages(phone);
    const chatWith = (text) => { h.stateFor(phone).draft = text; const sh = phone.querySelector('.sheet-backdrop'); if (sh) h.closeSheet(sh, () => h.openChat(phone)); else h.openChat(phone); };
    switch (d.ext) {
      case 'log': { const k = NX.kind(d.kind); if (k?.value.type === 'scale') scalePicker(phone, d.kind); else quickLog(phone, d.kind); break; }
      case 'scale': h.closeSheet(phone.querySelector('.sheet-backdrop'), () => quickLog(phone, d.kind, Number(d.value))); break;
      case 'undo': NX.removeEvent(d.event); b.closest('.toast')?.remove(); h.refresh(); h.toast(phone, '已撤销'); break;
      case 'delete-event': { const id = d.event; h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { NX.removeEvent(id); h.refresh(); h.toast(phone, '已删除'); }); break; }
      case 'manage': openManagement(phone); break;
      case 'detail': openDetail(phone, d.id); break;
      case 'toggle': {
        const e = NX.ext(d.id); NX.setEnabled(d.id, !e.enabled); h.refresh(); pages();
        h.toast(phone, `${e.enabled ? '已启用' : '已停用'} · ${e.name}`); break;
      }
      case 'perm': { const p = NX.ext(d.id).permissions.find((x) => x.id === d.perm); if (p && !p.required) { p.granted = !p.granted; NX.audit(d.id, `${p.granted ? '授予' : '撤销'}权限 · ${p.label}`); h.refresh(); pages(); } break; }
      case 'rollback': { const e = NX.ext(d.id); e.version = d.v; NX.audit(d.id, `回滚到 v${d.v}`); pages(); h.toast(phone, `已回滚到 v${d.v}`); break; }
      case 'export': h.toast(phone, '已生成扩展包（原型中不写入文件）'); break;
      case 'uninstall': {
        const e = NX.ext(d.id);
        h.sheet(phone, `卸载「${e.name}」`, `<p class="sheet-note">${icon('shield')}卸载后它挂载的内容会消失。数据可以保留，重新安装时恢复。</p><div class="sheet-actions stacked"><button class="ghost-button" data-ext="uninstall-keep" data-id="${e.id}">卸载并保留数据</button><button class="ghost-button danger" data-ext="uninstall-delete" data-id="${e.id}">卸载并删除数据</button></div>`); break;
      }
      case 'uninstall-keep': case 'uninstall-delete': {
        const name = NX.ext(d.id).name, keep = d.ext === 'uninstall-keep';
        NX.uninstall(d.id, keep); h.refresh(); refreshProposalCards();
        h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { NSUI.back(phone); setTimeout(() => { pages(); h.toast(phone, `已卸载 · ${name}${keep ? '（数据保留）' : ''}`); }, 280); }); break;
      }
      case 'create': {
        chatWith('帮我做一个补剂打卡扩展：每天记录维生素D和鱼油，每周看漏吃了几次'); break;
      }
      case 'ai-edit': {
        chatWith(`修改「${NX.ext(d.id).name}」扩展：`); break;
      }
      case 'import': h.sheet(phone, '从文件导入', `<p class="sheet-note">${icon('shield')}选择 .nshpkg 扩展包。第三方包还需发布者的 .pub 验证密钥；通过签名验证后审查清单、代码与权限。原型中不可用。</p><div class="sheet-actions"><button class="ghost-button" data-action="close-sheet">知道了</button></div>`); break;
      case 'proposal-install': installConfirm(phone); break;
      case 'proposal-confirm': {
        NX.install(P());
        h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { h.refresh(); pages(); refreshProposalCards(); h.toast(phone, `已安装 · ${P().name}`); }); break;
      }
      case 'proposal-edit': { const ta = phone.querySelector('.composer textarea'); if (ta) { ta.value = '把鱼油改成每两天一次，并在周日提醒我看本周情况'; ta.dispatchEvent(new Event('input')); ta.focus(); } break; }
      case 'proposal-dismiss': P().dismissed = true; refreshProposalCards(); break;
      case 'ai-review': aiReview(phone); break;
      default: if (typeof NXP !== 'undefined') NXP.click(phone, b); break;
    }
  }

  return { click, reply, proposalCard, eventDetail, openManagement };
})();
