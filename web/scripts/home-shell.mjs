// Гостевая главная для Caddy (`/` без сессии, директива `templates`): копия `index.html` сборки с готовым текстом лендинга. Поисковики и ИИ-боты,
// которые не запускают скрипты, видят, что это за сайт; React потом рисует лендинг поверх. Тексты — из переводов сайта, второй копии нет;
// то, что зависит от домена и базы (канонический адрес, превью, популярные тайтлы), подставляет API (`/v1/public/pages/home`).
// Запуск после сборки: node scripts/home-shell.mjs [каталог сборки сайта]; пишет `home.html` и английскую `home-en.html` рядом с `index.html`.
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { LANG, SCHEMA, SPLIT } from './anime-shell.mjs';

const here = fileURLToPath(new URL('.', import.meta.url));

const include = (lang) => `{{$p := splitList "${SPLIT}" (httpInclude "/api/v1/public/pages/home?lang=${lang}")}}`;

function esc(text) {
  if (typeof text !== 'string') throw new Error('в переводах лендинга нет нужной строки');
  if (text.includes('{{')) throw new Error(`строка с подстановкой не годится для готового текста: ${text}`);
  return text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;');
}

const p = (text) => `<p>${esc(text)}</p>`;
const h2 = (text) => `<h2>${esc(text)}</h2>`;
const list = (items) => `<ul>${items.map((x) => `<li>${esc(x)}</li>`).join('')}</ul>`;

/** Текст лендинга: те же блоки и в том же порядке, что на странице (`features/landing/GuestHome`). */
function text(l) {
  const features = Object.values(l.features).filter((f) => f.title && f.text);
  return [
    `<h1>${esc(l.hero.title)}</h1>`, p(l.hero.lead), list(l.hero.facts),
    '{{index $p 1}}',
    h2(l.features.title), ...features.map((f) => `<h3>${esc(f.title)}</h3>${p(f.text)}${list(f.points)}`),
    h2(l.telegram.title), p(l.telegram.lead),
    h2(l.import.title), list(l.import.items.map((x) => `${x.name}: ${x.how}`)),
    h2(l.faq.title), ...l.faq.items.map((x) => `<h3>${esc(x.q)}</h3>${p(x.a)}`),
  ].join('');
}

export function homeShell(index, landing, lang = 'ru') {
  if (index.includes('{{')) throw new Error('в index.html уже есть «{{»: Caddy принял бы это за шаблон');
  if (!index.includes('<div id="root"></div>') || !/<title>[^<]*<\/title>/.test(index)) throw new Error('в index.html нет пустого корня или <title>');
  const title = esc(landing.meta.title);
  const about = esc(landing.meta.description);
  const head = `<title>${title}</title><meta name="description" content="${about}"><meta property="og:title" content="${title}"><meta property="og:description" content="${about}">`;
  if (!index.includes(LANG)) throw new Error(`в index.html нет ${LANG}`);
  return index
    .replace(LANG, `<html lang="${lang}">`)
    .replace(/<title>[^<]*<\/title>/, () => head)
    .replace('</head>', () => `${include(lang)}{{index $p 0}}</head>`)
    .replace('<div id="root"></div>', () => `<div id="root"><article data-prerender>${text(landing)}</article></div>${SCHEMA}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const dist = process.argv[2] ?? join(here, '../apps/site/dist');
  const index = join(dist, 'index.html');
  if (!existsSync(index)) {
    console.error(`home-shell: нет ${index}`);
    process.exit(1);
  }
  const html = readFileSync(index, 'utf8');
  for (const [lang, file] of [['ru', 'home.html'], ['en', 'home-en.html']]) {
    const { landing } = JSON.parse(readFileSync(join(here, `../apps/site/locales/${lang}/site.json`), 'utf8'));
    writeFileSync(join(dist, file), homeShell(html, landing, lang));
  }
}
