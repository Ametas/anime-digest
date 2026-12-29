import { createI18n, type Language } from '@anime-hub/i18n';
import type { Resource } from 'i18next';
import type { ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import type { RouteObject } from 'react-router';
import { AppRoot, Providers } from './AppRoot';
import { installChunkRecovery } from './chunkRecovery';

interface Options {
  resources: Resource;
  /** Язык первого экрана; тексты для него должны лежать в `resources`. По умолчанию русский. */
  language?: Language;
  /** Маршруты приложения (SPA). */
  routes?: RouteObject[];
  /** Путь, под которым приложение живёт на хосте (`/admin`); у сайта пусто. */
  basename?: string;
  /** Одна страница без маршрутизатора: страница входа с собственным CSP. Вместо `routes`. */
  page?: ReactNode;
  /** Элемент, в который монтируем; по умолчанию `#root`. */
  container?: HTMLElement;
}

/**
 * Запуск приложения или отдельной страницы: подготовить язык, затем отрисовать корень. Шрифты и стили каждое приложение импортирует у себя.
 * Возвращает `unmount`: встроенное приложение (админка внутри оболочки сайта) снимается при уходе с его экрана.
 */
export async function mountApp({ resources, language, routes, basename, page, container }: Options): Promise<{ unmount: () => void }> {
  installChunkRecovery();
  const i18n = await createI18n(resources, language);
  if (language) document.documentElement.lang = language;
  const target = container ?? document.getElementById('root');
  if (!target) throw new Error('mountApp: нет элемента #root');
  const root = createRoot(target);
  if (page) root.render(<Providers i18n={i18n}>{page}</Providers>);
  else root.render(<AppRoot i18n={i18n} routes={routes ?? []} basename={basename} />);
  return { unmount: () => root.unmount() };
}
