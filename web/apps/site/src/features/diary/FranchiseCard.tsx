import { useTranslation } from '@anime-hub/i18n';
import { Cover, OverlayButton, Progress, useRise } from '@anime-hub/ui';
import type { components } from '@anime-hub/api/site';
import { glyphOf } from './model';
import { RatingBadge } from './RatingBadge';
import styles from './cards.module.css';

type Franchise = components['schemas']['DiaryFranchise'];

/** Карточка франшизы: несколько записей одной франшизы; полоса — сколько из них завершено. Нажатие отмечает её и раскрывает слайдер тайтлов под строкой. */
export function FranchiseCard({ franchise, selected, onToggle }: { franchise: Franchise; selected: boolean; onToggle: () => void }) {
  const { t } = useTranslation('site');
  const rise = useRise();
  const share = franchise.entries_count === 0 ? 0 : (franchise.completed_count / franchise.entries_count) * 100;
  return (
    <li {...rise} className={selected ? `${styles.card} ${styles.selected}` : styles.card}>
      <div data-zoom className={styles.cover}>
        <Cover src={franchise.poster_url} seed={franchise.id} glyph={glyphOf(franchise.name)} meta={t('diary.franchise.label')} />
        <RatingBadge value={franchise.avg_rating} average className={styles.rating} />
      </div>
      <p className={styles.name} title={franchise.name}>{franchise.name}</p>
      <OverlayButton aria-label={franchise.name} aria-expanded={selected} onClick={onToggle} />
      <Progress value={share} aria-label={t('diary.franchise.progress', { name: franchise.name })} />
      <div className={styles.foot}>
        <span>{t('diary.franchise.done', { completed: franchise.completed_count, total: franchise.entries_count })}</span>
      </div>
    </li>
  );
}
