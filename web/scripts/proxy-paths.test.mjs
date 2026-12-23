// Прокси пропускает к API только перечисленные адреса (`@public path` в deploy/Caddyfile). Новый адрес, забытый в списке, в тестах и
// в dev-режиме работает, а на сервере отвечает 404 — так на главной не загрузилась лента канала. Тест сверяет список с кодом сайта.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const web = join(dirname(fileURLToPath(import.meta.url)), '..');
const allowed = readFileSync(join(web, '../deploy/Caddyfile'), 'utf8').match(/@public path ([^\n]*)/)[1].trim().split(/\s+/);

/** Закрыто намеренно, экран умеет без этого: список ботов API отдаёт только ботам, у приглашения вместо ссылки остаётся команда с кодом. */
const CLOSED = ['/v1/bots'];

const passes = (path) => allowed.some((rule) => (rule.endsWith('*') ? path.startsWith(rule.slice(0, -1)) : path === rule));

/** Адреса API в исходниках: строки `/v1/…` вне тестов и сгенерированных типов. */
function calls() {
  const found = new Map();
  const roots = ['apps/site/src', ...readdirSync(join(web, 'packages')).map((name) => `packages/${name}/src`)];
  for (const root of roots) {
    let files = [];
    try {
      files = readdirSync(join(web, root), { recursive: true });
    } catch (e) {
      if (e.code !== 'ENOENT') throw e;
    }
    for (const file of files) {
      if (!/\.tsx?$/.test(file) || /\.(test|gen|stories)\.tsx?$/.test(file)) continue;
      const source = readFileSync(join(web, root, file), 'utf8');
      for (const [, path] of source.matchAll(/['"`](\/v1\/[^'"`\s?]*)/g)) found.set(path, `${root}/${file}`);
    }
  }
  return found;
}

test('каждый адрес API, к которому обращается сайт, пропускает прокси', () => {
  const found = calls();
  assert.ok(found.size > 40, `нашлось только ${found.size} адресов: формат вызовов изменился, обновите тест`);
  const lost = [...found].filter(([path]) => !passes(path) && !CLOSED.includes(path));
  assert.deepEqual(lost, [], 'добавьте адрес в `@public path` в deploy/Caddyfile');
});

test('исключения не устарели: адрес ещё используется и всё ещё закрыт', () => {
  const found = calls();
  for (const path of CLOSED) assert.ok(found.has(path) && !passes(path), `уберите ${path} из исключений`);
});
