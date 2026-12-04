import { bootI18n } from '@anime-hub/i18n';
import type { Resource } from 'i18next';
import type { ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import type { RouteObject } from 'react-router';
import { AppRoot, Providers } from './AppRoot';

interface Options {
  resources: Resource;
  /** Маршруты приложения (SPA). */
  routes?: RouteObject[];
  /** Одна страница без маршрутизатора: страница входа с собственным CSP. Вместо `routes`. */
  page?: ReactNode;
  /** Элемент, в который монтируем; по умолчанию `#root`. */
  container?: HTMLElement;
}

/** Запуск приложения или отдельной страницы: подготовить язык, затем отрисовать корень. Шрифты и стили каждое приложение импортирует у себя. */
export async function mountApp({ resources, routes, page, container }: Options) {
  const i18n = await bootI18n(resources);
  const target = container ?? document.getElementById('root');
  if (!target) throw new Error('mountApp: нет элемента #root');
  const root = createRoot(target);
  if (page) root.render(<Providers i18n={i18n}>{page}</Providers>);
  else root.render(<AppRoot i18n={i18n} routes={routes ?? []} />);
}
