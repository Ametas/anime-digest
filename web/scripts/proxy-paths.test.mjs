// Прокси пропускает к API только перечисленные адреса (`@public path` в deploy/Caddyfile). Новый адрес, забытый в списке, в тестах и
// в dev-режиме работает, а на сервере отвечает 404 — так на главной не загрузилась лента канала. Тест сверяет список с кодом сайта.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const web = join(dirname(fileURLToPath(import.meta.url)), '..');
const caddyfile = readFileSync(join(web, '../deploy/Caddyfile'), 'utf8');
const allowed = caddyfile.match(/@public path ([^\n]*)/)[1].trim().split(/\s+/);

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
  const lost = [...found].filter(([path]) => !passes(path));
  assert.deepEqual(lost, [], 'добавьте адрес в `@public path` в deploy/Caddyfile');
});

test('каждый экран сайта есть в списке прокси: иначе прямая ссылка ответит 404', () => {
  const app = caddyfile.match(/\n\t@app path ([^\n]*)/)[1].trim().split(/\s+/);
  const pages = ['title_page path_regexp title', 'shelf_page path_regexp shelf'].map((m) => new RegExp(caddyfile.match(new RegExp(`@${m} (\\S+)`))[1]));
  const routes = [...readFileSync(join(web, 'apps/site/src/app/routes.tsx'), 'utf8').matchAll(/path: '(\/[^']*)'/g)].map((m) => m[1]);
  assert.ok(routes.length > 12, routes.join());
  const sample = (route) => route.replace('/*', '/x').replace(':kind/:slug', 'genre/fantasy').replace(/:\w+/, '12');
  const open = (path) => pages.some((re) => re.test(path)) || app.some((rule) => (rule.endsWith('/*') ? path.startsWith(rule.slice(0, -1)) : path === rule));
  assert.deepEqual(routes.filter((r) => !open(sample(r))), [], 'добавьте экран в `@app path` в deploy/Caddyfile');
});

test('каждый вид полки из API открывается прямой ссылкой на обоих языках', () => {
  const kinds = readFileSync(join(web, 'packages/api/src/site.gen.ts'), 'utf8').match(/ShelfKind: ([^;]+);/)[1].match(/\w+/g);
  assert.ok(kinds.includes('genre'), kinds.join());
  const shelf = new RegExp(caddyfile.match(/@shelf_page path_regexp shelf (\S+)/)[1]);
  assert.deepEqual(kinds.flatMap((k) => [`/anime/${k}/5-x`, `/en/anime/${k}/5-x`]).filter((path) => !shelf.test(path)), [], 'добавьте вид в `@shelf_page` в deploy/Caddyfile');
});

test('каждый раздел карты сайта из API открывается по адресу из /sitemap.xml', () => {
  const sections = readFileSync(join(web, 'packages/api/src/site.gen.ts'), 'utf8').match(/SitemapSection: ([^;]+);/)[1].match(/\w+/g);
  assert.ok(sections.includes('anime'), sections.join());
  const file = new RegExp(caddyfile.match(/@sitemap_file path_regexp sitemap (\S+)/)[1]);
  assert.deepEqual(sections.filter((s) => !file.test(`/sitemap-${s}-1.xml`)), [], 'добавьте раздел в `@sitemap_file` в deploy/Caddyfile');
});

test('robots.txt не закрывает адреса, которые спрашивает сайт: иначе Google видит ошибку вместо страницы', () => {
  const rules = [...caddyfile.matchAll(/^\t+Disallow: (\/\S+)$/gm)].map((m) => m[1]);
  assert.deepEqual(rules, ['/admin']);
  const blocked = [...calls().keys()].filter((path) => rules.some((rule) => `/api${path}`.startsWith(rule)));
  assert.deepEqual(blocked, []);
});

test('robots.txt не хранится в CDN: иначе после включения индексации поисковики ещё часами видят запрет', () => {
  assert.match(caddyfile.match(/\n\thandle \/robots\.txt \{([\s\S]*?)\n\t\}/)?.[1] ?? '', /header Cache-Control "no-cache"/);
});

test('файлы сборки хранятся год, а отсутствующий файл не хранится', () => {
  // порядок строк важен только внутри `route`: вне его Caddy ставит общий заголовок последним, и он перебивает «хранить год»
  const block = caddyfile.match(/handle @assets \{\s*route \{([\s\S]*?)\n\t\t\}/)?.[1] ?? '';
  const [none, year] = [block.indexOf('header Cache-Control "no-store"'), block.indexOf('header @asset_exists Cache-Control "public, max-age=31536000, immutable"')];
  assert.ok(none >= 0 && year > none, block);
  assert.doesNotMatch(block, /try_files/, 'вместо отсутствующего скрипта ушла бы оболочка сайта');
});

test('открытая страница без ответа API отдаёт оболочку с 503, а не пустую ошибку', () => {
  const rules = [...caddyfile.match(/@page_busy expression `[^`]*path\(([^)]*)\)`/)[1].matchAll(/'([^']+)'/g)].map((m) => m[1]);
  const busy = (path) => rules.some((rule) => (rule.endsWith('/*') ? path.startsWith(rule.slice(0, -1)) : path === rule));
  const pages = ['/anime', '/manga', '/anime/59-steins-gate', '/manga/2-berserk', '/character/71-okabe', '/anime/schedule', '/manga/genre/fantasy', '/anime/like/59-steins-gate'];
  assert.deepEqual([...pages, ...pages.map((p) => `/en${p}`)].filter((p) => !busy(p)), []);
  assert.ok(!busy('/api/v1/me') && !busy('/assets/x.js'));
});

test('подзапросы шаблонов (127.0.0.1) доверенные при любом TRUSTED_PROXIES: иначе лимит страниц общий на всех', () => {
  assert.match(caddyfile, /trusted_proxies static 127\.0\.0\.1\/32 \{\$TRUSTED_PROXIES/);
});
