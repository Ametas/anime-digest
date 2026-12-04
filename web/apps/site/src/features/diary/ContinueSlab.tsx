import { useTranslation } from '@anime-hub/i18n';
import { EntryStepper } from './EntryStepper';
import { useContinue } from './hooks';
import { episodesTotal } from './model';
import { TitleCover } from './TitleCover';
import styles from './ContinueSlab.module.css';

/** Блок «Продолжить»: последняя запись «Смотрю» с кнопками серии. Пока таких нет — подсказка вместо блока. */
export function ContinueSlab() {
  const { t } = useTranslation('site');
  const latest = useContinue();
  if (latest.isPending) return null;
  const entry = latest.data;
  if (!entry) {
    return (
      <section className={styles.slab} aria-label={t('diary.continue.label')}>
        <span className={styles.tag}>{t('diary.continue.emptyTag')}</span>
        <h2>{t('diary.continue.emptyTitle')}</h2>
        <p>{t('diary.continue.emptyHint')}</p>
      </section>
    );
  }
  const total = episodesTotal(entry);
  const next = Math.min(entry.progress + 1, total ?? entry.title.episodes_aired);
  return (
    <section className={styles.slab} aria-label={t('diary.continue.label')}>
      <div className={styles.poster}><TitleCover title={entry.title} /></div>
      <div className={styles.body}>
        <span className={styles.tag}>{t('diary.continue.tag')}</span>
        <h2>{entry.title.name}</h2>
        <p>{total === null ? t('diary.continue.nextOpen', { next }) : t('diary.continue.next', { next, total })}</p>
        <div className={styles.acts}><EntryStepper entry={entry} variant="outline" size="md" /></div>
      </div>
    </section>
  );
}
