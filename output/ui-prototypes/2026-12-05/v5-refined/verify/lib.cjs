// Shared setup for the V5 prototype checks.
// playwright-core resolves from $PLAYWRIGHT_CORE (a directory) or normal module resolution;
// Chromium runs from $CHROMIUM_PATH (default /usr/bin/chromium). The prototype directory is the
// parent of this folder unless a script receives another directory as its first argument.
'use strict';
const path = require('path');

function loadPlaywright() {
  const candidates = [process.env.PLAYWRIGHT_CORE, 'playwright-core'].filter(Boolean);
  for (const c of candidates) {
    try { return require(c); } catch { /* try the next candidate */ }
  }
  console.error('playwright-core was not found. Install it or set PLAYWRIGHT_CORE to its directory.');
  process.exit(2);
}

const pw = loadPlaywright();
const executablePath = process.env.CHROMIUM_PATH || '/usr/bin/chromium';

module.exports = {
  chromium: { launch: (options = {}) => pw.chromium.launch({ executablePath, ...options }) },
  protoDir: path.resolve(__dirname, '..'),
  // Absolute prototype directory from the first argument (relative paths allowed) or the default.
  dirArg: () => path.resolve(process.argv[2] || path.resolve(__dirname, '..')),
  // Forms that the UI no longer offers (AI cards replaced their entry points) are still exercised:
  // click a hidden button with the given data attributes through the app's own click router.
  openVia: (page, phoneSel, attrs) => page.evaluate(([sel, a]) => {
    const b = document.createElement('button'); b.hidden = true; Object.entries(a).forEach(([k, v]) => b.setAttribute(`data-${k}`, v));
    document.querySelector(sel).append(b); b.click(); b.remove();
  }, [phoneSel, attrs])
};
