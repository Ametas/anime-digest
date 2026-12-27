// Сжимает статику заранее (Brotli, наибольшая степень): файл `x.js.br` рядом с `x.js`, Caddy отдаёт его сам (`precompressed br` в Caddyfile). На лету такая
// степень слишком дорога, а файлы сборки неизменны, поэтому хватает одного раза. Кто не понимает Brotli, получает прежнее сжатие на лету.
// Запуск после сборки и сторожей: node scripts/precompress.mjs <каталог сборки> [ещё каталоги].
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { brotliCompressSync, constants } from 'node:zlib';

/** Текстовая статика; HTML не трогаем: страницу тайтла Caddy дополняет шаблоном. Картинки и шрифты уже сжаты. */
const TEXT = /\.(js|css|svg|json)$/;
/** Мельче сжимать незачем: ответ и так помещается в один пакет. */
const MIN_BYTES = 1024;

/** Пишет `.br` рядом с каждым подходящим файлом каталога; отдаёт число файлов и байты до и после. */
export function precompress(dir) {
  const total = { files: 0, before: 0, after: 0 };
  for (const entry of readdirSync(dir, { recursive: true, withFileTypes: true })) {
    if (!entry.isFile() || !TEXT.test(entry.name)) continue;
    const path = join(entry.parentPath, entry.name);
    const raw = readFileSync(path);
    if (raw.length < MIN_BYTES) continue;
    const packed = brotliCompressSync(raw, { params: { [constants.BROTLI_PARAM_MODE]: constants.BROTLI_MODE_TEXT, [constants.BROTLI_PARAM_SIZE_HINT]: raw.length } });
    if (packed.length >= raw.length) continue;
    writeFileSync(`${path}.br`, packed);
    total.files += 1;
    total.before += raw.length;
    total.after += packed.length;
  }
  return total;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const dirs = process.argv.slice(2);
  if (dirs.length === 0) {
    console.error('precompress: укажите каталог сборки');
    process.exit(1);
  }
  for (const dir of dirs) {
    const { files, before, after } = precompress(dir);
    if (files === 0) {
      console.error(`precompress: в ${dir} нечего сжимать — сборка пуста?`);
      process.exit(1);
    }
    console.log(`precompress: ${dir}: ${files} файлов, ${Math.round(before / 1024)} → ${Math.round(after / 1024)} КБ`);
  }
}
