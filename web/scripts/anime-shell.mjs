// Оболочки открытых страниц каталога для Caddy (директива `templates`): тайтл (`anime.html`) и полка — раздел, сезон, жанр (`shelf.html`). Это копия `index.html` сборки сайта, в которую Caddy подставляет
// HTML от API (`/v1/public/pages/{раздел}/{id}`): часть для `<head>` (заголовок, описание, канонический адрес, Open Graph), тело внутрь
// `<div id="root">` (React рисует страницу поверх) и разметка schema.org после него. Нет тайтла — пустой ответ API, шаблон отвечает 404.
// Запуск после сборки: node scripts/anime-shell.mjs [каталог сборки сайта]; пишет обе оболочки рядом с `index.html`.
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = fileURLToPath(new URL('.', import.meta.url));

/** Разделитель частей ответа API (тот же, что `PAGE_SPLIT` в `services::catalog::public::page`). */
export const SPLIT = '<!--body-->';

/** Разметка после корня: React её не перерисовывает. Прежний API (выкладывается отдельно) третьей части не присылает. */
export const SCHEMA = '{{if gt (len $p) 2}}{{index $p 2}}{{end}}';

/** Язык страницы — по приставке `/en` в совпавшем пути (первая группа); дальше его знают `<html lang>` и подзапрос. */
const language = (match) => `{{$l := "ru"}}{{if placeholder "http.regexp.${match}.1"}}{{$l = "en"}}{{end}}`;

/** Раздел, id и адрес полки Caddy берёт из совпадения пути (`@title_page`, `@shelf_page` в Caddyfile), а не из адреса целиком: подзапрос не уйдёт по чужому пути. */
export const TITLE = { match: 'title', address: '"/api/v1/public/pages/%s/%s?lang=%s" (placeholder "http.regexp.title.2") (placeholder "http.regexp.title.3") $l' };
export const SHELF = { match: 'shelf', address: '"/api/v1/public/pages/shelf?address=%s&lang=%s" (placeholder "http.regexp.shelf.2") $l' };

/** Открывающий тег сборки: язык в нём свой у каждой страницы. */
export const LANG = '<html lang="ru">';

const include = (address) => `{{$p := splitList "${SPLIT}" (httpInclude (printf ${address}))}}{{if lt (len $p) 2}}{{httpError 404}}{{end}}`;

/** Оболочка из `index.html` с подзапросом страницы `page`: свой `<title>` убирается (его даёт API), в конец `<head>` — подзапрос и `<head>`-часть, в корень — тело. */
export function animeShell(index, page = TITLE) {
  if (index.includes('{{')) throw new Error('в index.html уже есть «{{»: Caddy принял бы это за шаблон');
  if (!index.includes('<div id="root"></div>')) throw new Error('в index.html нет пустого <div id="root"></div>');
  if (!index.includes('</head>')) throw new Error('в index.html нет </head>');
  if (!index.includes(LANG)) throw new Error(`в index.html нет ${LANG}`);
  return (language(page.match) + index)
    .replace(LANG, '<html lang="{{$l}}">')
    .replace(/<title>[^<]*<\/title>\s*/, '')
    .replace('</head>', `${include(page.address)}{{index $p 0}}</head>`)
    .replace('<div id="root"></div>', `<div id="root">{{index $p 1}}</div>${SCHEMA}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const dist = process.argv[2] ?? join(here, '../apps/site/dist');
  const index = join(dist, 'index.html');
  if (!existsSync(index)) {
    console.error(`anime-shell: нет ${index}`);
    process.exit(1);
  }
  const html = readFileSync(index, 'utf8');
  writeFileSync(join(dist, 'anime.html'), animeShell(html));
  writeFileSync(join(dist, 'shelf.html'), animeShell(html, SHELF));
}
