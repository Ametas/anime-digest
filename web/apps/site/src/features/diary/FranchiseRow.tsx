import { useTranslation } from '@anime-hub/i18n';
import { Button, Cover, Progress, useRise } from '@anime-hub/ui';
import type { components } from '@anime-hub/api/site';
import { glyphOf } from './model';
import { RatingBadge } from './RatingBadge';
import styles from './rows.module.css';

type Franchise = components['schemas']['DiaryFranchise'];

/** Строка франшизы для режима «Список»: нажатие раскрывает под ней слайдер тайтлов. */
export function FranchiseRow({ franchise, selected, onToggle }: { franchise: Franchise; selected: boolean; onToggle: () => void }) {
  const { t } = useTranslation('site');
  const rise = useRise();
  const share = franchise.entries_count === 0 ? 0 : (franchise.completed_count / franchise.entries_count) * 100;
  return (
    <li {...rise} data-row className={selected ? `${styles.row} ${styles.selected}` : styles.row}>
      <Cover className={styles.thumb} src={franchise.poster_url} seed={franchise.id} glyph={glyphOf(franchise.name)} />
      <div className={styles.main}>
        <Button variant="row" className={styles.name} aria-expanded={selected} onClick={onToggle}>{franchise.name}</Button>
        <span className={styles.sub}>
          <span className={styles.orig}>{t('diary.franchise.label')}</span>
          <RatingBadge value={franchise.avg_rating} average />
        </span>
      </div>
      <div data-row-fixed className={styles.progress}>
        <span>{t('diary.franchise.done', { completed: franchise.completed_count, total: franchise.entries_count })}</span>
        <Progress value={share} aria-label={t('diary.franchise.progress', { name: franchise.name })} />
      </div>
    </li>
  );
}
