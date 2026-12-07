import { useTranslation } from '@anime-hub/i18n';
import { type ReactNode, useEffect } from 'react';
import { LOGIN_PAGE } from './paths';
import { isUnauthorized, useProfile } from './useProfile';

/** Пускает к экранам только с сессией; пока проверка идёт — пусто; без сессии — на страницу входа (полная загрузка: у неё своя политика CSP). */
export function SessionGate({ children }: { children: ReactNode }) {
  const { t } = useTranslation('site');
  const profile = useProfile();
  const unauthorized = isUnauthorized(profile.error);
  useEffect(() => {
    if (unauthorized) window.location.assign(LOGIN_PAGE);
  }, [unauthorized]);

  if (profile.isSuccess) return <>{children}</>;
  if (profile.isError && !unauthorized) return <p role="alert">{t('session.error')}</p>;
  // пока проверяем вход, на экране ничего: надпись «Проверяем вход…» мигала при каждом открытии и после долгого сна вкладки
  return null;
}
