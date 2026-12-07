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

/** Перезагружает страницу, если не делала этого только что; `false` — уже перезагружали, показываем обычное сообщение. */
export function reloadOnce(now: number = Date.now(), reload: () => void = () => window.location.reload()): boolean {
  try {
    const last = Number(window.sessionStorage.getItem(KEY));
    if (last && now - last < MIN_GAP_MS) return false;
    window.sessionStorage.setItem(KEY, String(now));
  } catch {
    // хранилище недоступно (приватный режим): без защиты от цикла перезагружаться нельзя
    return false;
  }
  reload();
  return true;
}

/** Vite сообщает о сбое предзагрузки чанка событием: чиним тем же способом, не дожидаясь ошибки маршрута. */
export function installChunkRecovery(): void {
  window.addEventListener('vite:preloadError', (event) => {
    if (reloadOnce()) event.preventDefault();
  });
}
