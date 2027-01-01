import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { initialScripts, lazyViolations, staticImports } from './lazy-guard.mjs';

/** Каталог «сборки»: страницы, файлы assets и их содержимое. */
function dist(files, pages) {
  const dir = mkdtempSync(join(tmpdir(), 'lazy-'));
  mkdirSync(join(dir, 'assets'));
  for (const [name, code] of Object.entries(files)) writeFileSync(join(dir, 'assets', name), code);
  for (const [name, html] of Object.entries(pages)) writeFileSync(join(dir, name), html);
  return dir;
}

const html = (src) => `<script type="module" crossorigin src="/assets/${src}"></script>`;
const lazyFiles = { 'localEngine-DDD.js': 'export const engine=1', 'DeviceSource-EEE.js': 'export const form=1', 'festive-AAA.js': 'export const a=1', 'FestStrip-BBB.js': 'export const b=1', 'SheetContent-CCC.js': 'export default function SheetContent(){}' };

test('начальные скрипты берутся из script и modulepreload', () => {
  assert.deepEqual(initialScripts('<script type="module" src="/assets/a.js"></script><link rel="modulepreload" href="/assets/b.js">'), ['/assets/a.js', '/assets/b.js']);
});

test('статические импорты находятся, динамические нет', () => {
  assert.deepEqual(staticImports('import{a}from"./x.js";import"./y.js";const z=()=>import("./festive-AAA.js")'), ['./x.js', './y.js']);
});

test('ленивые куски лежат отдельно и грузятся по требованию: нарушений нет', () => {
  const d = dist({ ...lazyFiles, 'main-1.js': 'import{a}from"./vendor.js";const f=()=>import("./festive-AAA.js");const s=()=>import("./FestStrip-BBB.js")', 'vendor.js': 'export const a=1' }, { 'index.html': html('main-1.js') });
  assert.deepEqual(lazyViolations(d), []);
});

test('кусок подключён статически из основного бандла: нарушение', () => {
  const d = dist({ ...lazyFiles, 'main-1.js': 'import{a}from"./festive-AAA.js";const s=()=>import("./FestStrip-BBB.js")' }, { 'index.html': html('main-1.js') });
  assert.match(lazyViolations(d).join('\n'), /index\.html: ленивый кусок festive-AAA\.js грузится сразу/);
});

test('кусок подключён через общий файл: нарушение находится по цепочке', () => {
  const d = dist({ ...lazyFiles, 'main-1.js': 'import"./shared.js";', 'shared.js': 'import{b}from"./FestStrip-BBB.js";export const q=b' }, { 'index.html': html('main-1.js') });
  assert.match(lazyViolations(d).join('\n'), /FestStrip-BBB\.js грузится сразу/);
});

test('кусок слился с бандлом (нет отдельного файла): нарушение', () => {
  const d = dist({ 'main-1.js': 'export const x=1' }, { 'index.html': html('main-1.js') });
  assert.match(lazyViolations(d).join('\n'), /нет ленивого куска/);
});

test('модуль содержимого шторки не должен предзагружаться на старте', () => {
  const d = dist(lazyFiles, { 'index.html': '<link rel="modulepreload" href="/assets/SheetContent-CCC.js">' });
  assert.match(lazyViolations(d).join('\n'), /SheetContent-CCC\.js грузится сразу/);
});
