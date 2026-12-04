import { bootI18n } from '@anime-hub/i18n';
import type { Resource } from 'i18next';
import { createRoot } from 'react-dom/client';
import type { RouteObject } from 'react-router';
import { AppRoot } from './AppRoot';

interface Options {
  resources: Resource;
  routes: RouteObject[];
  /** Элемент, в который монтируем; по умолчанию `#root`. */
  container?: HTMLElement;
}

/** Запуск приложения: подготовить язык, затем отрисовать корень. Шрифты и стили каждое приложение импортирует у себя. */
export async function mountApp({ resources, routes, container }: Options) {
  const i18n = await bootI18n(resources);
  const target = container ?? document.getElementById('root');
  if (!target) throw new Error('mountApp: нет элемента #root');
  createRoot(target).render(<AppRoot i18n={i18n} routes={routes} />);
}
