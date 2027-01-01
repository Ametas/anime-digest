// Сторож ленивых кусков: праздничное оформление, содержимое шторки и локальная диктовка должны грузиться отдельно и только когда нужно.
// Проверка по собранному `apps/site/dist`: такие куски есть, их нет среди начальных скриптов страниц (`index.html`, `login.html`)
// и среди того, что начальные скрипты подключают статически (`import … from "./x.js"`; динамический `import("./x.js")` не считается).
// Запуск: node scripts/lazy-guard.mjs [каталог сборки сайта]; код выхода 1 — найдено нарушение.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = fileURLToPath(new URL('.', import.meta.url));
/** Имена ленивых кусков в сборке (по файлу, с которого начинается кусок). */
export const LAZY_CHUNKS = [/^festive-.*\.js$/, /^FestStrip-.*\.js$/, /^SheetContent-.*\.js$/, /^localEngine-.*\.js$/, /^DeviceSource-.*\.js$/];

const PAGES = ['index.html', 'login.html'];

/** Начальные скрипты страницы: `<script type="module" src>` и `<link rel="modulepreload" href>`. */
export function initialScripts(html) {
  const found = new Set();
  for (const m of html.matchAll(/<(?:script|link)\b[^>]*?(?:src|href)="([^"]+\.js)"[^>]*>/g)) found.add(m[1]);
  return [...found];
}

/** Статические импорты файла сборки: `from"./a.js"` и `import"./a.js"`; динамические `import("./a.js")` сюда не попадают. */
export function staticImports(code) {
  return [...code.matchAll(/(?:\bfrom\s*|\bimport\s*)["'](\.[^"']+\.js)["']/g)].map((m) => m[1]);
}

/** Возвращает список нарушений (пустой — всё хорошо). */
export function lazyViolations(dist) {
  const problems = [];
  const files = existsSync(join(dist, 'assets')) ? readdirSync(join(dist, 'assets')) : [];
  const lazy = LAZY_CHUNKS.map((re) => ({ re, file: files.find((f) => re.test(f)) }));
  for (const { re, file } of lazy) if (!file) problems.push(`нет ленивого куска ${re}: он слился с основным бандлом или переименован`);
  const lazyFiles = new Set(lazy.map((l) => l.file).filter(Boolean));
  for (const page of PAGES) {
    const path = join(dist, page);
    if (!existsSync(path)) continue;
    const seen = new Set();
    const queue = initialScripts(readFileSync(path, 'utf8')).map((src) => resolve(dist, src.replace(/^\//, '')));
    while (queue.length) {
      const file = queue.pop();
      if (seen.has(file) || !existsSync(file)) continue;
      seen.add(file);
      const name = file.split('/').pop();
      if (lazyFiles.has(name)) problems.push(`${page}: ленивый кусок ${name} грузится сразу`);
      for (const imp of staticImports(readFileSync(file, 'utf8'))) queue.push(resolve(dirname(file), imp));
    }
  }
  return problems;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const dist = process.argv[2] ?? join(here, '../apps/site/dist');
  if (!existsSync(dist)) {
    console.error(`lazy-guard: каталог сборки не найден: ${dist}`);
    process.exit(1);
  }
  const problems = lazyViolations(dist);
  if (problems.length > 0) {
    console.error('lazy-guard: нарушена ленивая загрузка:\n' + problems.join('\n'));
    process.exit(1);
  }
  console.log(`lazy-guard: ${dist} — праздничное оформление, шторка и локальная диктовка грузятся лениво`);
}
