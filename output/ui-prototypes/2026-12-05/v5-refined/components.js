// Shared UI components (prototype). Every list row, key-value row, section title and note on
// secondary surfaces renders through these helpers, so variants cannot drift apart again.
//   row     — glyph disc, title, subtitle, trailing value (optional state dot), chevron or trailing control
//   kv      — key on the left, value on the right; a button with chevron when it leads somewhere
//   list    — a glass group holding rows or key-values
//   section — a section title, with an optional aside on the right
//   note    — muted helper text;  notice — helper text with a leading glyph (optionally warn)
//   tags    — small labels (mount points, data an extension never accesses)
const C = (() => {
  'use strict';
  const disc = (ic) => `<span class="row-icon">${icon(ic)}</span>`;
  function row({ ic, title, sub, value, valueClass = '', tone, attrs = '', chevron = true, trailing = '', cls = '' }) {
    const tag = attrs && !trailing ? 'button' : 'div';
    return `<${tag} class="set-row ${tag === 'div' ? 'static' : ''} ${cls}" ${tag === 'button' ? attrs : ''}>${ic ? disc(ic) : ''}`
      + `<span class="row-main"><span class="row-title">${title}</span>${sub ? `<span class="row-sub">${sub}</span>` : ''}</span>`
      + `${value !== undefined ? `<span class="set-value ${valueClass}">${tone ? `<i class="state-dot ${tone}"></i>` : ''}${value}</span>` : ''}`
      + `${trailing}${tag === 'button' && chevron ? icon('chevron', 'chevron') : ''}</${tag}>`;
  }
  const kv = (k, v, attrs) => attrs
    ? `<button class="detail-row dt-fact" ${attrs}><span>${k}</span><span>${v}${icon('chevron', 'chevron')}</span></button>`
    : `<div class="detail-row dt-fact"><span>${k}</span><span>${v}</span></div>`;
  const list = (items, cls = '') => `<div class="detail-group set-group ${cls}">${items.filter(Boolean).join('')}</div>`;
  const kvList = (pairs) => list(pairs.filter(Boolean).map(([k, v, attrs]) => kv(k, v, attrs)));
  const section = (title, aside = '') => `<div class="dt-section"><h4 class="set-group-title">${title}</h4>${aside}</div>`;
  const note = (text, tone = '') => `<p class="set-note ${tone}">${text}</p>`;
  const notice = (ic, text, tone = '') => `<p class="sheet-note ${tone}">${icon(ic)}<span>${text}</span></p>`;
  const tags = (items, cls = '') => `<div class="ext-tags">${items.map((t) => `<span class="ext-tag ${cls}">${t}</span>`).join('')}</div>`;
  const sw = (on, attrs, label) => `<button class="switch" role="switch" aria-checked="${on}" aria-label="${label}" ${attrs}><i></i></button>`;
  // Keeps each 'value unit' chunk of a ' / ' list unbroken so large text wraps between chunks only.
  const chunks = (s) => String(s ?? '').split(' / ').map((x) => `<i class="nb">${x}</i>`).join(' / ');
  return { disc, row, kv, list, kvList, section, note, notice, tags, sw, chunks };
})();
