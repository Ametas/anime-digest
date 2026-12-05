// Политика CSP в deploy/Caddyfile запрещает inline-стили, но sonner (тосты в `packages/ui`) вставляет свой <style> при загрузке.
// Единственное исключение — хеш именно этого CSS. Тест держит хеш в Caddyfile равным хешу из установленной версии sonner:
// обновили sonner — тест падает и называет новое значение.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const caddyfile = readFileSync(join(here, '../../deploy/Caddyfile'), 'utf8');
const sha = (text) => `'sha256-${createHash('sha256').update(text).digest('base64')}'`;

/** CSS, который sonner вставляет в <head> (аргумент `__insertCSS` в его сборке). */
function sonnerCss() {
  const entry = createRequire(join(here, '../packages/ui/package.json')).resolve('sonner');
  const source = readFileSync(join(dirname(entry), 'index.mjs'), 'utf8');
  const match = source.match(/__insertCSS\("((?:[^"\\]|\\.)*)"\)/);
  assert.ok(match, 'в sonner не нашёлся __insertCSS: формат изменился, обновите тест');
  return JSON.parse(`"${match[1]}"`);
}

/** Директива `style-src` каждой из политик Caddyfile. */
const styleSrcs = [...caddyfile.matchAll(/Content-Security-Policy "[^"]*?style-src ([^;"]*)/g)].map((m) => m[1]);

test('в Caddyfile две политики со style-src', () => {
  assert.equal(styleSrcs.length, 2);
});

test('style-src разрешает CSS sonner по хешу, а не через unsafe-inline', () => {
  for (const directive of styleSrcs) {
    assert.ok(!directive.includes('unsafe-inline'), directive);
    assert.ok(directive.includes(sha(sonnerCss())), `style-src без актуального хеша sonner: ${sha(sonnerCss())}`);
    // sonner сперва вставляет пустой <style>, затем текст: проверка CSP срабатывает и на пустом.
    assert.ok(directive.includes(sha('')), 'style-src без хеша пустого <style>');
  }
});

/** Тело именованного фрагмента Caddyfile `(имя) { … }` (фрагменты не вложены, закрывающая скобка — в начале строки). */
const snippet = (name) => {
  const m = caddyfile.match(new RegExp(`\\(${name}\\) \\{([\\s\\S]*?)\\n\\}`));
  assert.ok(m, `в Caddyfile нет фрагмента ${name}`);
  return m[1];
};

test('страницы с виджетом Telegram держат окно входа: COOP same-origin-allow-popups, приложения — same-origin', () => {
  // Окно входа открывается из iframe виджета; при `same-origin` оно теряет связь с iframe и вход молча не срабатывает.
  assert.match(snippet('login_csp'), /Cross-Origin-Opener-Policy "same-origin-allow-popups"/);
  assert.match(snippet('app_csp'), /Cross-Origin-Opener-Policy "same-origin"/);
  // Общий блок применяется последним и перезаписал бы страницу входа: COOP в нём быть не должно.
  assert.doesNotMatch(snippet('secure_headers'), /Cross-Origin-Opener-Policy/);
});
