import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { isSessionGone, useAdminMe } from './useAdminMe';

/** Админская сессия открывается из настроек сайта (тот же хост): туда ведёт «Войти заново» и выход. */
export const SITE_ACCESS_PAGE = '/settings';

/** Пускает к разделам только с действующей админской сессией; иначе предлагает войти заново (полная загрузка страницы сайта: админская сессия начинается там). */
export function AdminGate({ children }: { children: ReactNode }) {
  const { t } = useTranslation('admin');
  const me = useAdminMe();
  if (me.isSuccess) return <>{children}</>;
  if (me.isError && isSessionGone(me.error)) {
    return (
      <EmptyState title={t('session.expired')} action={<Button onClick={() => window.location.assign(SITE_ACCESS_PAGE)}>{t('session.signIn')}</Button>}>
        {t('session.expiredHint')}
      </EmptyState>
    );
  }
  if (me.isError) return <p role="alert">{t('session.error')}</p>;
  return <p role="status">{t('session.loading')}</p>;
}
