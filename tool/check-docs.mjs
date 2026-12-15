#!/usr/bin/env node

import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import {pathToFileURL} from 'node:url';

// Code-adjacent guides are maintained here. Upstream READMEs are not.
export const entryPoints = [
  'README.md',
  'README.en.md',
  'AGENTS.md',
  'CLAUDE.md',
  'llms.txt',
  'docs/index.md',
  'apps/nsh-client/README.md',
  'apps/nsh-client/PRODUCT.md',
  'apps/nsh-client/DESIGN.md',
  'apps/nsh-client/android/README.md',
  'apps/nsh-client/tests/fixtures/extensions/README.md',
  'crates/navi-assistant/README.md',
  'crates/navi-extensions/examples/README.md',
  'crates/navi-ocr/README.md',
  'extensions/README.md',
  'extensions/statement-importers/tests/fixtures/README.md',
  'tool/asset_catalog/README.md',
  'third_party/README.md',
];

const index = 'docs/index.md';
const external = /^(?:[a-z][\w+.-]*:|\/\/)/i;

function navigation(root, names) {
  const pages = new Map();
  const queue = new Set([index]);
  for (const name of queue) {
    const file = path.join(root, name);
    if (!fs.existsSync(file)) continue;
    const source = fs.readFileSync(file, 'utf8');
    pages.set(name, source);
    for (const link of targets(prose(source))) {
      if (external.test(link)) continue;
      const target = path.posix.join(path.posix.dirname(name), link.split('#')[0]);
      if (names.has(target) && target.startsWith('docs/') && target.endsWith('/index.md')) {
        queue.add(target);
      }
    }
  }
  return pages;
}

function renderLlms(pages) {
  return Array.from(pages, ([name, source]) => {
    const page = name === index
      ? source.replace(/^# .+$/m, '# NaviWealth')
      : source.replace(/^#/gm, '##');
    return page.trim().replace(/\]\(([^)\s]+)\)/g, (link, target) => {
      if (external.test(target)) return link;
      const fromRoot = target.startsWith('#') ? name + target : path.posix.join(path.posix.dirname(name), target);
      return `](${fromRoot})`;
    });
  }).join('\n\n') + '\n';
}

// Keep this gate usable with Node alone on a fresh checkout. The documentation
// uses ATX headings, inline links, and HTML for the README image layout.
function prose(source) {
  let fence;
  return source.split(/\r?\n/).filter((line) => {
    if (fence) {
      if (fence.test(line)) fence = undefined;
      return false;
    }
    const marker = line.match(/^ {0,3}(`{3,}|~{3,})/)?.[1];
    if (!marker) return true;
    fence = new RegExp(`^ {0,3}${marker[0]}{${marker.length},}\\s*$`);
    return false;
  }).join('\n').replace(/<!--[\s\S]*?-->/g, '');
}

function headings(source) {
  const ids = new Set();
  for (const [, title] of source.matchAll(/^ {0,3}#{1,6}[ \t]+(.+)$/gm)) {
    const base = title.replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
      .replace(/<[^>]+>/g, '').trim().toLowerCase()
      .replace(/[^\p{L}\p{M}\p{N}_ -]/gu, '').replaceAll(' ', '-');
    let id = base;
    for (let i = 1; ids.has(id); i++) id = `${base}-${i}`;
    ids.add(id);
  }
  return ids;
}

function* targets(source) {
  const text = source.replace(/`+[^`\n]+`+/g, 'code');
  for (const match of text.matchAll(/!?\[[^\]\n]*\]\((?:<([^>]+)>|([^\s)]+))(?:\s+"[^"]*")?\)/g)) {
    yield match[1] ?? match[2];
  }
  for (const [, target] of text.matchAll(/<(?:img|a)\s[^>]*?\b(?:src|href)=["']([^"']+)["']/gi)) {
    yield target;
  }
}

function checkPackages(root, source, failures) {
  // Table keys and Store metadata use source directories, not manifest IDs
  // (for instance, ccb-import is published as ccb).
  const directory = path.join(root, 'extensions');
  const metadata = path.join(directory, 'store-metadata.json');
  if (!fs.existsSync(metadata)) {
    failures.push('extensions/README.md: missing extensions/store-metadata.json');
    return;
  }
  const packages = fs.globSync('*/manifest.json', {cwd: directory}).map((file) => path.dirname(file));
  const store = Object.keys(JSON.parse(fs.readFileSync(metadata, 'utf8')));
  const bundled = packages.filter((name) => !store.includes(name));
  for (const [title, expected] of [['Bundled with the APK', bundled], ['Optional Store packages', store]]) {
    const section = source.split(`### ${title}\n`)[1]?.split('\n#')[0] ?? '';
    const ids = Array.from(section.matchAll(/^\| `([^`]+)` \|/gm), (m) => m[1]);
    if (ids.sort().join() !== expected.sort().join()) {
      failures.push(`extensions/README.md: ${title} must list ${expected.join(', ')}`);
    }
  }
}

export function checkDocs(repoRoot, {write = false} = {}) {
  const root = path.resolve(repoRoot);
  const names = new Set(entryPoints);
  for (const file of fs.globSync('docs/**/*.md', {cwd: root})) {
    names.add(file.replaceAll(path.sep, '/'));
  }

  const failures = [];
  const absolute = (file) => path.join(root, file);
  const sources = new Map();
  const anchors = new Map();
  const indexed = new Set([index, 'llms.txt', 'CLAUDE.md']);
  const seen = new Set();
  const llms = absolute('llms.txt');

  const pages = navigation(root, names);
  if (pages.has(index)) {
    const generated = renderLlms(pages);
    if (write) {
      fs.writeFileSync(llms, generated);
    } else if (fs.existsSync(llms) && fs.readFileSync(llms, 'utf8') !== generated) {
      failures.push('llms.txt: stale index; run node tool/check-docs.mjs --write');
    }
  }

  for (const name of names) {
    if (!fs.existsSync(absolute(name))) {
      failures.push(`missing documentation entry point ${name}`);
      continue;
    }
    const file = fs.realpathSync(absolute(name));
    if (seen.has(file)) continue;
    seen.add(file);
    sources.set(name, prose(fs.readFileSync(file, 'utf8')));
  }

  for (const [name, source] of sources) {
    for (const link of targets(source)) {
      if (external.test(link)) continue;
      let target, fragment;
      try {
        [target, fragment] = link.split('#', 2).map(decodeURIComponent);
      } catch {
        failures.push(`${name}: invalid link ${link}`);
        continue;
      }
      const file = target ? path.posix.join(path.posix.dirname(name), target) : name;
      if (pages.has(name)) indexed.add(file);
      if (file.startsWith('../') || !fs.existsSync(absolute(file))) {
        failures.push(`${name}: missing link target ${target}`);
      } else if (fragment && file.endsWith('.md')) {
        if (!anchors.has(file)) {
          anchors.set(file, headings(sources.get(file) ?? prose(fs.readFileSync(absolute(file), 'utf8'))));
        }
        if (!anchors.get(file).has(fragment)) failures.push(`${name}: missing anchor ${link}`);
      }
    }
  }

  for (const [name, source] of sources) {
    if (!indexed.has(name)) failures.push(`${index}: missing entry for ${name}`);
    for (const [, target] of source.matchAll(/`((?:apps\/nsh-client|crates|extensions|docs|tool|\.github\/workflows|third_party)\/[^`]+)`/g)) {
      if (/[<*>\s]/.test(target)) continue;
      if (!fs.existsSync(absolute(target))) failures.push(`${name}: missing code authority ${target}`);
    }
  }
  if (sources.has('extensions/README.md')) {
    checkPackages(root, sources.get('extensions/README.md'), failures);
  }
  return {files: sources.size, failures};
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  const {files, failures} = checkDocs(path.resolve(import.meta.dirname, '..'), {
    write: process.argv.includes('--write'),
  });
  if (failures.length > 0) {
    console.error(failures.map((failure) => `✖ ${failure}`).join('\n'));
    process.exitCode = 1;
  } else {
    console.log(`✓ documentation checks passed (${files} documentation files)`);
  }
}
