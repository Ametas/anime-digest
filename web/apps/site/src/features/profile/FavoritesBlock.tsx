import { useTranslation } from '@anime-hub/i18n';
import { Button, ChevronRightIcon, Section } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { RatingBadge, TitleTile } from '../diary';
import type { Profile } from './hooks';
import styles from './Blocks.module.css';

/** «Любимое» с оценкой на обложке. На обзоре (`onMore`) — один ряд и переход ко всем, во вкладке — вся выборка. */
export function FavoritesBlock({ items, aside, onMore }: { items: Profile['favorites']; aside?: ReactNode; onMore?: () => void }) {
  const { t } = useTranslation('site');
  return (
    <Section plain title={t('profile.favorites')} aside={<>{aside}{onMore && <Button variant="link" onClick={onMore}>{t('profile.all')}<ChevronRightIcon /></Button>}</>}>
      <ol className={onMore ? styles.preview : styles.ranks}>
        {items.slice(0, onMore ? 4 : undefined).map(({ title, rating }) => (
          <TitleTile key={title.id} title={title} compact>
            <RatingBadge value={rating} label={t('friends.ofTitle.ratingLabel', { rating })} className={styles.rating} />
          </TitleTile>
        ))}
      </ol>
    </Section>
  );
}
