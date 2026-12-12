// State catalog (prototype): first use (empty), offline, loading and error, applied to all four tabs
// and the conversation through a presentation-only switch. Pages ask NST for their banner, empty view
// or skeleton; business data is untouched, so returning to Normal restores the demo.
//   empty    — every tab offers its next step; Review says how many more days it needs
//   offline  — records still save locally; quotes, Garmin and AI pause; sends fail and keep the draft
//   loading  — Garmin vitals and quotes show skeletons/progress while the rest stays usable
//   error    — Garmin sync and quote refresh failures keep the last data with retry; model errors show codes
const NST = (() => {
  'use strict';
  const SCENARIOS = [['normal', '正常'], ['empty', '首次使用'], ['offline', '离线'], ['loading', '加载中'], ['error', '出错']];
  let scenario = 'normal', quotesRetried = false;
  try { const q = new URLSearchParams(location.search).get('state'); if (SCENARIOS.some(([v]) => v === q)) scenario = q; } catch { /* default */ }
  const is = (s) => scenario === s;

  // ---------- Building blocks ----------
  const banner = (tone, ic, title, text, action = '') => `<div class="state-banner ${tone}" role="status">${icon(ic)}<div><b>${title}</b><span>${text}</span></div>${action}</div>`;
  const empty = ({ ic, title, text, actions = [], extra = '' }) => `<section class="empty-state">${C.disc(ic)}<h3>${title}</h3><p>${text}</p>${extra}${actions.length ? `<div class="empty-actions">${actions.map((a, i) => `<button class="${i === 0 ? 'solid-button' : 'ghost-button'}" ${a.attrs}>${a.label}</button>`).join('')}</div>` : ''}</section>`;
  const skeleton = (lines) => `<div class="skeleton" aria-busy="true" aria-label="正在加载">${lines.map((w) => `<i style="width:${w}"></i>`).join('')}</div>`;

  // ---------- Banners per page ----------
  function bannerFor(page) {
    if (is('offline')) return banner('', 'globe', '离线', page === 'assets' ? '行情暂停更新，价格为最后一次获取；记录与核对照常保存在本机。' : '记录照常保存在本机；Garmin、行情与 AI 在联网后继续。');
    if (is('error') && page === 'today') return banner('warn', 'info', 'Garmin 同步失败', '显示的是 12月3日 的数据；密钥可能已过期。', '<button class="text-button" data-set="fix" data-id="garmin">处理</button>');
    if (is('error') && page === 'assets' && !quotesRetried) return banner('warn', 'info', '行情更新失败', '沪深300 ETF 与 纳指100 ETF 价格为 12月4日 收盘；已保留上次数据。', '<button class="text-button" data-st="retry-quotes">重试</button>');
    if (is('loading') && page === 'assets') return `<div class="state-progress" role="status"><i></i><span>正在更新行情…</span></div>`;
    return '';
  }

  // ---------- Empty views (first use) ----------
  const emptyToday = (header, dateLine) => `${header}${dateLine}<div class="state-pad">${empty({ ic: 'records', title: '今天还没有记录', text: '说一句话或拍一张照片，AI 会整理成草稿卡片，你确认后才保存。',
    actions: [{ label: '开始记录', attrs: 'data-action="chat"' }] })}
    ${C.list([C.row({ ic: 'watch', title: '连接 Garmin', sub: '显示睡眠、身体电量与活动消耗', attrs: 'data-action="settings"' }), C.row({ ic: 'energy', title: '设定每日热量目标', sub: '可选 · 也可以以后在这里修改', attrs: 'data-set="goal"' })])}</div>`;
  const emptyRecords = (header) => `${header}<div class="state-pad">${empty({ ic: 'records', title: '还没有记录', text: '饮食、支出、体重和事件会按时间出现在这里。账单可以一次导入。',
    actions: [{ label: '开始记录', attrs: 'data-action="chat"' }, { label: '导入账单', attrs: 'data-imp="start"' }] })}</div>`;
  const emptyAssets = (header) => `${header}<div class="state-pad">${empty({ ic: 'bank', title: '添加第一个账户', text: '净资产由账户与持仓推导，不需要手动填写。从银行卡、钱包或现金开始。',
    actions: [{ label: '告诉 AI 添加账户', attrs: 'data-action="chat" data-prefill="加一个"' }, { label: '导入账单', attrs: 'data-imp="start"' }] })}</div>`;
  const emptyReview = (header) => `${header}<div class="state-pad">${empty({ ic: 'review', title: '记满一周后显示回顾', text: '回顾会比较本周与上周的支出、摄入、体重和净资产变化。',
    extra: `<div class="empty-progress" role="meter" aria-label="已记录天数" aria-valuenow="1" aria-valuemin="0" aria-valuemax="7"><span style="width:${100 / 7}%"></span></div><p class="empty-progress-label">已记录 1 / 7 天</p>` })}</div>`;

  // ---------- Loading pieces ----------
  const vitalsSkeleton = () => `<div class="body-grid state-loading">${['体重', '昨夜睡眠', '身体电量', '活动消耗'].map((k) => `<div><div class="eyeline">${k}</div>${skeleton(['64px'])}</div>`).join('')}</div><p class="garmin-note">${icon('watch')}正在同步 Garmin…</p>`;

  // ---------- Conversation failures ----------
  function chatFailure() {
    if (is('offline')) return { title: '没有网络连接', text: '消息没有发送，内容保留在这里。联网后点重试。', code: 'NET-OFFLINE', actions: [['retry', '重试']] };
    if (is('error')) return { title: '模型服务返回错误', text: '服务拒绝了当前密钥（认证失败）。没有写入任何记录。', code: 'AUTH-401', actions: [['retry', '重试'], ['model', '打开模型设置']] };
    return null;
  }

  function set(s) { scenario = s; document.querySelectorAll('[data-scenario]').forEach((b) => { const on = b.dataset.scenario === s; b.classList.toggle('selected', on); b.setAttribute('aria-pressed', String(on)); }); }
  set(scenario);  // reflect ?state= in the presentation switch
  // Retry: a short progress state, then the banner clears (the demo's retry succeeds).
  function retryQuotes(phone) { const h = window.__nv, b = phone.querySelector('.state-banner'); if (b) b.outerHTML = '<div class="state-progress" role="status"><i></i><span>正在更新行情…</span></div>'; setTimeout(() => { quotesRetried = true; h.refresh(); h.toast(phone, '已更新 2 个价格 · 12月5日收盘'); }, 900); }
  return { retryQuotes, SCENARIOS, is, set, get: () => scenario, bannerFor, emptyToday, emptyRecords, emptyAssets, emptyReview, vitalsSkeleton, chatFailure };
})();
