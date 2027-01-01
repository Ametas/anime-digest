import { useTranslation } from '@anime-hub/i18n';
import { type ReactNode, useEffect, useState } from 'react';
import { addressLanguage, InLanguage, moveToTwin, wantedLanguage } from '../language';
import { inTelegram, ReopenScreen } from '../telegram';
import { loginPage } from './paths';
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
  // `/en/…` — для гостей: у вошедшего язык из профиля, и адреса у него без приставки
  const toOwn = profile.isSuccess && addressLanguage() === 'en';
  // гостя переводим на язык его браузера. Решаем один раз за открытие: выбор в соседней вкладке эту страницу не трогает
  const [wanted] = useState(wantedLanguage);
  const toWanted = unauthorized && guest !== undefined && !inTelegram() && wanted !== null && wanted !== addressLanguage();
  const moving = toOwn || toWanted;
  useEffect(() => {
    if (moving) moveToTwin();
  }, [moving]);
  useEffect(() => {
    if (toLogin) window.location.assign(loginPage());
  }, [toLogin]);

  if (moving) return null;
  if (profile.isSuccess) return <InLanguage wanted={profile.data?.language}>{children}</InLanguage>;
  if (unauthorized && inTelegram()) return <ReopenScreen />;
  if (unauthorized && guest !== undefined) return <InLanguage wanted={addressLanguage()}>{guest}</InLanguage>;
  if (profile.isError && !unauthorized) return <p role="alert">{t('session.error')}</p>;
  // пока проверяем вход, на экране ничего: надпись «Проверяем вход…» мигала при каждом открытии и после долгого сна вкладки
  return null;
}
