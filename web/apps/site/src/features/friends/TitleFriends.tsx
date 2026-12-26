import { useTranslation } from '@anime-hub/i18n';
import { Badge } from '@anime-hub/ui';
import type { CSSProperties } from 'react';
import { FriendProgress } from './FriendProgress';
import { useTitleFriends } from './hooks';
import styles from './TitleFriends.module.css';

/**
 * Блок «У друзей» внизу шторки тайтла: кто из друзей держит тайтл в дневнике, в каком статусе, на какой серии и с какой оценкой (оценка — только если друг
 * её открыл). Друзей без этого тайтла и закрывших дневник в ответе нет, поэтому пустой блок не рисуется. Сбой загрузки шторку не ломает.
 */
export function TitleFriends({ titleId, style }: { titleId: number; style?: CSSProperties }) {
  const { t } = useTranslation('site');
  const friends = useTitleFriends(titleId);
  const items = friends.data;
  if (!items || items.length === 0) return null;
  return (
    <section style={style}>
      <h4>{t('friends.ofTitle.title', { count: items.length })}</h4>
      <ul className={styles.list}>
        {items.map((f) => (
          <li key={f.link_id}>
            <span className={styles.name}>{f.name}</span>
            <span className={styles.facts}>
              <Badge>{t(`diary.status.${f.status}`, { context: f.progress_volumes == null ? undefined : 'manga' })}</Badge>
              <FriendProgress of={f} className={styles.ep} />
              {f.rating != null && <b className={styles.rating} aria-label={t('friends.ofTitle.ratingLabel', { rating: f.rating })}>{f.rating}</b>}
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}
