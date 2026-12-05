// Сторож готовых бандлов: в собранных приложениях не должно быть признаков внедрения кода и внешних зависимостей страницы.
// Запуск: node scripts/dist-guard.mjs [каталог сборки …]; без аргументов — dist обоих приложений. Код выхода 1 — найдены признаки.
//
// Что ищем и почему:
// * HTML: встроенные скрипты (`<script>` без `src`), обработчики `on…=`, адреса `javascript:`, `<iframe|object|embed|base>`, `<meta refresh>`,
//   скрипты, стили и шрифты с чужих адресов: политика CSP (`script-src 'self'`) всё это и так запретит, но сборка не должна на это рассчитывать;
// * JS: `eval(`, `new Function(`, `document.write(`: исполнение строк как кода. В наших зависимостях их нет, и появление означает
//   новую зависимость или изменение сборки, которое надо разобрать глазами;
// * CSS: `@import` и `url(…)` на чужие адреса (картинки и шрифты только свои файлы).
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = fileURLToPath(new URL('.', import.meta.url));

/** Рекурсивно собирает текстовые файлы сборки. */
function* walk(dir) {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) yield* walk(path);
    else if (/\.(js|mjs|css|html)$/.test(name)) yield path;
  }
}

const HTML_RULES = [
  [/<script(?![^>]*\bsrc=)[^>]*>/i, 'встроенный <script> без src'],
  [/\son[a-z]+\s*=/i, 'встроенный обработчик события (on…=)'],
  [/javascript:/i, 'адрес javascript:'],
  [/<(iframe|object|embed|base)\b/i, 'элемент, подгружающий чужой код или меняющий адреса'],
  [/<meta[^>]+http-equiv=["']?refresh/i, 'meta refresh'],
  [/<(?:script|link|img|source)\b[^>]*\b(?:src|href)=["'](?:https?:)?\/\/[^"']+/i, 'ресурс с чужого адреса'],
];
const JS_RULES = [
  [/(?<![.\w$])eval\(/, 'eval('],
  [/\bnew Function\(/, 'new Function('],
  [/\bdocument\.write(?:ln)?\(/, 'document.write('],
];
const CSS_RULES = [
  [/@import\b/i, '@import'],
  [/url\(\s*["']?(?:https?:)?\/\/[^)]+\)/i, 'url() на чужой адрес'],
];

/** Возвращает список «файл: признак» по одному каталогу сборки. */
export function findDistTraces(dir) {
  const found = [];
  for (const file of walk(dir)) {
    const text = readFileSync(file, 'utf8');
    const rules = file.endsWith('.html') ? HTML_RULES : file.endsWith('.css') ? CSS_RULES : JS_RULES;
    for (const [pattern, what] of rules) if (pattern.test(text)) found.push(`${file}: ${what}`);
  }
  return found;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const dirs = process.argv.length > 2 ? process.argv.slice(2) : [join(here, '../apps/site/dist'), join(here, '../apps/admin/dist')];
  let failed = false;
  for (const dir of dirs) {
    try {
      statSync(dir);
    } catch {
      console.error(`dist-guard: каталог сборки не найден: ${dir}`);
      process.exit(1);
    }
    const found = findDistTraces(dir);
    if (found.length > 0) {
      failed = true;
      console.error(`dist-guard: в сборке ${dir} найдены признаки внедрения кода:\n` + found.join('\n'));
    } else console.log(`dist-guard: ${dir} чист`);
  }
  if (failed) process.exit(1);
}
