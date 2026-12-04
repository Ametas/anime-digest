import { useTranslation } from '@anime-hub/i18n';
import { type ReactNode, useEffect } from 'react';
import { LOGIN_PAGE } from './paths';
import { isUnauthorized, useProfile } from './useProfile';

/** Пускает к экранам только с сессией; без неё — на страницу входа (полная загрузка: у неё своя политика CSP). */
export function SessionGate({ children }: { children: ReactNode }) {
  const { t } = useTranslation('site');
  const profile = useProfile();
  const unauthorized = isUnauthorized(profile.error);
  useEffect(() => {
    if (unauthorized) window.location.assign(LOGIN_PAGE);
  }, [unauthorized]);

  if (profile.isSuccess) return <>{children}</>;
  if (profile.isError && !unauthorized) return <p role="alert">{t('session.error')}</p>;
  return <p role="status">{t('session.loading')}</p>;
}
