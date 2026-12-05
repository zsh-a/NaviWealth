// Android font scale emulation (prototype): sets --fs-k on every phone so text grows like sp while
// spacing, icons and touch targets stay in dp. Linear scaling is the conservative case; Android 14+
// scales large display text less (non-linear), so real devices are at or below what this shows.
const NFS = (() => {
  'use strict';
  const SCALES = ['1', '1.15', '1.3'];
  let k = '1';
  try { const q = new URLSearchParams(location.search).get('fontscale'); if (SCALES.includes(q)) k = q; } catch { /* default */ }
  function set(v) {
    k = SCALES.includes(String(v)) ? String(v) : '1';
    document.documentElement.style.setProperty('--phone-fs-k', k);  // phones read it in CSS, whenever they render
    document.documentElement.dataset.fontscale = k;  // layout breakpoints for large text
    document.querySelectorAll('[data-font-scale]').forEach((b) => { const on = b.dataset.fontScale === k; b.classList.toggle('selected', on); b.setAttribute('aria-pressed', String(on)); });
    try { const url = new URL(location.href); if (k === '1') url.searchParams.delete('fontscale'); else url.searchParams.set('fontscale', k); history.replaceState(null, '', url); } catch { /* file URLs in some hosts */ }
  }
  set(k);
  return { set, get: () => k };
})();
