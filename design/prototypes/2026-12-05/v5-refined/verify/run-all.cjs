#!/usr/bin/env node
// Runs every V5 prototype check in both themes and exits non-zero on any failure.
//   node verify/run-all.cjs [dark|light] [--no-contrast]
// Flow scripts print JSON ({ errors, failed, passed, metrics }); contrast prints "checked N below 4.5: M".
// Screenshots and verification-*.json are rewritten in the prototype directory.
'use strict';
const { spawnSync } = require('child_process');
const path = require('path');

const here = __dirname, proto = path.resolve(here, '..');
const args = process.argv.slice(2);
const themes = args.filter((a) => a === 'dark' || a === 'light');
const runThemes = themes.length ? themes : ['dark', 'light'];
const withContrast = !args.includes('--no-contrast');
const FLOWS = ['verify-v5', 'verify-ext', 'verify-settings', 'verify-detail', 'verify-unify', 'verify-chat', 'verify-forms', 'verify-import', 'verify-states', 'verify-alloc', 'verify-polish', 'verify-ai', 'verify-platform', 'verify-fontscale'];
const CONTRAST = ['', 'PAGES', 'DETAIL', 'DOCK', 'CHAT', 'BUTTONS', 'FORMS', 'IMPORT', 'STATES', 'STATESOFF', 'STATESERR', 'ALLOC', 'AI', 'PLATFORM'];

let failures = 0;
const run = (script, theme, env = {}) => spawnSync(process.execPath, [path.join(here, `${script}.cjs`), proto, theme],
  { encoding: 'utf8', env: { ...process.env, ...env }, timeout: 300000, maxBuffer: 1 << 24 });

for (const theme of runThemes) {
  console.log(`== ${theme}`);
  for (const script of FLOWS) {
    const r = run(script, theme);
    let line;
    try {
      const out = JSON.parse(r.stdout);
      const failed = Array.isArray(out.failed) ? out.failed.map((f) => (typeof f === 'string' ? f : f.name)) : [];
      const small = out.metrics?.small || Object.values(out.metrics || {}).flatMap((m) => m.small || []);
      const bad = out.errors.length + failed.length + (Array.isArray(small) ? small.length : 0);
      failures += bad;
      line = `${bad ? 'FAIL' : 'ok  '} ${script}${out.passed !== undefined ? ` · ${out.passed} passed` : ''}${bad ? ` · ${JSON.stringify({ errors: out.errors, failed, small })}` : ''}`;
    } catch {
      failures += 1;
      line = `FAIL ${script} · ${(r.stderr || r.stdout || 'no output').trim().split('\n').slice(-3).join(' | ')}`;
    }
    console.log(line);
  }
  if (!withContrast) continue;
  for (const mode of CONTRAST) {
    const r = run('contrast', theme, mode ? { [mode]: '1' } : {});
    const m = /checked (\d+) below 4\.5: (\d+)/.exec(r.stdout || '');
    const below = m ? +m[2] : 1;
    failures += below;
    console.log(`${below ? 'FAIL' : 'ok  '} contrast ${mode || 'PAGE'} · ${m ? `${m[1]} checked, ${m[2]} below 4.5` : (r.stderr || 'no output').trim().split('\n').slice(-2).join(' | ')}`);
    if (below && m) console.log(r.stdout.split('\n').slice(1).join('\n'));
  }
}
console.log(failures ? `\n${failures} problem(s)` : '\nall checks passed');
process.exit(failures ? 1 : 0);
