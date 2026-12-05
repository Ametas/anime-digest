import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { useMutation } from '@tanstack/react-query';
import { adminApi } from '../../api';
import { SITE_ACCESS_PAGE } from './AdminGate';

/** Выход: сессия отзывается на сервере, затем возврат на сайт (его сессия остаётся). */
export function LogoutButton() {
  const { t } = useTranslation('admin');
  const out = useMutation({
    mutationFn: () => adminApi.POST('/v1/auth/admin/logout'),
    onSettled: () => window.location.assign(SITE_ACCESS_PAGE),
  });
  return <Button variant="outline" size="sm" loading={out.isPending} onClick={() => out.mutate()}>{t('session.logout')}</Button>;
}
