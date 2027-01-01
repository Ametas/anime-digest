import { memo } from 'react';
import { useTranslation } from '@anime-hub/i18n';
import { OverlayButton, Progress, useRise } from '@anime-hub/ui';
import { MascotSign } from '../look';
import { mediaOf, wordsFor } from '../media';
import { EntryStepper } from './EntryStepper';
import { RatingBadge } from './RatingBadge';
import { type Entry, episodesTotal, percent } from './model';
import { TitleCover } from './TitleCover';
import { WatchButton } from './WatchButton';
import { useOpenTitle } from './useOpenTitle';
import { sheetIntent } from './loadContent';
import styles from './cards.module.css';

/** Карточка-обложка: под ней полоса и «N / M»; кнопки серии появляются по наведению (на сенсорном экране видны всегда). */
export const EntryCard = memo(function EntryCard({ saving, entry }: { saving: boolean; entry: Entry }) {
  const { t } = useTranslation('site');
  const total = episodesTotal(entry);
  const context = wordsFor(mediaOf(entry.title));
  const share = percent(entry);
  const watching = entry.status === 'watching';
  const { openTitle } = useOpenTitle();
  const rise = useRise();
  return (
    <li {...rise} className={styles.card}>
      <div data-zoom className={styles.cover}>
        <TitleCover title={entry.title} bare />
        {watching && <div className={styles.ctl}><EntryStepper saving={saving} entry={entry} /></div>}
        <RatingBadge value={entry.rating} className={styles.rating} />
        <WatchButton playback={watching} titleId={entry.title.id} name={entry.title.name} media={mediaOf(entry.title)} className={styles.watch} />
      </div>
      <p className={styles.name} title={entry.title.name}>{entry.title.name}</p>
      <OverlayButton aria-label={entry.title.name} {...sheetIntent} onClick={() => openTitle(entry.title.id)} />
      <Progress value={share} aria-label={t('diary.progressOf', { name: entry.title.name, context })} />
      <div className={styles.foot}>
        <span>{total === null ? t('diary.episodes.open', { count: entry.progress, context }) : t('diary.episodes.of', { current: entry.progress, total })}</span>
        <span>{watching && total !== null ? `${share}%` : t(`diary.status.${entry.status}`, { context }).toLowerCase()}</span>
      </div>
      {entry.advised_by && <MascotSign id={entry.advised_by} size="sm" as="advised" />}
    </li>
  );
});
