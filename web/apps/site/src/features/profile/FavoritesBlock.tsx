import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, ChevronRightIcon } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { TitleTile } from '../diary';
import type { Profile } from './hooks';
import styles from './Blocks.module.css';

export function FavoritesBlock({ items, aside, onMore }: { items: Profile['favorites']; aside?: ReactNode; onMore?: () => void }) {
  const { t } = useTranslation('site');
  return (
    <section>
      <div className={styles.head}>
        <h3>{t('profile.favorites')}</h3>{aside}
        {onMore && <Button variant="link" size="sm" onClick={onMore}>{t('profile.all')}<ChevronRightIcon /></Button>}
      </div>
      <ol className={onMore ? styles.preview : styles.ranks}>
        {items.slice(0, onMore ? 4 : undefined).map(({ title, rating }) => (
          <TitleTile key={title.id} title={title} className={styles.rank} compact>
            <Badge className={styles.rating} aria-label={t('friends.ofTitle.ratingLabel', { rating })}>{rating}</Badge>
          </TitleTile>
        ))}
      </ol>
    </section>
  );
}
