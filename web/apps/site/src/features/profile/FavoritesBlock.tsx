import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Section } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { TitleCover, useOpenTitle } from '../diary';
import { mediaOf, wordsFor } from '../media';
import type { Profile } from './hooks';
import styles from './Blocks.module.css';

/** «Любимое»: места по оценке, обложка, название и оценка плашкой. Строка открывается целиком. */
export function FavoritesBlock({ items, aside }: { items: Profile['favorites']; aside?: ReactNode }) {
  const { t, i18n } = useTranslation('site');
  const { openTitle } = useOpenTitle();
  const number = new Intl.NumberFormat(i18n.language);
  return (
    <Section title={t('profile.favorites')} aside={aside}>
      <ol className={styles.ranks}>
        {items.map(({ title, rating }, i) => {
          const total = title.manga ? title.manga.chapters_total : title.episodes_total;
          const kind = title.kind ? t(`diary.kind.${title.kind}`, { defaultValue: title.kind.toUpperCase() }) : null;
          const meta = [kind, title.year, total ? t('profile.episode', { count: total, context: wordsFor(mediaOf(title)) }) : null].filter(Boolean).join(' · ');
          return (
            <li key={title.id} data-row className={styles.rank}>
              <span className={styles.place} aria-hidden="true">{number.format(i + 1)}</span>
              <TitleCover title={title} className={styles.thumb} bare compact />
              <div className={styles.rankText}>
                <Button variant="row" className={styles.rankName} onClick={() => openTitle(title.id)}>{title.name}</Button>
                {meta && <span className={styles.meta}>{meta}</span>}
              </div>
              <Badge tone="fill" aria-label={t('friends.ofTitle.ratingLabel', { rating })}>{rating}</Badge>
            </li>
          );
        })}
      </ol>
    </Section>
  );
}
