import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState, Section } from '@anime-hub/ui';
import { useOpenTitle } from '../diary';
import { useSubscriptions, useUnsubscribe } from './hooks';
import styles from './Notifications.module.css';

/** Подписки на уведомления о сериях: название открывает тайтл, «Отписаться» снимает подписку. Подписываются в боте и в карточке; лимит по тарифу решает API. */
export function SubscriptionsList() {
  const { t } = useTranslation('site');
  const subs = useSubscriptions();
  const unsubscribe = useUnsubscribe();
  const { openTitle } = useOpenTitle();
  const items = subs.data?.items ?? [];
  const limit = subs.data?.limit;
  return (
    <Section title={t('settings.notify.subs.title')} aside={subs.data ? (limit == null ? String(subs.data.used) : t('settings.notify.subs.of', { used: subs.data.used, limit })) : undefined}>
      {subs.isError && <p role="alert">{t('settings.saveError')}</p>}
      {subs.data && items.length === 0 && <EmptyState title={t('settings.notify.subs.empty')}><p>{t('settings.notify.subs.emptyHint')}</p></EmptyState>}
      <ul className={styles.subs}>
        {items.map((s) => (
          <li key={s.title.id}>
            <Button variant="row" className={styles.subName} onClick={() => openTitle(s.title.id)}>{s.title.name}</Button>
            <Button size="sm" variant="linkDanger" className={styles.subAct} loading={unsubscribe.isPending && unsubscribe.variables === s.title.id} onClick={() => unsubscribe.mutate(s.title.id)}>{t('settings.notify.subs.remove')}</Button>
          </li>
        ))}
      </ul>
      {unsubscribe.isError && <p role="alert" className={styles.error}>{t('settings.saveError')}</p>}
    </Section>
  );
}
