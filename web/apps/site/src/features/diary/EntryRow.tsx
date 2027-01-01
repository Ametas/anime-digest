import { memo } from 'react';
import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Progress, useRise } from '@anime-hub/ui';
import { MascotSign } from '../look';
import { mediaOf, wordsFor } from '../media';
import { EntryStepper } from './EntryStepper';
import { RatingBadge } from './RatingBadge';
import { type Entry, episodesTotal, percent } from './model';
import { TitleCover } from './TitleCover';
import { useOpenTitle } from './useOpenTitle';
import { sheetIntent } from './loadContent';
import styles from './rows.module.css';

/** Строка записи для режима «Список»: маленькая обложка, название, «N из M» с полосой и кнопки серии. */
export const EntryRow = memo(function EntryRow({ saving, entry, showStatus }: { saving: boolean; entry: Entry; showStatus: boolean }) {
  const { t } = useTranslation('site');
  const total = episodesTotal(entry);
  const context = wordsFor(mediaOf(entry.title));
  const { openTitle } = useOpenTitle();
  const rise = useRise();
  return (
    <li {...rise} data-row className={showStatus ? `${styles.row} ${styles.withStatus}` : styles.row}>
      <TitleCover className={styles.thumb} title={entry.title} bare compact />
      <div className={styles.main}>
        <Button variant="row" className={styles.name} {...sheetIntent} onClick={() => openTitle(entry.title.id)}>{entry.title.name}</Button>
        <span className={styles.sub}>
          <span className={styles.orig}>{entry.title.name_orig}</span>
          <RatingBadge value={entry.rating} />
          {entry.advised_by && <MascotSign id={entry.advised_by} size="sm" as="advised" />}
        </span>
      </div>
      {showStatus && <Badge className={styles.status}>{t(`diary.status.${entry.status}`, { context })}</Badge>}
      <div data-row-fixed className={styles.progress}>
        <span>{total === null ? t('diary.episodes.open', { count: entry.progress, context }) : t('diary.episodes.of', { current: entry.progress, total })}</span>
        <Progress value={percent(entry)} aria-label={t('diary.progressOf', { name: entry.title.name, context })} />
      </div>
      <span className={styles.actions}>{entry.status === 'watching' && <EntryStepper saving={saving} entry={entry} variant="outline" />}</span>
    </li>
  );
});
