import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState } from '@anime-hub/ui';
import { useEffect, useState } from 'react';
import { useRouteError } from 'react-router';
import { isChunkError, reloadOnce } from './chunkRecovery';

/**
 * Экран ошибки маршрута вместо технической страницы react-router. Сбой загрузки чанка (устаревшая вкладка после выкладки) лечится перезагрузкой
 * без единого слова на экране; любая другая ошибка — спокойное сообщение с кнопкой «Обновить страницу».
 */
export function RouteError() {
  const { t } = useTranslation();
  const error = useRouteError();
  const chunk = isChunkError(error);
  // `reloading`: перезагрузка запущена, ничего не показываем, пока страница не обновится
  const [reloading] = useState(() => chunk && reloadOnce());
  useEffect(() => {
    if (!reloading) console.error(error);
  }, [error, reloading]);
  if (reloading) return null;
  return (
    <EmptyState title={t('errorScreen.title')} role="alert" action={<Button variant="fill" onClick={() => window.location.reload()}>{t('errorScreen.reload')}</Button>}>
      <p>{t('errorScreen.hint')}</p>
    </EmptyState>
  );
}
