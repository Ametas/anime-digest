import '@anime-hub/ui/styles.css';
import { mountApp } from '@anime-hub/shell';
import { setEmbedded } from './embedded';
import { resources } from './app/resources';
import { routes } from './app/routes';

/**
 * Стили админки лежат одним файлом рядом с этим модулем (`admin.css`, см. vite.config.ts); подключает их этот вызов. Адрес несёт номер сборки:
 * у вкладки, открытой до выкладки, в странице мог остаться `<link>` на прежний `admin.css`, и новый модуль остался бы без своих стилей
 * (плитки и строки без оформления). Ссылку на другую сборку заменяем.
 */
function ensureStyles() {
  if (!import.meta.env.PROD) return;
  const href = `${new URL('./admin.css', import.meta.url).href}?v=${__ADMIN_BUILD__}`;
  const current = document.querySelectorAll<HTMLLinkElement>('link[data-admin-css]');
  if ([...current].some((l) => l.getAttribute('href') === href)) return;
  current.forEach((l) => l.remove());
  const link = document.createElement('link');
  link.rel = 'stylesheet';
  link.href = href;
  link.dataset.adminCss = '';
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
