import { useTranslation } from '@anime-hub/i18n';
import { Carousel, Progress } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { TitleTile } from '../diary';
import { mediaOf, wordsFor } from '../media';
import type { Profile } from './hooks';
import { shareOf } from './model';
import styles from './Blocks.module.css';

export function WatchingBlock({ self, items, aside }: { self: boolean; items: Profile['watching']; aside?: ReactNode }) {
  const { t } = useTranslation('site');
  const label = t(self ? 'profile.watchingSelf' : 'profile.watching', { context: items[0] && wordsFor(mediaOf(items[0].title)) });
  return (
    <Carousel className={styles.cards} label={label} prevLabel={t('diary.strip.prev')} nextLabel={t('diary.strip.next')}
      heading={<div className={styles.head}><h3>{label}</h3>{aside}</div>}>
      {items.map(({ title, progress }) => {
        const context = wordsFor(mediaOf(title));
        const total = title.manga ? title.manga.chapters_total : title.episodes_total;
        return (
          <TitleTile key={title.id} title={title} className={styles.card} compact>
            <span className={styles.foot}>
              {total == null ? t('profile.episode', { count: progress, context }) : t('profile.episodeOf', { current: progress, total, context })}
            </span>
            {total != null && total > 0 && <Progress className={styles.progress} value={shareOf(progress, total)} aria-label={t('diary.progressOf', { name: title.name, context })} />}
          </TitleTile>
        );
      })}
    </Carousel>
  );
}
