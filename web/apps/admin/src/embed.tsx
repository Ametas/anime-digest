import '@anime-hub/ui/styles.css';
import { mountApp } from '@anime-hub/shell';
import { setEmbedded } from './embedded';
import { resources } from './app/resources';
import { routes } from './app/routes';

/** Стили админки лежат одним файлом рядом с этим модулем (`admin.css`, см. vite.config.ts): в сборке их подключает страница, во встроенном виде — этот вызов. */
function ensureStyles() {
  if (!import.meta.env.PROD) return;
  const href = new URL('./admin.css', import.meta.url).href;
  if (document.querySelector(`link[href="${href}"]`)) return;
  const link = document.createElement('link');
  link.rel = 'stylesheet';
  link.href = href;
  document.head.append(link);
}

/**
 * Вход для оболочки сайта: монтирует админку в переданный элемент (маршруты от `/admin`). Файл отдаётся тем же шлюзом, что и вся админка
 * (`/admin/embed.js` без админской сессии — пустой 404), поэтому в бандл сайта он не входит. Возвращает `unmount`.
 */
export async function mountAdmin(container: HTMLElement): Promise<{ unmount: () => void }> {
  ensureStyles();
  setEmbedded(true);
  const app = await mountApp({ resources, routes, basename: '/admin', container });
  return { unmount: () => { app.unmount(); setEmbedded(false); } };
}
