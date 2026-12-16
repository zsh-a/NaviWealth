import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';

import {checkDocs, entryPoints} from '../check-docs.mjs';

const drift = 'llms.txt: stale index; run node tool/check-docs.mjs --write';

function repository(t) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'navi-docs-'));
  t.after(() => fs.rmSync(root, {recursive: true, force: true}));
  const write = (name, content) => {
    const file = path.join(root, name);
    fs.mkdirSync(path.dirname(file), {recursive: true});
    fs.writeFileSync(file, content);
  };
  for (const name of entryPoints) write(name, '# Documentation\n');
  const index = ['# Documentation', ...entryPoints
    .filter((name) => !['docs/index.md', 'llms.txt', 'CLAUDE.md'].includes(name))
    .map((name) => `- [${name}](../${name})`)].join('\n') + '\n';
  write('docs/index.md', index);
  write('extensions/store-metadata.json', '{}');
  const check = (options) => checkDocs(root, options).failures;
  assert.deepEqual(check({write: true}), []);
  return {root, write, check, index};
}

test('checks first-party indexes and Android docs while excluding upstream docs', (t) => {
  const {write, check} = repository(t);
  write('third_party/upstream/README.md', '[Upstream guide](missing.md)\n');
  assert.deepEqual(check(), []);

  write('llms.txt', '[Architecture](docs/missing.md)\n');
  write('apps/nsh-client/android/README.md', '[Host](missing.md)\n');
  assert.deepEqual(check(), [
    drift,
    'llms.txt: missing link target docs/missing.md',
    'apps/nsh-client/android/README.md: missing link target missing.md',
  ]);

  write('llms.txt', '`crates/missing/src/lib.rs`\n');
  write('apps/nsh-client/android/README.md', '# Host\n');
  assert.deepEqual(check(), [
    drift,
    'llms.txt: missing code authority crates/missing/src/lib.rs',
  ]);

  write('llms.txt', '# Documentation\n');
  write('third_party/README.md', '[SDK](missing/README.md)\n');
  write('extensions/README.md', '`extensions/missing/src/page.tsx`\n');
  assert.deepEqual(check(), [
    drift,
    'third_party/README.md: missing link target missing/README.md',
    'extensions/README.md: missing code authority extensions/missing/src/page.tsx',
  ]);
});

test('tracks duplicate and Unicode headings but ignores sample links and headings in fences', (t) => {
  const {write, check} = repository(t);
  write('README.md', [
    '## Storage & `AI`', '## Storage & AI', '## 第一次使用',
    '[local](#storage--ai-1) [encoded](#' + encodeURIComponent('第一次使用') + ')',
    '```md', '## Example', '[ignored](missing.md)', '```',
    '`[sample](example.md)`', '[broken](#example)',
  ].join('\n'));
  write('apps/nsh-client/README.md', '[ok](../../README.md#storage--ai) [bad](../../README.md#gaps)');
  assert.deepEqual(check(), [
    'README.md: missing anchor #example',
    'apps/nsh-client/README.md: missing anchor ../../README.md#gaps',
  ]);
});

test('checks Markdown and HTML images, including relative paths with encoded spaces', (t) => {
  const {write, check} = repository(t);
  write('docs/image A.png', 'fixture');
  write('README.md', [
    '<img alt="demo" src="docs/image%20A.png">',
    '<img src="https://example.com/remote.png">',
    '<img width="30%" src="gone.png">',
    '![screenshot](missing.png "example")',
    '<a href="other.md">Other</a>',
  ].join('\n'));
  assert.deepEqual(check(), [
    'README.md: missing link target missing.png',
    'README.md: missing link target gone.png',
    'README.md: missing link target other.md',
  ]);
});

test('requires index coverage and only refreshes root-relative llms.txt on request', (t) => {
  const {root, write, check, index} = repository(t);
  const read = () => fs.readFileSync(path.join(root, 'llms.txt'), 'utf8');
  write('docs/guides/first.md', '# Intro');
  assert.deepEqual(check(), ['docs/index.md: missing entry for docs/guides/first.md']);
  write('docs/index.md', index + '- [Guide](guides/first.md#intro)\n');
  assert.deepEqual(check(), [drift]);
  assert.doesNotMatch(read(), /first\.md/);
  assert.deepEqual(check({write: true}), []);
  assert.match(read(), /\[Guide\]\(docs\/guides\/first\.md#intro\)/);
  assert.match(read(), /\[README\.md\]\(README\.md\)/);
  assert.deepEqual(check(), []);
});

test('follows reachable section indexes once and rebases links from each directory', (t) => {
  const {root, write, check, index} = repository(t);
  write('docs/guide/index.md', '# Guide\n[Home](../index.md) · [Setup](setup.md#start)\n');
  write('docs/guide/setup.md', '# Start\n');
  assert.deepEqual(check().sort(), [
    'docs/index.md: missing entry for docs/guide/index.md',
    'docs/index.md: missing entry for docs/guide/setup.md',
  ]);
  write('docs/index.md', index + '[Guide](guide/index.md#guide)\n');
  assert.deepEqual(check({write: true}), []);
  const generated = fs.readFileSync(path.join(root, 'llms.txt'), 'utf8');
  assert.equal(generated.match(/^## Guide$/gm)?.length, 1);
  assert.match(generated, /\[Setup\]\(docs\/guide\/setup.md#start\)/);
  write('docs/guide/index.md', '# Guide\n[Install](setup.md#start)\n');
  assert.deepEqual(check(), [drift]);
});

test('inventory follows source directories and distribution, not Store IDs or counts', (t) => {
  const {write, check} = repository(t);
  write('extensions/sample-bank/manifest.json', '{"id":"sample"}');
  write('extensions/today/manifest.json', '{"id":"today"}');
  write('extensions/store-metadata.json', '{"sample-bank":{}}');
  const inventory = '### Bundled with the APK\n| `today` | Home |\n' +
    '### Optional Store packages\n| `sample-bank` | Bank |\n';
  write('extensions/README.md', inventory);
  assert.deepEqual(check(), []);
  write('extensions/README.md', inventory.replace('sample-bank', 'sample'));
  assert.deepEqual(check(), ['extensions/README.md: Optional Store packages must list sample-bank']);
});
