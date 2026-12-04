import { useTranslation } from '@anime-hub/i18n';
import { Badge, Progress } from '@anime-hub/ui';
import { EntryStepper } from './EntryStepper';
import { type Entry, episodesTotal, percent } from './model';
import { TitleCover } from './TitleCover';
import styles from './rows.module.css';

/** Строка записи для режима «Список»: маленькая обложка, название, «N из M» с полосой и кнопки серии. */
export function EntryRow({ entry, showStatus }: { entry: Entry; showStatus: boolean }) {
  const { t } = useTranslation('site');
  const total = episodesTotal(entry);
  return (
    <li className={styles.row}>
      <TitleCover className={styles.thumb} title={entry.title} />
      <div className={styles.main}>
        <span className={styles.name}>{entry.title.name}</span>
        <span className={styles.orig}>{entry.title.name_orig}</span>
      </div>
      {showStatus && <Badge>{t(`diary.status.${entry.status}`)}</Badge>}
      <div className={styles.progress}>
        <span>{total === null ? t('diary.episodes.open', { count: entry.progress }) : t('diary.episodes.of', { current: entry.progress, total })}</span>
        <Progress value={percent(entry)} aria-label={t('diary.progressOf', { name: entry.title.name })} />
      </div>
      <span className={styles.actions}>{entry.status === 'watching' && <EntryStepper entry={entry} variant="outline" />}</span>
    </li>
  );
}
