// High-risk settings (prototype): model account editor and backup & restore, plus profile pickers.
// Connection credentials save only on an explicit, validated Save (a half-typed URL or key must
// never become live); restore is staged: impact → passphrase → checks (dry run) → explicit confirm.
// Restoring in the prototype does not change the demo data.
const NSec = (() => {
  'use strict';
  const host = () => window.__nv, S = () => NSUI.state;
  const PROTOCOLS = [
    { value: 'anthropic', label: 'Anthropic Messages', short: 'Anthropic', url: 'https://api.anthropic.com', model: 'claude-sonnet-5-5' },
    { value: 'openai-chat', label: 'OpenAI Chat Completions', short: 'OpenAI Chat', url: 'https://api.openai.com/v1', model: '' },
    { value: 'openai-responses', label: 'OpenAI Responses', short: 'OpenAI Responses', url: 'https://api.openai.com/v1', model: '', sub: '使用本地历史，关闭服务器端的响应存储' }
  ];
  const proto = (v) => PROTOCOLS.find((p) => p.value === v);
  const forms = new Map(), flows = new Map();
  const val = (phone, id) => phone.querySelector(`[data-dtf="${id}"]`)?.value.trim() ?? '';
  const isLocal = (u) => /^http:\/\/(localhost|127\.0\.0\.1|192\.168\.)/.test(u);

  // ---------- Model account ----------
  function modelForm(phone) {
    const m = S().model;
    const f = { protocol: m.protocol || 'anthropic', url: m.url, model: m.model, key: m.keyValue || 'sk-ant-demo-key-3f9a', result: null, testing: false }; forms.set(phone.id, f); return f;
  }
  function modelBody(phone) {
    const f = forms.get(phone.id), m = S().model, T = NDUI.T, p = proto(f.protocol);
    const state = f.testing ? ['', '正在测试…'] : f.result ? (f.result.ok ? ['gain', '连接正常'] : ['warn', '连接失败']) : m.configured !== false ? ['gain', '已连接'] : ['warn', '未设置'];
    const result = f.testing ? C.notice('history', '正在连接服务地址…') : f.result ? C.notice(f.result.ok ? 'check' : 'info', `${f.result.text}${f.result.code ? ` · 代码 ${f.result.code} · v0.30.1` : ''}`, f.result.ok ? 'ok' : 'warn') : '';
    return `${T.hero({ ic: 'brain', title: p.short, sub: f.model || '未填写模型', figure: `<i class="state-dot ${state[0]}"></i><span>${state[1]}</span>`, figureClass: 'is-status' })}
      ${C.section('连接')}${C.list([C.row({ ic: 'link', title: '接口协议', value: p.label, attrs: 'data-nf="protocol"' })])}
      ${NDUI.field('m-url', '服务地址', f.url, '', '以 https:// 开头；本地服务可用 http://localhost')}
      ${NDUI.field('m-model', '模型', f.model, '', '需要支持图片输入，用于照片识别。')}
      ${NF.secureField('m-key', 'API 密钥', f.key, '只保存在本机，只会发送到上面的服务地址；本地服务可不填。')}
      ${result}${T.actions([{ ic: 'history', label: f.testing ? '正在测试…' : '测试连接', attrs: 'data-nf="m-test"' }])}
      ${C.section('授权范围')}${C.kvList([['发送内容', '你发送的文字和图片、账户名称、按需读取的记录、已批准的记忆'], ['生效范围', '只对这个服务地址和模型；更换后下次发送前重新询问'], ['发送前询问', S().askBeforeSend ? '开启' : '关闭']])}
      <div class="sheet-actions page-actions"><button class="ghost-button quiet" data-set="back">取消</button><button class="solid-button" data-nf="m-save">保存</button></div>
      ${T.quiet([{ label: '移除模型账户', danger: true, attrs: 'data-nf="m-remove"', note: '移除后对话、照片识别与回顾解读暂不可用；已有记录、明细与账单导入不受影响。' }])}`;
  }
  const syncForm = (phone) => { const f = forms.get(phone.id); if (phone.querySelector('[data-dtf="m-url"]')) Object.assign(f, { url: val(phone, 'm-url'), model: val(phone, 'm-model'), key: val(phone, 'm-key') }); return f; };
  function validateModel(phone, f) {
    const okUrl = NDUI.fieldErr(phone, 'm-url', /^https:\/\/\S+$/.test(f.url) || isLocal(f.url) ? '' : '请输入以 https:// 开头的地址。');
    const okModel = NDUI.fieldErr(phone, 'm-model', f.model ? '' : '请输入模型名称。');
    const okKey = NDUI.fieldErr(phone, 'm-key', f.key || isLocal(f.url) ? '' : '请输入 API 密钥。');
    return okUrl && okModel && okKey;
  }
  function testModel(phone) {
    const f = syncForm(phone); if (!validateModel(phone, f)) return;
    f.testing = true; f.result = null; NSUI.refreshPages(phone);
    setTimeout(() => {
      f.testing = false;
      f.result = /bad/.test(f.key) ? { ok: false, text: '服务拒绝了这个密钥（认证失败）。请检查密钥是否有效、是否有权限。', code: 'AUTH-401' }
        : /offline/.test(f.url) ? { ok: false, text: '连不上服务地址。请检查网络或地址。', code: 'NET-UNREACHABLE' }
        : /text/.test(f.model) ? { ok: false, text: '这个模型不支持图片输入，照片识别将不可用。', code: 'MODEL-NO-IMAGE' }
        : { ok: true, text: '连接正常 · 0.8 秒 · 支持图片输入' };
      NSUI.refreshPages(phone);
    }, 700);
  }
  function saveModel(phone) {
    const f = syncForm(phone); if (!validateModel(phone, f)) return;
    const m = S().model, changed = m.url !== f.url || m.model !== f.model, p = proto(f.protocol);
    Object.assign(m, { protocol: f.protocol, provider: p.short, url: f.url, model: f.model, keyValue: f.key, key: f.key ? `••••${f.key.slice(-4)}` : '未填写', configured: true });
    S().attention = S().attention.filter((a) => a.id !== 'model');
    if (changed) document.querySelectorAll('.phone').forEach((ph) => { host().stateFor(ph).consented = false; });
    NSUI.back(phone); setTimeout(() => { NSUI.refreshAll(phone); host().toast(phone, changed ? '已保存 · 地址或模型已变化，下次发送前重新询问' : '已保存'); }, 280);
  }
  const openModel = (phone) => { modelForm(phone); NSUI.openDetail(phone, 'model', 'AI 模型', () => modelBody(phone)); };

  // ---------- Backup & restore ----------
  const B = {
    auto: true, photos: true, passphrase: 'navi1234',
    list: [
      { id: 'b1', when: '今天 09:12', size: '12.4 MB', ver: 'v0.30.1', photos: true, counts: { records: 214, accounts: 4, memories: 4 } },
      { id: 'b2', when: '12月4日 09:05', size: '12.1 MB', ver: 'v0.30.1', photos: true, counts: { records: 205, accounts: 4, memories: 4 } },
      { id: 'b3', when: '12月1日 21:40', size: '3.2 MB', ver: 'v0.30.0', photos: false, counts: { records: 188, accounts: 4, memories: 3 } },
      { id: 'bad', when: '11月28日 08:00', size: '0.2 MB', ver: '—', corrupt: true }
    ]
  };
  const current = () => ({ records: 216 + NW.days.reduce((t, d) => t + d.records.length, 0) - 16, accounts: NW.accounts.length, memories: S().memories.length });
  function backupBody() {
    const T = NDUI.T, w = S().webdav;
    if (!w.url) return `${T.hero({ ic: 'cloud', title: 'WebDAV 备份', sub: '未设置', figure: '<i class="state-dot"></i><span>没有自动备份</span>', figureClass: 'is-status', line: '设置后每天在本机加密并上传' })}${T.actions([{ ic: 'cloud', label: '设置 WebDAV', attrs: 'data-nf="b-edit"' }, { ic: 'file', label: '导出到文件', attrs: 'data-nf="b-export"' }])}${C.list([C.row({ ic: 'import', title: '从文件恢复', sub: '选择 .nwbak 备份文件', attrs: 'data-nf="r-start" data-id="b2"' })])}`;
    return `${T.hero({ ic: 'cloud', title: 'WebDAV 备份', sub: w.url, figure: `<i class="state-dot gain"></i><span>${w.last} 已备份</span>`, figureClass: 'is-status', line: `${B.auto ? '自动备份已开启 · 每天一次' : '自动备份已关闭'} · 在本机加密后上传` })}
      ${T.actions([{ ic: 'cloud', label: '立即备份', attrs: 'data-nf="b-now"' }, { ic: 'file', label: '导出到文件', attrs: 'data-nf="b-export"' }])}
      ${C.section('文件夹与账户', `<button class="text-button" data-nf="b-edit">编辑</button>`)}${C.kvList([['文件夹', w.url], ['账号', w.user], ['应用密码', '已保存 · 只在本机']])}
      ${C.list([C.row({ ic: 'history', title: '自动备份', sub: '每天打开或返回 App 时', trailing: C.sw(B.auto, 'data-nf="b-auto"', '自动备份') })])}
      ${C.section('加密')}${C.kvList([['备份密码', '已设置 · 只在本机', 'data-nf="b-pass"']])}${C.note('没有备份密码，任何备份都打不开。模型与 WebDAV 密钥不会进入备份。')}
      ${C.section(`WebDAV 上的备份 · ${B.list.length}`)}${C.list(B.list.map((b) => C.row({ ic: 'file', title: b.when, sub: b.corrupt ? `${b.size} · 无法读取` : `${b.size} · ${b.ver}${b.photos ? ' · 含照片' : ''}`, value: b.corrupt ? '<span class="warn">损坏</span>' : undefined, attrs: `data-nf="r-start" data-id="${b.id}"` })))}
      ${C.list([C.row({ ic: 'import', title: '从文件恢复', sub: '选择 .nwbak 备份文件', attrs: 'data-nf="r-start" data-id="b2"' })])}
      ${T.quiet([{ label: '清除 WebDAV 配置', danger: true, attrs: 'data-nf="b-clear"', note: '只清除这台手机上的文件夹、账号与密码，不删除服务器上的备份。' }])}`;
  }
  const openBackup = (phone) => NSUI.openDetail(phone, 'backup', '备份与恢复', backupBody);

  function restoreBody(phone) {
    const r = flows.get(phone.id), b = B.list.find((x) => x.id === r.id), T = NDUI.T, cur = current();
    if (r.step === 'corrupt') return `${C.notice('info', '这不是可读取的 NaviWealth 备份，可能已损坏或被改动。当前数据没有任何改动。', 'warn')}<div class="sheet-actions single"><button class="ghost-button" data-action="close-sheet">知道了</button></div>`;
    const head = T.hero({ ic: 'file', title: `恢复 ${b.when} 的备份`, sub: `${b.ver} · ${b.size}${b.photos ? ' · 含照片' : ''}` });
    if (r.step === 'intro') return `${head}${C.notice('info', '恢复会替换当前的全部记录、账本、回顾笔记、对话与记忆。', 'warn')}
      ${C.section('将发生的变化')}${C.kvList([['记录', `当前 ${cur.records} 条 → ${b.counts.records} 条`], ['账户', `当前 ${cur.accounts} 个 → ${b.counts.accounts} 个`], ['记忆', `当前 ${cur.memories} 条 → ${b.counts.memories} 条`]])}
      ${NF.secureField('r-pass', '备份密码', '', '原型中的备份密码为 navi1234。')}
      ${C.list([C.row({ ic: 'shield', title: '恢复前先备份当前数据', sub: '出问题时可以回到现在', trailing: C.sw(r.safety, 'data-nf="r-safety"', '恢复前先备份当前数据') })])}
      <div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button" data-nf="r-verify">校验备份</button></div>`;
    if (r.step === 'checks' || r.step === 'confirm') {
      const items = ['解密备份', '校验完整性', '检查版本兼容', '预演恢复（不写入）'];
      const rows = items.map((t, i) => C.row({ ic: i < r.done ? 'check' : 'history', title: t, value: i < r.done ? '<span class="gain">通过</span>' : i === r.done ? '进行中…' : '等待', cls: i < r.done ? 'chk-done' : '' }));
      if (r.step === 'checks') return `${head}${C.section('校验')}${C.list(rows)}${C.note('校验期间不会改动任何数据。')}`;
      return `${head}${C.section('校验')}${C.list(rows)}
        ${C.notice('info', `确认后会用这份备份替换当前数据${r.safety ? '；当前数据会先另存为一份备份' : ''}。`, 'warn')}
        ${C.list([C.row({ title: '我了解当前数据会被替换', trailing: C.sw(r.ack, 'data-nf="r-ack"', '我了解当前数据会被替换') })])}
        <div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button danger-solid" data-nf="r-go" ${r.ack ? '' : 'aria-disabled="true"'}>替换并恢复</button></div>`;
    }
    return `${T.hero({ ic: 'check', title: '恢复完成', sub: `${b.when} 的备份`, figure: '<i class="state-dot gain"></i><span>已恢复</span>', figureClass: 'is-status' })}
      ${C.note(`${r.safety ? '恢复前的数据已另存为「恢复前 · 今天 ' + NW.today.now + '」备份。' : ''}原型中不改动演示数据。`)}<div class="sheet-actions single"><button class="solid-button" data-action="close-sheet">完成</button></div>`;
  }
  const drawRestore = (phone) => host().updateSheet(phone, restoreBody(phone));
  function verifyRestore(phone) {
    const r = flows.get(phone.id), b = B.list.find((x) => x.id === r.id);
    if (!NDUI.fieldErr(phone, 'r-pass', val(phone, 'r-pass') === B.passphrase ? '' : '备份密码不对，或者备份文件被改动过。')) return;
    r.step = 'checks'; r.done = 0; drawRestore(phone);
    const tick = () => { r.done += 1; if (r.done < 4) { drawRestore(phone); setTimeout(tick, 320); } else { r.step = 'confirm'; drawRestore(phone); } };
    setTimeout(tick, 320); void b;
  }

  // ---------- Router ----------
  function click(phone, b) {
    const d = b.dataset, h = host(), r = flows.get(phone.id);
    switch (d.nf) {
      case 'protocol': { const f = syncForm(phone); NF.pickOption(phone, { title: '接口协议', value: f.protocol, options: PROTOCOLS.map((p) => ({ value: p.value, label: p.label, sub: p.sub })), onPick: (v) => { const was = proto(f.protocol); f.protocol = v; if (f.url === was.url) f.url = proto(v).url; if (f.model === was.model) f.model = proto(v).model; f.result = null; NSUI.refreshPages(phone); } }); break; }
      case 'm-test': testModel(phone); break;
      case 'm-save': saveModel(phone); break;
      case 'm-remove': h.sheet(phone, '移除模型账户？', `${C.notice('info', '对话与照片识别会暂停，已保存的记录与对话不受影响。', 'warn')}<div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button danger-solid" data-nf="m-remove-ok">移除</button></div>`); break;
      case 'm-remove-ok': {
        Object.assign(S().model, { configured: false }); S().attention = [...S().attention.filter((a) => a.id !== 'model'), { id: 'model', text: 'AI 模型未设置', detail: '对话、照片识别与回顾解读暂不可用；已有记录与账单导入不受影响' }];
        h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { NSUI.back(phone); setTimeout(() => { NSUI.refreshAll(phone); h.toast(phone, '已移除模型账户'); }, 280); }); break;
      }
      case 'b-now': { b.innerHTML = `${icon('history')}<span>正在备份…</span>`; setTimeout(() => { S().webdav.last = '刚刚'; NSUI.refreshAll(phone); h.toast(phone, '已备份 · 刚刚'); }, 700); break; }
      case 'b-export': h.sheet(phone, '导出备份文件', `${C.list([C.row({ title: '包含照片', sub: '文件会更大', trailing: C.sw(B.photos, 'data-nf="b-photos"', '包含照片') })])}${C.note('文件用备份密码加密。')}<div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button" data-nf="b-export-ok">导出</button></div>`); break;
      case 'b-photos': B.photos = !B.photos; b.setAttribute('aria-checked', String(B.photos)); break;
      case 'b-export-ok': h.closeSheet(phone.querySelector('.sheet-backdrop'), () => h.toast(phone, '已导出 navi-20261205.nwbak（原型中不写入文件）')); break;
      case 'b-auto': B.auto = !B.auto; NSUI.refreshPages(phone); h.toast(phone, B.auto ? '自动备份 · 已开启' : '自动备份 · 已关闭'); break;
      case 'b-edit': h.sheet(phone, '文件夹与账户', `${NDUI.field('w-url', 'WebDAV 文件夹', S().webdav.url, '')}${NDUI.field('w-user', '账号', S().webdav.user, '')}${NF.secureField('w-pass', '应用密码', 'app-password', '只保存在本机。')}<div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button" data-nf="b-edit-ok">保存</button></div>`); break;
      case 'b-edit-ok': {
        const ok = [NDUI.fieldErr(phone, 'w-url', /^https:\/\/\S+$/.test(val(phone, 'w-url')) ? '' : '请输入以 https:// 开头的文件夹地址。'), NDUI.fieldErr(phone, 'w-user', val(phone, 'w-user') ? '' : '请填写账号。'), NDUI.fieldErr(phone, 'w-pass', val(phone, 'w-pass') ? '' : '请填写应用密码。')].every(Boolean);
        if (!ok) break; Object.assign(S().webdav, { url: val(phone, 'w-url'), user: val(phone, 'w-user') });
        h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { NSUI.refreshAll(phone); h.toast(phone, '已保存'); }); break;
      }
      case 'b-pass': h.sheet(phone, '修改备份密码', `${NF.secureField('p-new', '新备份密码', '', '至少 8 位。')}${NF.secureField('p-again', '再输入一次', '')}${C.notice('info', '已有的备份仍然需要原来的密码打开。', 'warn')}<div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button" data-nf="b-pass-ok">保存</button></div>`); break;
      case 'b-pass-ok': {
        const a = val(phone, 'p-new'), c = val(phone, 'p-again');
        if (![NDUI.fieldErr(phone, 'p-new', a.length >= 8 ? '' : '至少 8 位。'), NDUI.fieldErr(phone, 'p-again', a === c ? '' : '两次输入不一致。')].every(Boolean)) break;
        B.passphrase = a; h.closeSheet(phone.querySelector('.sheet-backdrop'), () => h.toast(phone, '备份密码已更新 · 旧备份仍需原密码')); break;
      }
      case 'b-clear': h.sheet(phone, '清除 WebDAV 配置？', `${C.note('只清除这台手机上的文件夹、账号与密码；服务器上的备份不会删除。之后可以重新设置，或从文件恢复。')}<div class="sheet-actions"><button class="ghost-button quiet" data-action="close-sheet">取消</button><button class="solid-button danger-solid" data-nf="b-clear-ok">清除</button></div>`); break;
      case 'b-clear-ok': Object.assign(S().webdav, { url: '', user: '' }); h.closeSheet(phone.querySelector('.sheet-backdrop'), () => { NSUI.refreshAll(phone); h.toast(phone, '已清除 WebDAV 配置'); }); break;
      case 'r-start': {
        const bk = B.list.find((x) => x.id === d.id); flows.set(phone.id, { id: d.id, step: bk.corrupt ? 'corrupt' : 'intro', safety: true, ack: false, done: 0 });
        h.sheet(phone, bk.corrupt ? '无法读取这个备份' : '恢复备份', restoreBody(phone)); break;
      }
      case 'r-safety': r.safety = !r.safety; b.setAttribute('aria-checked', String(r.safety)); break;
      case 'r-verify': verifyRestore(phone); break;
      case 'r-ack': r.ack = !r.ack; drawRestore(phone); break;
      case 'r-go': if (!r.ack) break; r.step = 'done'; if (r.safety) B.list.unshift({ id: `safe-${Date.now()}`, when: `恢复前 · 今天 ${NW.today.now}`, size: '12.4 MB', ver: 'v0.30.1', photos: true, counts: current() }); drawRestore(phone); NSUI.refreshPages(phone); break;
      // Profile pickers on the You page (settings auto-save)
      case 'you-birth': NF.pickDate(phone, { title: '出生日期', value: S().profile.birthKey || '1991-04-12', max: NW.today.key, yearNav: true, onPick: (k) => {
        const [y, m, dd] = k.split('-').map(Number), age = 2026 - y - (m > 12 || (m === 12 && dd > 5) ? 1 : 0);
        S().profile.birthKey = k; S().profile.birth = `${y}年${m}月${dd}日 · ${age} 岁`; NSUI.refreshAll(phone); h.toast(phone, '已自动保存'); } }); break;
      case 'you-sex': NF.pickOption(phone, { title: '性别', value: S().profile.sex, options: [{ value: '男', label: '男' }, { value: '女', label: '女' }, { value: '不填写', label: '不填写', sub: '体成分估算将不可用' }], onPick: (v) => { S().profile.sex = v; NSUI.refreshAll(phone); h.toast(phone, '已自动保存'); } }); break;
      case 'you-alg': NF.pickOption(phone, { title: '体脂秤估算算法', value: S().profile.algorithm, note: '用于新的测量。请用同一算法比较趋势。', options: [{ value: '标准', label: '标准', sub: '适合大多数人' }, { value: '运动员', label: '运动员', sub: '每周规律高强度训练' }, { value: '实验', label: '实验', sub: '未经本秤校准，结果仅供参考' }], onPick: (v) => { S().profile.algorithm = v; NSUI.refreshAll(phone); h.toast(phone, '已自动保存'); } }); break;
      default: break;
    }
  }
  document.addEventListener('input', (e) => { if (e.target.dataset?.dtf === 'r-pass') NDUI.fieldErr(e.target.closest('.phone'), 'r-pass', ''); });
  return { click, openModel, openBackup, B };
})();
