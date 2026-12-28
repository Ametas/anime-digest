// Оболочка страницы тайтла для Caddy (`/anime/*` и `/manga/*`, директива `templates`): копия `index.html` сборки сайта, в которую Caddy подставляет
// HTML от API (`/v1/public/pages/{раздел}/{id}`): часть для `<head>` (заголовок, описание, канонический адрес, Open Graph), тело внутрь
// `<div id="root">` (React рисует страницу поверх) и разметка schema.org после него. Нет тайтла — пустой ответ API, шаблон отвечает 404.
// Запуск после сборки: node scripts/anime-shell.mjs [каталог сборки сайта]; пишет `anime.html` рядом с `index.html`.
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = fileURLToPath(new URL('.', import.meta.url));

/** Разделитель частей ответа API (тот же, что `PAGE_SPLIT` в `services::catalog::public::page`). */
export const SPLIT = '<!--body-->';

/** Разметка после корня: React её не перерисовывает. Прежний API (выкладывается отдельно) третьей части не присылает. */
export const SCHEMA = '{{if gt (len $p) 2}}{{index $p 2}}{{end}}';

/** Раздел и id тайтла Caddy берёт из совпадения пути (`@title_page` в Caddyfile), а не из адреса целиком: подзапрос не уйдёт по чужому пути. */
const INCLUDE = `{{$p := splitList "${SPLIT}" (httpInclude (printf "/api/v1/public/pages/%s/%s" (placeholder "http.regexp.title.1") (placeholder "http.regexp.title.2")))}}{{if lt (len $p) 2}}{{httpError 404}}{{end}}`;

/** Оболочка из `index.html`: свой `<title>` убирается (его даёт API), в конец `<head>` — подзапрос и `<head>`-часть, в корень — тело. */
export function animeShell(index) {
  if (index.includes('{{')) throw new Error('в index.html уже есть «{{»: Caddy принял бы это за шаблон');
  if (!index.includes('<div id="root"></div>')) throw new Error('в index.html нет пустого <div id="root"></div>');
  if (!index.includes('</head>')) throw new Error('в index.html нет </head>');
  return index
    .replace(/<title>[^<]*<\/title>\s*/, '')
    .replace('</head>', `${INCLUDE}{{index $p 0}}</head>`)
    .replace('<div id="root"></div>', `<div id="root">{{index $p 1}}</div>${SCHEMA}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const dist = process.argv[2] ?? join(here, '../apps/site/dist');
  const index = join(dist, 'index.html');
  if (!existsSync(index)) {
    console.error(`anime-shell: нет ${index}`);
    process.exit(1);
  }
  writeFileSync(join(dist, 'anime.html'), animeShell(readFileSync(index, 'utf8')));
}
