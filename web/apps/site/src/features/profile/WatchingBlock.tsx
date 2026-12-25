import { useTranslation } from '@anime-hub/i18n';
import { OverlayButton, Progress, Section } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { TitleCover, useOpenTitle } from '../diary';
import { mediaOf, wordsFor } from '../media';
import type { Profile } from './hooks';
import { shareOf } from './model';
import styles from './Blocks.module.css';

/** «Сейчас в просмотре»: обложки с полосой прогресса; нажатие на карточку открывает тайтл. */
export function WatchingBlock({ items, aside }: { items: Profile['watching']; aside?: ReactNode }) {
  const { t } = useTranslation('site');
  const { openTitle } = useOpenTitle();
  return (
    <Section title={t('profile.watching', { context: items[0] && wordsFor(mediaOf(items[0].title)) })} aside={aside}>
      <ul className={styles.cards}>
        {items.map(({ title, progress }) => {
          const context = wordsFor(mediaOf(title));
          const total = (title.manga ? title.manga.chapters_total : title.episodes_total) ?? null;
          const share = shareOf(progress, total);
          return (
            <li key={title.id} className={styles.card}>
              <div data-zoom className={styles.cover}><TitleCover title={title} bare /></div>
              <p className={styles.cardName} title={title.name}>{title.name}</p>
              <OverlayButton aria-label={title.name} onClick={() => openTitle(title.id)} />
              <Progress value={share} aria-label={t('diary.progressOf', { name: title.name, context })} />
              <div className={styles.foot}>
                <span>{total === null ? t('profile.episode', { count: progress, context }) : t('profile.episodeOf', { current: progress, total, context })}</span>
                <span>{total === null ? '' : `${share}%`}</span>
              </div>
            </li>
          );
        })}
      </ul>
    </Section>
  );
}
