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

test('стиль блокировки прокрутки под диалогом лежит в нашем CSS, а вставка из зависимости убрана в обоих приложениях', () => {
  for (const app of ['site', 'admin']) {
    assert.match(readFileSync(join(here, `../apps/${app}/vite.config.ts`), 'utf8'), /resolve: \{ alias \}/, `${app}: без подмены react-style-singleton диалог вставит <style>`);
  }
  assert.match(readFileSync(join(here, '../packages/ui/src/base.css'), 'utf8'), /body\[data-scroll-locked\] \{ overflow: hidden;/);
});

test('в Caddyfile одна политика со style-src: у входа и админки политика приложения', () => {
  assert.equal(styleSrcs.length, 1);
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

test('COOP у страниц — same-origin: вход через Telegram идёт редиректом в той же вкладке, всплывающих окон нет', () => {
  assert.match(snippet('app_csp'), /Cross-Origin-Opener-Policy "same-origin"/);
  // Общий блок применяется последним и перезаписал бы значение страницы: COOP в нём быть не должно.
  assert.doesNotMatch(snippet('secure_headers'), /Cross-Origin-Opener-Policy/);
});

test('сторонних скриптов нет, iframe только для настроенного плеера: ни виджета Telegram, ни отдельной политики для страницы входа', () => {
  assert.doesNotMatch(caddyfile, /telegram\.org/);
  assert.doesNotMatch(caddyfile, /\(login_csp\)/);
  assert.match(snippet('app_csp'), /script-src 'self';/);
  assert.deepEqual(snippet('app_csp').match(/frame-src [^;]+/g), ["frame-src {$VIBIX_FRAME_ORIGIN:'none'}"]);
});

test('дневник встраивает ровно один изолированный iframe из ответа API', () => {
  const player = readFileSync(join(here, '../apps/site/src/features/diary/VibixPlayer.tsx'), 'utf8');
  assert.equal(player.match(/<iframe\b/g)?.length, 1);
  assert.match(player, /src=\{player\.iframe_url\}/);
  assert.match(player, /sandbox="allow-scripts allow-same-origin allow-presentation"/);
  assert.match(player, /referrerPolicy="strict-origin"/);
  assert.doesNotMatch(player, /srcDoc|embed_code/);
});

test('админка и её API идут только через шлюз admin_gate', () => {
  const adminApi = caddyfile.match(/@admin_api path[^\n]*\n\s*handle @admin_api \{([\s\S]*?)\n\t\t\}/);
  assert.ok(adminApi, 'в Caddyfile нет блока админского API');
  assert.match(adminApi[1], /import admin_gate/);
  const publisherApi = caddyfile.match(/@publisher_api path[^\n]*\n\s*handle @publisher_api \{([\s\S]*?)\n\t\t\}/);
  assert.ok(publisherApi, 'в Caddyfile нет блока админского API сервиса публикаций');
  assert.ok(publisherApi[1].indexOf('import admin_gate') >= 0 && publisherApi[1].indexOf('import admin_gate') < publisherApi[1].indexOf('reverse_proxy publisher'), 'ручки редакции идут только после шлюза');
  assert.ok(caddyfile.indexOf('handle @publisher_api') < caddyfile.indexOf('handle @admin_api'), 'иначе пути редакции заберёт общий блок админки');
  // Код админки (модуль, стили, ресурсы) — только после шлюза; страницы /admin/* отдаёт оболочка сайта (см. `AdminHost`).
  const adminFiles = caddyfile.match(/@admin_files path ([^\n]*)\n\thandle @admin_files \{([\s\S]*?)\n\t\}/);
  assert.ok(adminFiles, 'в Caddyfile нет блока файлов админки');
  for (const path of ['/admin/embed.js', '/admin/admin.css', '/admin/assets/*']) assert.ok(adminFiles[1].includes(path), `шлюз должен закрывать ${path}`);
  assert.match(adminFiles[2], /import admin_gate/);
  assert.ok(adminFiles[2].indexOf('import admin_gate') < adminFiles[2].indexOf('file_server'), 'шлюз должен стоять раньше отдачи файлов');
  assert.doesNotMatch(caddyfile, /@admin_app/, 'страницы /admin/* не имеют своего блока: их отдаёт оболочка сайта');
  // Проверка шлюза (`/v1/auth/admin/verify`) наружу не выставляется: её нет в публичном списке API.
  assert.doesNotMatch(caddyfile.match(/@public path[^\n]*/)[0], /auth\/admin\/verify/);
});

/** Директивы политики приложения: имя → список источников. */
function directives(policy) {
  return Object.fromEntries(policy.split(';').map((d) => d.trim()).filter(Boolean).map((d) => { const [name, ...sources] = d.split(/\s+/); return [name, sources]; }));
}
const appPolicy = directives(snippet('app_csp').match(/Content-Security-Policy "([^"]+)"/)[1]);

test('политика приложения не допускает исполнение строк и встроенных скриптов', () => {
  const script = appPolicy['script-src'] ?? appPolicy['default-src'];
  assert.deepEqual(script, ["'self'"], 'script-src должен быть только self: ни хешей, ни unsafe-*, ни чужих хостов');
  for (const [name, sources] of Object.entries(appPolicy)) {
    for (const src of sources) {
      assert.ok(!/unsafe-eval|wasm-unsafe-eval|unsafe-hashes|strict-dynamic/.test(src), `${name}: ${src}`);
      assert.ok(src !== '*' && src !== 'https:' && src !== 'http:', `${name}: слишком широкий источник ${src}`);
    }
  }
  assert.ok(!appPolicy['style-src'].includes("'unsafe-inline'"), 'style-src без unsafe-inline');
});

test('политика приложения закрывает фреймы, базовый адрес, плагины и формы', () => {
  assert.deepEqual(appPolicy['frame-ancestors'], ["'none'"]);
  assert.deepEqual(appPolicy['base-uri'], ["'none'"]);
  assert.deepEqual(appPolicy['form-action'], ["'self'"]);
  assert.deepEqual(appPolicy['connect-src'], ["'self'"]);
  // object-src наследует default-src, iframe ограничен отдельной директивой.
  assert.deepEqual(appPolicy['default-src'], ["'self'"]);
  assert.equal(appPolicy['object-src'], undefined);
});

test('нарушения политики браузер присылает в публичный приёмник API, на свой хост и только по https', () => {
  assert.deepEqual(appPolicy['report-uri'], ['/api/v1/public/csp-report']);
  assert.deepEqual(appPolicy['report-to'], ['csp']);
  assert.match(snippet('app_csp'), /header Reporting-Endpoints `csp="https:\/\/\{host\}\/api\/v1\/public\/csp-report"`/);
  // приёмник открыт без входа: он внутри публичной группы `/v1/public/*`
  assert.match(caddyfile.match(/@public path[^\n]*/)[0], /\/v1\/public\/\*/);
});

test('заголовки безопасности на месте: nosniff, запрет фреймов, HSTS, referrer, права браузера', () => {
  const headers = snippet('secure_headers');
  for (const needle of ['Strict-Transport-Security', 'X-Content-Type-Options nosniff', 'X-Frame-Options DENY', 'Referrer-Policy no-referrer', 'Permissions-Policy']) {
    assert.ok(headers.includes(needle), `в secure_headers нет ${needle}`);
  }
});

test('микрофон доступен только самому сайту внутри оболочки приложения', () => {
  assert.match(snippet('secure_headers'), /microphone=\(\)/);
  assert.match(snippet('voice_permissions'), /header @voice_page Permissions-Policy "camera=\(\), microphone=\(self\), geolocation=\(\), payment=\(\), usb=\(\)"/);
  assert.match(caddyfile, /@voice_page not path \/admin \/admin\/\*/);
  assert.equal(caddyfile.match(/microphone=\(self\)/g)?.length, 1);
  // Права документа не меняются при переходах внутри SPA, а миниапп входит без перезагрузки: оболочка без права оставит человека без микрофона.
  const shells = [...caddyfile.matchAll(/handle @(\w+) \{((?:(?!\n\t+handle )[\s\S])*?)rewrite \* \/[\w-]+\.html/g)];
  assert.deepEqual(shells.map((m) => m[1]).sort(), ['app', 'guest_home', 'guest_home_en', 'home_lost', 'page_busy', 'page_lost', 'shelf_page', 'title_page']);
  for (const [, name, body] of shells) assert.match(body, /import voice_permissions/, name);
});

test('только Worker локальной диктовки получает право компилировать WASM, без сети', () => {
  const block = caddyfile.match(/handle \/speech\/v1\/recognizer\.js \{([\s\S]*?)\n\t\}/)?.[1];
  assert.ok(block);
  const csp = directives(block.match(/Content-Security-Policy "([^"]+)"/)[1]);
  assert.deepEqual(csp['default-src'], ["'none'"]);
  assert.deepEqual(csp['connect-src'], ["'none'"]);
  assert.deepEqual(csp['script-src'], ["'wasm-unsafe-eval'"]);
  assert.equal(caddyfile.match(/wasm-unsafe-eval/g)?.length, 1);
  assert.match(caddyfile, /handle \/speech\/\* \{\s*import app_csp/);
});
