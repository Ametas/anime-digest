import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button } from '@anime-hub/ui';
import { type Entry, episodesTotal, maxProgress } from './model';
import { usePatchEntry } from './hooks';
import styles from './rows.module.css';

/** Строка записи: название, серия «N из M» и кнопки ±1. Предел и значение считает `model`, сохраняет API. */
export function EntryRow({ entry, showStatus }: { entry: Entry; showStatus: boolean }) {
  const { t } = useTranslation('site');
  const patch = usePatchEntry();
  const total = episodesTotal(entry);
  const set = (progress: number) => patch.mutate({ titleId: entry.title.id, body: { progress } });
  const name = entry.title.name;
  return (
    <li className={styles.row}>
      <span className={styles.name}>{name}</span>
      {showStatus && <Badge>{t(`diary.status.${entry.status}`)}</Badge>}
      <span className={styles.progress}>{total === null ? t('diary.episodes.open', { count: entry.progress }) : t('diary.episodes.of', { current: entry.progress, total })}</span>
      <span className={styles.actions}>
        <Button size="sm" aria-label={t('diary.episodes.minus', { name })} disabled={entry.progress <= 0 || patch.isPending} onClick={() => set(entry.progress - 1)}>−</Button>
        <Button size="sm" aria-label={t('diary.episodes.plus', { name })} disabled={entry.progress >= maxProgress(entry) || patch.isPending} onClick={() => set(entry.progress + 1)}>+</Button>
      </span>
    </li>
  );
}
