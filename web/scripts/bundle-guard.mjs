// Сторож бандла: в сборке сайта не должно быть админского кода.
// Запуск: node scripts/bundle-guard.mjs [каталог сборки сайта]; код выхода 1 — найдены признаки.
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = fileURLToPath(new URL('.', import.meta.url));
const { markers } = JSON.parse(readFileSync(join(here, 'bundle-markers.json'), 'utf8'));

/** Рекурсивно собирает текстовые файлы сборки. */
function* walk(dir) {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) yield* walk(path);
    else if (/\.(js|mjs|css|html|json|map|txt)$/.test(name)) yield path;
  }
}

/** Возвращает список «файл: признак» для всех найденных признаков админки. */
export function findAdminTraces(dir) {
  const found = [];
  for (const file of walk(dir)) {
    const text = readFileSync(file, 'utf8');
    for (const marker of markers) if (text.includes(marker)) found.push(`${file}: ${marker}`);
  }
  return found;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const dir = process.argv[2] ?? join(here, '../apps/site/dist');
  try {
    statSync(dir);
  } catch {
    console.error(`bundle-guard: каталог сборки не найден: ${dir}`);
    process.exit(1);
  }
  const found = findAdminTraces(dir);
  if (found.length > 0) {
    console.error('bundle-guard: в бандле сайта найден админский код:\n' + found.join('\n'));
    process.exit(1);
  }
  console.log(`bundle-guard: ${dir} чист`);
}
