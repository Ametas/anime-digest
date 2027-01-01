import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState, SettingGroup, SettingRow, SkeletonSettings } from '@anime-hub/ui';
import { useOpenTitle } from '../diary';
import { useSubscriptions, useUnsubscribe } from './hooks';
import { useSubsCount } from './useSubsCount';

/**
 * Подписки на уведомления о сериях: строка открывает тайтл, «Отписаться» снимает подписку. Подписываются в боте и в карточке; лимит по тарифу
 * решает API. `titled` — список внутри раздела, со своим заголовком.
 */
export function SubscriptionsList({ titled, disabled }: { titled?: boolean; disabled?: boolean }) {
  const { t } = useTranslation('site');
  const subs = useSubscriptions();
  const unsubscribe = useUnsubscribe();
  const { openTitle } = useOpenTitle();
  const count = useSubsCount(subs.data);
  if (subs.isPending) return <SkeletonSettings rows={2} aria-label={t('settings.loading')} />;
  const items = subs.data?.items ?? [];
  const empty = subs.isSuccess && items.length === 0;
  const title = count === undefined ? t('settings.notify.subs.title') : t('settings.notify.subs.titled', { count });
  return (
    <SettingGroup
      title={titled ? title : count}
      disabled={disabled}
      bare={empty}
      error={(subs.isError && t('settings.error')) || (unsubscribe.isError && t('settings.saveError'))}
      note={!empty && t('settings.notify.subs.hint')}
    >
      {empty
        ? <EmptyState title={t('settings.notify.subs.empty')}><p>{t('settings.notify.subs.hint')}</p></EmptyState>
        : items.map((s) => (
          <SettingRow key={s.title.id} title={s.title.name} onRun={() => openTitle(s.title.id)}>
            <Button size="sm" variant="linkDanger" aria-label={t('settings.notify.subs.removeOne', { name: s.title.name })} loading={unsubscribe.isPending && unsubscribe.variables === s.title.id} onClick={() => unsubscribe.mutate(s.title.id)}>{t('settings.notify.subs.remove')}</Button>
          </SettingRow>
        ))}
    </SettingGroup>
  );
}
