/**
 * Устаревшая вкладка после выкладки новой версии: имена файлов сборки содержат хеш, старый чанк на сервере уже не лежит, и загрузка экрана падает
 * («Failed to fetch dynamically imported module»). Лечится одной перезагрузкой: `index.html` не кешируется и ссылается на новые файлы.
 * Перезагрузка делается не чаще раза в `MIN_GAP_MS`, чтобы по-настоящему сломанная сборка не зациклила страницу.
 */
const KEY = 'chunk-reload-at';
const MIN_GAP_MS = 15_000;

const CHUNK_ERRORS = [
  'dynamically imported module', // Chrome, Brave, Edge, Firefox («error loading dynamically imported module»)
  'importing a module script failed', // Safari
  'failed to load module script', // ответ с неверным типом (SPA отдал index.html вместо файла)
  'unable to preload css',
];

/** Это сбой загрузки чанка (а не ошибка кода экрана)? */
export function isChunkError(error: unknown): boolean {
  const text = (error instanceof Error ? error.message : typeof error === 'string' ? error : '').toLowerCase();
  return CHUNK_ERRORS.some((m) => text.includes(m));
}

/** Отмечает попытку починки; `false` — такая уже была меньше `gap` назад или хранилище недоступно (без него от цикла не защититься). */
function claim(key: string, gap: number, now: number = Date.now()): boolean {
  try {
    const last = Number(window.sessionStorage.getItem(key));
    if (last && now - last < gap) return false;
    window.sessionStorage.setItem(key, String(now));
    return true;
  } catch {
    return false;
  }
}

/** Перезагружает страницу, если не делала этого только что; `false` — уже перезагружали, показываем обычное сообщение. */
export function reloadOnce(now: number = Date.now(), reload: () => void = () => window.location.reload()): boolean {
  if (!claim(KEY, MIN_GAP_MS, now)) return false;
  reload();
  return true;
}

/** Сколько ждать раздел, прежде чем считать, что его файл завис. */
export const STUCK_MS = 8000;
const REFETCH_MS = 10_000;
/** Ожидание и скачивание дольше `MIN_GAP_MS`, поэтому у этой починки свой срок: иначе файл, который не отдаётся совсем, перезагружал бы страницу по кругу. */
const STUCK_KEY = 'chunk-stuck-at';
const STUCK_GAP_MS = 5 * 60_000;

/** Файлы сборки, которые страница запросила, но так и не получила: у полученного есть запись в `performance`. */
export function pendingChunks(doc: Document = document, done: readonly { name: string }[] = performance.getEntriesByType('resource')): string[] {
  const got = new Set(done.map((e) => e.name));
  return [...doc.querySelectorAll<HTMLLinkElement>('link[rel="modulepreload"]')].map((l) => l.href).filter((href) => !got.has(href));
}

/**
 * Раздел не открывается, потому что файл завис: сервер на запрос отвечает, а браузер ответа не видит (24.12.2026, один файл админки за Cloudflare, висел и
 * с отключённым кешем браузера, потом прошло само). Качаем зависшее ещё раз мимо кеша: дошло — файл ложится в кеш браузера, и после перезагрузки раздел
 * открывается без сети. `false` — уже чинили недавно, и не помогло: пора показать сообщение.
 */
export async function recoverStuck(files: string[] = pendingChunks(), reload: () => void = () => window.location.reload()): Promise<boolean> {
  if (!claim(STUCK_KEY, STUCK_GAP_MS)) return false;
  await Promise.allSettled(files.map(async (url) => (await fetch(url, { cache: 'reload', signal: AbortSignal.timeout(REFETCH_MS) })).arrayBuffer()));
  reload();
  return true;
}

/** Vite сообщает о сбое предзагрузки чанка событием: чиним тем же способом, не дожидаясь ошибки маршрута. */
export function installChunkRecovery(): void {
  window.addEventListener('vite:preloadError', (event) => {
    if (reloadOnce()) event.preventDefault();
  });
}
