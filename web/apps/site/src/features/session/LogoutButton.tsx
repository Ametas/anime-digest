import { createSiteClient } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { useMutation } from '@tanstack/react-query';
import { leave } from './paths';

/** Выход: сервер отзывает сессию и стирает cookie, затем полная загрузка страницы входа (кеш запросов не переживает выход). */
export function LogoutButton() {
  const { t } = useTranslation('site');
  const logout = useMutation({
    mutationFn: () => createSiteClient().POST('/v1/auth/logout'),
    onSettled: leave,
  });
  return (
    <Button size="sm" loading={logout.isPending} onClick={() => logout.mutate()}>
      {t('session.logout')}
    </Button>
  );
}
