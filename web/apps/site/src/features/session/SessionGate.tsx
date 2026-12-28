import { useTranslation } from '@anime-hub/i18n';
import { type ReactNode, useEffect } from 'react';
import { InLanguage } from '../language';
import { inTelegram, ReopenScreen } from '../telegram';
import { LOGIN_PAGE } from './paths';
import { isUnauthorized, useProfile } from './useProfile';

/**
 * Пускает к экранам только с сессией; пока проверка идёт — пусто; без сессии — на страницу входа (полная загрузка: у неё своя политика CSP).
 * `guest` — что показать без сессии вместо перехода на вход (публичные страницы тайтлов).
 */
export function SessionGate({ children, guest }: { children: ReactNode; guest?: ReactNode }) {
  const { t } = useTranslation('site');
  const profile = useProfile();
  const unauthorized = isUnauthorized(profile.error);
  // внутри Telegram страницы входа и гостя нет: войти заново значит открыть приложение заново
  const toLogin = unauthorized && guest === undefined && !inTelegram();
  useEffect(() => {
    if (toLogin) window.location.assign(LOGIN_PAGE);
  }, [toLogin]);

  if (profile.isSuccess) return <InLanguage wanted={profile.data?.language}>{children}</InLanguage>;
  if (unauthorized && inTelegram()) return <ReopenScreen />;
  if (unauthorized && guest !== undefined) return <InLanguage wanted="ru">{guest}</InLanguage>;
  if (profile.isError && !unauthorized) return <p role="alert">{t('session.error')}</p>;
  // пока проверяем вход, на экране ничего: надпись «Проверяем вход…» мигала при каждом открытии и после долгого сна вкладки
  return null;
}
