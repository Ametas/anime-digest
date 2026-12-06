import { useTranslation } from '@anime-hub/i18n';
import { Button, Section } from '@anime-hub/ui';
import { useBlocks, useUnblock } from './hooks';
import styles from './Friends.module.css';

/** Заблокированные: можно разблокировать (дружба при этом не возвращается, приглашать придётся заново). Нет блокировок — раздела нет. */
export function BlockedList() {
  const { t } = useTranslation('site');
  const blocks = useBlocks();
  const unblock = useUnblock();
  const items = blocks.data ?? [];
  if (items.length === 0) return null;
  return (
    <Section title={t('friends.blocked.title')} aside={t('friends.blocked.hint')}>
      <ul className={styles.invites}>
        {items.map((b) => (
          <li key={b.id}>
            <span>{b.name}</span>
            <Button size="sm" loading={unblock.isPending && unblock.variables === b.id} onClick={() => unblock.mutate(b.id)}>{t('friends.blocked.unblock')}</Button>
          </li>
        ))}
      </ul>
      {unblock.isError && <p role="alert" className={styles.error}>{t('friends.error')}</p>}
    </Section>
  );
}
