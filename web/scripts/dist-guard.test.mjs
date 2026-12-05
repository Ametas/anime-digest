import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { findDistTraces } from './dist-guard.mjs';

/** Каталог «сборки» с заданными файлами. */
function dist(files) {
  const dir = mkdtempSync(join(tmpdir(), 'dist-guard-'));
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(join(dir, name, '..'), { recursive: true });
    writeFileSync(join(dir, name), text);
  }
  return dir;
}

const CLEAN_HTML = '<!doctype html><html><head><link rel="stylesheet" href="/assets/a.css"></head><body><div id="root"></div><script type="module" src="/assets/a.js"></script></body></html>';

test('чистая сборка проходит', () => {
  const dir = dist({ 'index.html': CLEAN_HTML, 'assets/a.js': 'const a = x.evaluate(1); console.log(a);', 'assets/a.css': 'a{background:url(/assets/i.png)}' });
  assert.deepEqual(findDistTraces(dir), []);
});

test('HTML: встроенный скрипт, обработчик, javascript:, фрейм, чужие ресурсы и refresh находятся', () => {
  const bad = {
    'a.html': '<script>alert(1)</script>',
    'b.html': '<img src="/x.png" onerror="alert(1)">',
    'c.html': '<a href="javascript:alert(1)">x</a>',
    'd.html': '<iframe src="/x"></iframe>',
    'e.html': '<script src="https://cdn.example/x.js"></script>',
    'f.html': '<link rel="stylesheet" href="//fonts.example/x.css">',
    'g.html': '<meta http-equiv="refresh" content="0;url=/">',
    'h.html': '<base href="/x/">',
  };
  const found = findDistTraces(dist(bad));
  for (const file of Object.keys(bad)) assert.ok(found.some((f) => f.includes(file)), `${file} не найден: ${found.join('; ')}`);
});

test('JS: eval, new Function и document.write находятся, а методы с похожим именем — нет', () => {
  const dir = dist({ 'a.js': 'eval("1")', 'b.js': 'new Function("return 1")', 'c.js': 'document.write("x")', 'd.js': 'obj.eval(1); medieval(2); const retrieval = 1' });
  const found = findDistTraces(dir);
  assert.equal(found.length, 3, found.join('; '));
  assert.ok(!found.some((f) => f.includes('d.js')));
});

test('CSS: @import и url() на чужой адрес находятся', () => {
  const found = findDistTraces(dist({ 'a.css': '@import "x.css";', 'b.css': 'a{background:url(https://evil.example/x.png)}', 'c.css': 'a{background:url("//evil.example/x.png")}' }));
  assert.equal(found.length, 3, found.join('; '));
});
