import { useTranslation } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import type { i18n as I18n } from 'i18next';
import { type ReactNode, useEffect, useState } from 'react';
import { I18nextProvider } from 'react-i18next';
import { createBrowserRouter, RouterProvider, type RouteObject } from 'react-router';
import { QUERY_DEFAULTS } from './queryDefaults';
import { RouteError } from './RouteError';
import { PageFallback, RootShell } from './RouteProgress';

interface ProvidersProps {
  i18n: I18n;
  children: ReactNode;
}

/** Подпись области уведомлений меняется вместе с языком. */
function Ui({ children }: { children: ReactNode }) {
  const { t } = useTranslation('common');
  return <UiProvider toastsLabel={t('toasts')}>{children}</UiProvider>;
}

/** Общие провайдеры: переводы, кеш запросов, подсказки и уведомления. Одни и те же у приложения и у отдельной страницы. */
export function Providers({ i18n, children }: ProvidersProps) {
  const [queryClient] = useState(() => new QueryClient({ defaultOptions: { queries: QUERY_DEFAULTS } }));
  return (
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={queryClient}>
        <Ui>{children}</Ui>
      </QueryClientProvider>
    </I18nextProvider>
  );
}

interface Props {
  i18n: I18n;
  routes: RouteObject[];
  /** Путь, под которым приложение живёт на хосте (`/admin`); у сайта пусто. */
  basename?: string;
}

/** Корень приложения с маршрутами. Один на все приложения. */
export function AppRoot({ i18n, routes, basename }: Props) {
  const [router] = useState(() => createBrowserRouter([{ Component: RootShell, errorElement: <RouteError />, hydrateFallbackElement: <PageFallback />, children: routes }], basename ? { basename } : undefined));
  // встроенное приложение снимается при уходе с экрана: его маршрутизатор перестаёт слушать историю браузера
  useEffect(() => () => router.dispose(), [router]);
  return (
    <Providers i18n={i18n}>
      <RouterProvider router={router} />
    </Providers>
  );
}
