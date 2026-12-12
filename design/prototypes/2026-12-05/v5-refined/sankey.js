// Sankey renderer (prototype) shared by the asset breakdown and the monthly cash flow.
// Ribbons and nodes are one SVG stretched to the column width (fills only, so no stroke distortion);
// labels are HTML buttons positioned over it, so they scale with the system font and stay readable
// to screen readers. Node heights are proportional to exact minor amounts with a 3px floor; label
// slots keep 44px targets and grow with the font scale.
const NSK = (() => {
  'use strict';
  const VW = 1000, NODE_W = 18, GAP = 6;

  // spec: { cols: [{ x, side: 'left'|'right'|'top', nodes: [{ key, label, sub, value, tone, attrs }] }],
  //         links: [{ s: [col, i], t: [col, i], v, tone }], focus, valueHeight, aria }
  function render(spec) {
    const k = typeof NFS !== 'undefined' ? Number(NFS.get()) : 1;
    const labelMin = Math.max(44, Math.round(40 * k)), topPad = spec.cols.some((c) => c.side === 'top') ? Math.round(30 * k) : 0;
    const colTotal = (c) => c.nodes.reduce((s, n) => s + n.value, 0), total = Math.max(...spec.cols.map(colTotal)) || 1;
    const Hv = spec.valueHeight || 260;
    // Heights and slots per column, each column centred in the common height.
    spec.cols.forEach((c) => c.nodes.forEach((n) => { n.h = Math.max(3, (n.value / total) * Hv); n.slot = c.side === 'top' ? n.h : Math.max(n.h, labelMin); }));
    const span = (c) => c.nodes.reduce((s, n) => s + n.slot, 0) + GAP * (c.nodes.length - 1);
    const H = Math.ceil(Math.max(...spec.cols.map(span))) + topPad;
    spec.cols.forEach((c) => { let y = topPad + (H - topPad - span(c)) / 2; c.nodes.forEach((n) => { n.y = y + (n.slot - n.h) / 2; n.out = n.y; n.in = n.y; y += n.slot + GAP; }); });

    // Focus: a node is "on" when it is the focus or linked to it; everything else dims.
    const node = ([c, i]) => spec.cols[c].nodes[i];
    const linkOn = (l) => spec.focus && (node(l.s).key === spec.focus || node(l.t).key === spec.focus);
    const on = new Set(); spec.links.forEach((l) => { if (linkOn(l)) { on.add(node(l.s).key); on.add(node(l.t).key); } });
    const state = (key) => (!spec.focus ? '' : on.has(key) || key === spec.focus ? ' on' : ' dim');

    // Ribbons: source cursors advance in target order and target cursors in source order (fewer crossings).
    const links = spec.links.slice().sort((a, b) => node(a.t).y - node(b.t).y);
    const paths = links.map((l) => {
      const s = node(l.s), t = node(l.t), bs = s.h * (l.v / s.value), bt = t.h * (l.v / t.value);
      const x0 = spec.cols[l.s[0]].x * VW + NODE_W, x1 = spec.cols[l.t[0]].x * VW, cx = (x0 + x1) / 2, y0 = s.out, y1 = t.in;
      s.out += bs; t.in += bt;
      const d = `M${x0} ${y0}C${cx} ${y0} ${cx} ${y1} ${x1} ${y1}L${x1} ${y1 + bt}C${cx} ${y1 + bt} ${cx} ${y0 + bs} ${x0} ${y0 + bs}Z`;
      return `<path class="sk-link tone-${l.tone}${spec.focus ? (linkOn(l) ? ' on' : ' dim') : ''}" d="${d}"/>`;
    });
    const rects = spec.cols.flatMap((c) => c.nodes.map((n) => `<rect class="sk-node tone-${n.tone}${state(n.key)}" x="${c.x * VW}" y="${n.y}" width="${NODE_W}" height="${n.h}" rx="6" ry="3"/>`));

    const labels = spec.cols.flatMap((c) => c.nodes.map((n) => {
      const cy = n.y + n.h / 2, x = c.x * 100, xr = (c.x * VW + NODE_W) / 10;
      const pos = c.side === 'left' ? `top:${cy}px;left:0;right:calc(${100 - x}% + 8px)` : c.side === 'right' ? `top:${cy}px;left:calc(${xr}% + 8px);right:0` : `top:${n.y - 6}px;left:${(x + xr) / 2}%`;
      const tag = n.attrs ? 'button' : 'span';  // nodes without an action are plain labels, not targets
      return `<${tag} class="sk-label ${c.side}${state(n.key)}" style="${pos}" ${n.attrs || ''}><span class="sk-name">${n.label}</span>${n.sub ? `<span class="sk-sub number">${n.sub}</span>` : ''}</${tag}>`;
    }));
    return `<div class="sankey${spec.focus ? ' focused' : ''}" style="height:${H}px" role="group" aria-label="${spec.aria || ''}">
      <svg viewBox="0 0 ${VW} ${H}" preserveAspectRatio="none" aria-hidden="true" focusable="false">${paths.join('')}${rects.join('')}</svg>${labels.join('')}</div>`;
  }
  return { render };
})();
